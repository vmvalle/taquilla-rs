//! Bookings in PostgreSQL: take places, price, insert, all in one
//! transaction.

use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use sqlx::migrate::Migrator;
use sqlx::{PgConnection, PgPool};
use taquilla_domain::booking::BookingStatus;
use taquilla_domain::pricing::{
    FULL_BP, Policies, PriceRequest, calculate_total, default_policies,
};
use taquilla_domain::show::ShowKind;
use taquilla_domain::{BookingError, BookingId, Money, SessionId, validate_quantity};
use taquilla_events::{DomainEvent, Envelope, outbox};
use uuid::Uuid;

use crate::strategy::Strategy;

/// The shared migrations of `migrations/`. Both services embed them; `SQLx`
/// takes an advisory lock, so two services starting at once do not apply
/// the same migration twice.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// A request to book `quantity` places of a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookingRequest {
    /// The session to book.
    pub session: SessionId,
    /// Places, from 1 to `MAX_TICKETS_PER_BOOKING`.
    pub quantity: u32,
    /// Chosen by the client and sent again on every retry of the same
    /// purchase: a request seen twice books once.
    pub idempotency_key: String,
    /// The `x-correlation-id` of the call, copied into the events it causes.
    pub correlation_id: Option<String>,
}

/// A pending booking: the places are held until `expires_at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reservation {
    /// The booking.
    pub id: BookingId,
    /// Its session.
    pub session: SessionId,
    /// Places held.
    pub quantity: u32,
    /// Price of all the places, with the pricing policy applied.
    pub total: Money,
    /// When the hold ends if nobody pays.
    pub expires_at: DateTime<Utc>,
    /// Where the booking is in its life cycle.
    pub state: BookingState,
    /// `true` if this is an earlier booking returned again because the
    /// idempotency key was already used.
    pub replayed: bool,
    /// Optimistic attempts that lost against another transaction.
    pub retries: u32,
    /// Free places of the session right after this change, when it changed
    /// them (a new booking or a cancellation). `None` otherwise.
    pub availability: Option<SessionAvailability>,
}

/// The state column of `bookings`. A plain enum, unlike the domain's
/// `BookingStatus`, whose variants carry data the table keeps in other
/// columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookingState {
    /// Places held until `expires_at`.
    Pending,
    /// Paid, tickets not issued yet.
    Paid,
    /// Tickets issued.
    Issued,
    /// Not paid in time.
    Expired,
    /// Cancelled.
    Cancelled,
}

impl BookingState {
    /// The value stored in the `status` column.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Paid => "paid",
            Self::Issued => "issued",
            Self::Expired => "expired",
            Self::Cancelled => "cancelled",
        }
    }

    fn parse(text: &str) -> Result<Self, BookingError> {
        [
            Self::Pending,
            Self::Paid,
            Self::Issued,
            Self::Expired,
            Self::Cancelled,
        ]
        .into_iter()
        .find(|state| state.as_str() == text)
        .ok_or_else(|| BookingError::Storage("corrupt booking status".into()))
    }

    /// The domain state, to ask the domain which transitions are allowed.
    /// The data the table does not keep (a reason, a ticket count) is left
    /// empty: the transition table does not look at it.
    fn to_domain(self, expires_at: DateTime<Utc>) -> BookingStatus {
        match self {
            Self::Pending => BookingStatus::Pending { expires_at },
            Self::Paid => BookingStatus::Paid,
            Self::Issued => BookingStatus::Issued { tickets: 0 },
            Self::Expired => BookingStatus::Expired,
            Self::Cancelled => BookingStatus::Cancelled {
                reason: String::new(),
            },
        }
    }
}

/// Free places of a session at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionAvailability {
    /// The session.
    pub session: SessionId,
    /// Places not sold or held.
    pub available: u32,
    /// Total places.
    pub capacity: u32,
}

impl SessionAvailability {
    pub(crate) fn from_columns(session: Uuid, capacity: i32, sold: i32) -> Self {
        Self {
            session: SessionId::from(session),
            available: u32::try_from(capacity - sold).unwrap_or(0),
            capacity: u32::try_from(capacity).unwrap_or(0),
        }
    }
}

/// Settings of the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookingConfig {
    /// How places are taken.
    pub strategy: Strategy,
    /// How long places stay held before the booking expires.
    pub hold: TimeDelta,
}

impl Default for BookingConfig {
    fn default() -> Self {
        Self {
            strategy: Strategy::default(),
            hold: TimeDelta::minutes(10),
        }
    }
}

/// Bookings over a connection pool. Cheap to clone: a pool and an `Arc`.
#[derive(Clone)]
pub struct BookingStore {
    pool: PgPool,
    config: BookingConfig,
    policies: Arc<Policies>,
}

impl std::fmt::Debug for BookingStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BookingStore")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

/// What the strategies learn about the session while taking places.
#[derive(Debug)]
struct Taken {
    capacity: i32,
    sold_before: i32,
    price_cents: i64,
    kind: String,
    retries: u32,
}

impl BookingStore {
    /// A store with the default pricing policies.
    #[must_use]
    pub fn new(pool: PgPool, config: BookingConfig) -> Self {
        Self {
            pool,
            config,
            policies: Arc::new(default_policies()),
        }
    }

    /// The pool, for the expiration job and tests.
    #[must_use]
    pub const fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The settings.
    #[must_use]
    pub const fn config(&self) -> BookingConfig {
        self.config
    }

    /// Holds `request.quantity` places and creates a pending booking that
    /// expires `hold` after `now`. Everything happens in one transaction:
    /// either the places are taken **and** the booking exists, or neither.
    ///
    /// # Errors
    /// [`BookingError::InvalidQuantity`], [`BookingError::SessionNotFound`],
    /// [`BookingError::InsufficientCapacity`], a pricing error, or
    /// [`BookingError::Storage`] if the database fails or the optimistic
    /// strategy runs out of retries.
    #[tracing::instrument(
        skip(self, request),
        fields(session = %request.session, quantity = request.quantity, booking_id),
    )]
    pub async fn reserve(
        &self,
        request: &BookingRequest,
        now: DateTime<Utc>,
    ) -> Result<Reservation, BookingError> {
        let quantity = validate_quantity(request.quantity)?;
        // Fast path for a retry: the key is already booked.
        if let Some(existing) = self.find_by_key(&request.idempotency_key).await? {
            return Ok(existing);
        }

        let places = i32::try_from(quantity).map_err(|_| BookingError::AmountOverflow)?;
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let taken = match self.config.strategy {
            Strategy::Atomic => take_atomic(&mut tx, request.session, places).await?,
            Strategy::Pessimistic => take_pessimistic(&mut tx, request.session, places).await?,
            Strategy::Optimistic { max_retries } => {
                take_optimistic(&mut tx, request.session, places, max_retries).await?
            }
        };
        let total = self.price(&taken, quantity)?;

        let id = BookingId::from(Uuid::new_v4());
        tracing::Span::current().record("booking_id", tracing::field::display(id));
        let expires_at = now + self.config.hold;
        // `on conflict do nothing`: if a concurrent request with the same key
        // committed first, this insert waits for it and then inserts nothing.
        let inserted = sqlx::query_scalar!(
            "insert into bookings (id, session_id, quantity, status, total_cents, expires_at, idempotency_key)
             values ($1, $2, $3, 'pending', $4, $5, $6)
             on conflict (idempotency_key) do nothing
             returning id",
            id.as_uuid(),
            request.session.as_uuid(),
            places,
            total.cents(),
            expires_at,
            request.idempotency_key,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?;

        if inserted.is_none() {
            // The other request won. Dropping `tx` rolls back and gives the
            // places taken above back to the session.
            drop(tx);
            return self
                .find_by_key(&request.idempotency_key)
                .await?
                .ok_or_else(|| BookingError::Storage("idempotency key lost".into()));
        }

        // The event is part of the same transaction: if the commit fails,
        // there is neither a booking nor an event announcing it.
        let event = DomainEvent::SeatsReserved {
            booking_id: id,
            session_id: request.session,
            quantity,
            amount_cents: total.cents(),
            expires_at: Some(expires_at),
        };
        announce(&mut tx, event, request.correlation_id.clone(), now).await?;
        tx.commit().await.map_err(storage)?;
        Ok(Reservation {
            id,
            session: request.session,
            quantity,
            total,
            expires_at,
            state: BookingState::Pending,
            replayed: false,
            retries: taken.retries,
            availability: Some(SessionAvailability::from_columns(
                *request.session.as_uuid(),
                taken.capacity,
                taken.sold_before + places,
            )),
        })
    }

    /// The booking with this id.
    ///
    /// # Errors
    /// [`BookingError::BookingNotFound`] or [`BookingError::Storage`].
    pub async fn get(&self, id: BookingId) -> Result<Reservation, BookingError> {
        let row = sqlx::query!(
            r#"select id, session_id, quantity, status, total_cents, expires_at as "expires_at!"
               from bookings where id = $1"#,
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?
        .ok_or(BookingError::BookingNotFound(id))?;
        Ok(Reservation {
            id,
            session: SessionId::from(row.session_id),
            quantity: u32::try_from(row.quantity).unwrap_or(0),
            total: Money::from_cents(row.total_cents),
            expires_at: row.expires_at,
            state: BookingState::parse(&row.status)?,
            replayed: false,
            retries: 0,
            availability: None,
        })
    }

    /// Cancels a pending or paid booking and gives its places back, in one
    /// transaction that also writes the `BookingCancelled` event. The domain
    /// decides whether the transition is allowed.
    ///
    /// # Errors
    /// [`BookingError::BookingNotFound`], [`BookingError::InvalidTransition`]
    /// or [`BookingError::Storage`].
    pub async fn cancel(
        &self,
        id: BookingId,
        now: DateTime<Utc>,
        correlation_id: Option<String>,
    ) -> Result<Reservation, BookingError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let booking = cancel_in(&mut tx, id, now, correlation_id, None).await?;
        tx.commit().await.map_err(storage)?;
        Ok(booking)
    }

    /// Marks a pending booking as paid, unless its hold ended before `now`
    /// (even if the expiration job has not run yet), and writes
    /// `BookingPaid` so that the tickets get issued.
    ///
    /// # Errors
    /// [`BookingError::BookingNotFound`], [`BookingError::InvalidTransition`]
    /// or [`BookingError::Storage`].
    pub async fn confirm_payment(
        &self,
        id: BookingId,
        now: DateTime<Utc>,
    ) -> Result<Reservation, BookingError> {
        let mut tx = self.pool.begin().await.map_err(storage)?;
        let mut booking = locked(&mut tx, id).await?;
        current_state(&booking, now)
            .to_domain(booking.expires_at)
            .check_transition(&BookingStatus::Paid)?;
        mark_paid(&mut tx, &booking, now, None).await?;
        tx.commit().await.map_err(storage)?;
        booking.state = BookingState::Paid;
        Ok(booking)
    }

    /// Free places of a session right now.
    ///
    /// # Errors
    /// [`BookingError::SessionNotFound`] or [`BookingError::Storage`].
    pub async fn availability(
        &self,
        session: SessionId,
    ) -> Result<SessionAvailability, BookingError> {
        let row = sqlx::query!(
            "select capacity, sold from sessions where id = $1",
            session.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?
        .ok_or(BookingError::SessionNotFound(session))?;
        Ok(SessionAvailability::from_columns(
            *session.as_uuid(),
            row.capacity,
            row.sold,
        ))
    }

    /// The booking created earlier with this idempotency key, if any.
    async fn find_by_key(&self, key: &str) -> Result<Option<Reservation>, BookingError> {
        let Some(row) = sqlx::query!(
            r#"select id, session_id, quantity, status, total_cents, expires_at as "expires_at!"
               from bookings
               where idempotency_key = $1"#,
            key
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(storage)?
        else {
            return Ok(None);
        };
        Ok(Some(Reservation {
            id: BookingId::from(row.id),
            session: SessionId::from(row.session_id),
            quantity: u32::try_from(row.quantity).unwrap_or(0),
            total: Money::from_cents(row.total_cents),
            expires_at: row.expires_at,
            state: BookingState::parse(&row.status)?,
            replayed: true,
            retries: 0,
            availability: None,
        }))
    }

    /// The pricing policy of chapter 05, with the occupancy **before** this
    /// booking: the dynamic price of a concert rises as it fills up.
    fn price(&self, taken: &Taken, quantity: u32) -> Result<Money, BookingError> {
        let kind: ShowKind = taken
            .kind
            .parse()
            .map_err(|_| BookingError::Storage("corrupt show kind".into()))?;
        let occupancy_bp =
            i64::from(taken.sold_before) * i64::from(FULL_BP) / i64::from(taken.capacity.max(1));
        let request = PriceRequest {
            base: Money::from_cents(taken.price_cents),
            occupancy_bp: u32::try_from(occupancy_bp).unwrap_or(FULL_BP),
            sessions: 1,
        };
        calculate_total(&self.policies, kind, &request, quantity)
    }
}

/// What a payment confirmation from the saga ended up doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settlement {
    /// The booking was pending and is now paid.
    Paid,
    /// It was already paid or issued: a duplicate, nothing to do.
    AlreadyPaid,
    /// It had expired or been cancelled: the money must go back, and
    /// `RefundRequested` was written.
    RefundRequested,
}

/// Applies a confirmed payment inside `tx`. Unlike
/// [`BookingStore::confirm_payment`], a payment that cannot be applied is
/// not an error: the money was taken, so it asks for a refund.
///
/// # Errors
/// [`BookingError::BookingNotFound`] (the payment overtook the booking:
/// retry later) or [`BookingError::Storage`].
pub async fn settle_payment(
    tx: &mut PgConnection,
    id: BookingId,
    now: DateTime<Utc>,
    correlation_id: Option<String>,
) -> Result<Settlement, BookingError> {
    let booking = locked(tx, id).await?;
    match current_state(&booking, now) {
        BookingState::Pending => {
            mark_paid(tx, &booking, now, correlation_id).await?;
            Ok(Settlement::Paid)
        }
        BookingState::Paid | BookingState::Issued => Ok(Settlement::AlreadyPaid),
        BookingState::Expired | BookingState::Cancelled => {
            let event = DomainEvent::RefundRequested { booking_id: id };
            announce(tx, event, correlation_id, now).await?;
            Ok(Settlement::RefundRequested)
        }
    }
}

/// Cancels a booking inside `tx`: gives its places back and writes
/// `BookingCancelled` with `reason`.
///
/// # Errors
/// [`BookingError::BookingNotFound`], [`BookingError::InvalidTransition`]
/// (already cancelled, expired or issued) or [`BookingError::Storage`].
pub async fn cancel_in(
    tx: &mut PgConnection,
    id: BookingId,
    now: DateTime<Utc>,
    correlation_id: Option<String>,
    reason: Option<String>,
) -> Result<Reservation, BookingError> {
    let mut booking = locked(tx, id).await?;
    booking
        .state
        .to_domain(booking.expires_at)
        .check_transition(&BookingStatus::Cancelled {
            reason: String::new(),
        })?;

    sqlx::query!(
        "update bookings set status = 'cancelled' where id = $1",
        id.as_uuid()
    )
    .execute(&mut *tx)
    .await
    .map_err(storage)?;
    // The status check above makes this run once per booking: cancelling
    // twice can never give the places back twice.
    let session = sqlx::query!(
        "update sessions set sold = sold - $2 where id = $1 returning capacity, sold",
        booking.session.as_uuid(),
        i32::try_from(booking.quantity).unwrap_or(0),
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(storage)?;
    let event = DomainEvent::BookingCancelled {
        booking_id: id,
        reason,
    };
    announce(tx, event, correlation_id, now).await?;

    booking.state = BookingState::Cancelled;
    booking.availability = Some(SessionAvailability::from_columns(
        *booking.session.as_uuid(),
        session.capacity,
        session.sold,
    ));
    Ok(booking)
}

/// Marks a paid booking as issued inside `tx`, once its tickets exist.
///
/// # Errors
/// [`BookingError::BookingNotFound`], [`BookingError::InvalidTransition`]
/// or [`BookingError::Storage`].
pub async fn issue_in(tx: &mut PgConnection, id: BookingId) -> Result<(), BookingError> {
    let booking = locked(tx, id).await?;
    booking
        .state
        .to_domain(booking.expires_at)
        .check_transition(&BookingStatus::Issued { tickets: 0 })?;
    sqlx::query!(
        "update bookings set status = 'issued' where id = $1",
        id.as_uuid()
    )
    .execute(&mut *tx)
    .await
    .map_err(storage)?;
    Ok(())
}

/// The state that counts at `now`: a pending booking whose hold has ended
/// is expired, even if the expiration job has not marked it yet.
fn current_state(booking: &Reservation, now: DateTime<Utc>) -> BookingState {
    if booking.state == BookingState::Pending && booking.expires_at <= now {
        BookingState::Expired
    } else {
        booking.state
    }
}

/// Sets `paid` and writes `BookingPaid`.
async fn mark_paid(
    tx: &mut PgConnection,
    booking: &Reservation,
    now: DateTime<Utc>,
    correlation_id: Option<String>,
) -> Result<(), BookingError> {
    sqlx::query!(
        "update bookings set status = 'paid' where id = $1",
        booking.id.as_uuid()
    )
    .execute(&mut *tx)
    .await
    .map_err(storage)?;
    let event = DomainEvent::BookingPaid {
        booking_id: booking.id,
        session_id: booking.session,
        quantity: booking.quantity,
    };
    announce(tx, event, correlation_id, now).await
}

/// Writes `event` to the outbox inside `tx`; the relay publishes it after
/// the commit.
async fn announce(
    tx: &mut PgConnection,
    event: DomainEvent,
    correlation_id: Option<String>,
    now: DateTime<Utc>,
) -> Result<(), BookingError> {
    outbox::enqueue(tx, &[Envelope::new(event, correlation_id, now)])
        .await
        .map_err(storage)
}

/// Reads a booking and locks its row until the transaction ends, so that a
/// payment and a cancellation of the same booking cannot interleave.
async fn locked(tx: &mut PgConnection, id: BookingId) -> Result<Reservation, BookingError> {
    let row = sqlx::query!(
        r#"select session_id, quantity, status, total_cents, expires_at as "expires_at!"
           from bookings where id = $1
           for update"#,
        id.as_uuid()
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(storage)?
    .ok_or(BookingError::BookingNotFound(id))?;
    Ok(Reservation {
        id,
        session: SessionId::from(row.session_id),
        quantity: u32::try_from(row.quantity).unwrap_or(0),
        total: Money::from_cents(row.total_cents),
        expires_at: row.expires_at,
        state: BookingState::parse(&row.status)?,
        replayed: false,
        retries: 0,
        availability: None,
    })
}

/// A. **Conditional update.** The check (`sold + n <= capacity`) and the
/// write happen in one statement. PostgreSQL locks the row while it updates
/// it; a concurrent update of the same row waits, and then **re-evaluates the
/// `where` against the committed row**. So two buyers can never both see the
/// last place free: the second one finds `sold` already increased.
async fn take_atomic(
    tx: &mut PgConnection,
    session: SessionId,
    places: i32,
) -> Result<Taken, BookingError> {
    let row = sqlx::query!(
        r#"update sessions s
              set sold = s.sold + $2
             from shows sh
            where s.id = $1 and sh.id = s.show_id and s.sold + $2 <= s.capacity
        returning s.capacity, s.sold - $2 as "sold_before!", s.price_cents, sh.kind"#,
        session.as_uuid(),
        places,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(storage)?;

    match row {
        Some(row) => Ok(Taken {
            capacity: row.capacity,
            sold_before: row.sold_before,
            price_cents: row.price_cents,
            kind: row.kind,
            retries: 0,
        }),
        // No row: either the session does not exist or it has no room.
        None => Err(why_not(tx, session, places).await),
    }
}

/// B. **Pessimistic lock.** `for update` locks the session row until the
/// transaction ends: other bookings of the same session queue up behind it.
/// Rust can then read, decide and write safely, at the price of holding the
/// lock for two round trips.
async fn take_pessimistic(
    tx: &mut PgConnection,
    session: SessionId,
    places: i32,
) -> Result<Taken, BookingError> {
    let row = sqlx::query!(
        "select s.capacity, s.sold, s.price_cents, sh.kind
           from sessions s join shows sh on sh.id = s.show_id
          where s.id = $1
            for update of s",
        session.as_uuid(),
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(storage)?
    .ok_or(BookingError::SessionNotFound(session))?;

    if row.sold + places > row.capacity {
        return Err(insufficient(places, row.capacity - row.sold));
    }
    sqlx::query!(
        "update sessions set sold = sold + $2 where id = $1",
        session.as_uuid(),
        places,
    )
    .execute(&mut *tx)
    .await
    .map_err(storage)?;

    Ok(Taken {
        capacity: row.capacity,
        sold_before: row.sold,
        price_cents: row.price_cents,
        kind: row.kind,
        retries: 0,
    })
}

/// C. **Optimistic lock**, like JPA's `@Version`. Read without locking,
/// decide, and write only if `version` is still the one read. If another
/// transaction got there first, the `update` matches no row and we read
/// again, at most `max_retries` more times.
async fn take_optimistic(
    tx: &mut PgConnection,
    session: SessionId,
    places: i32,
    max_retries: u32,
) -> Result<Taken, BookingError> {
    for attempt in 0..=max_retries {
        let row = sqlx::query!(
            "select s.capacity, s.sold, s.version, s.price_cents, sh.kind
               from sessions s join shows sh on sh.id = s.show_id
              where s.id = $1",
            session.as_uuid(),
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(storage)?
        .ok_or(BookingError::SessionNotFound(session))?;

        if row.sold + places > row.capacity {
            return Err(insufficient(places, row.capacity - row.sold));
        }
        let updated = sqlx::query!(
            "update sessions set sold = sold + $2, version = version + 1
              where id = $1 and version = $3",
            session.as_uuid(),
            places,
            row.version,
        )
        .execute(&mut *tx)
        .await
        .map_err(storage)?;

        if updated.rows_affected() == 1 {
            return Ok(Taken {
                capacity: row.capacity,
                sold_before: row.sold,
                price_cents: row.price_cents,
                kind: row.kind,
                retries: attempt,
            });
        }
    }
    Err(BookingError::Storage(format!(
        "session too busy: gave up after {} attempts",
        max_retries + 1
    )))
}

/// Explains why the conditional update matched no row.
async fn why_not(tx: &mut PgConnection, session: SessionId, places: i32) -> BookingError {
    let available = sqlx::query_scalar!(
        "select capacity - sold from sessions where id = $1",
        session.as_uuid()
    )
    .fetch_optional(&mut *tx)
    .await;
    match available {
        Ok(Some(available)) => insufficient(places, available.unwrap_or(0)),
        Ok(None) => BookingError::SessionNotFound(session),
        Err(error) => storage(error),
    }
}

fn insufficient(requested: i32, available: i32) -> BookingError {
    BookingError::InsufficientCapacity {
        requested: u32::try_from(requested).unwrap_or(0),
        available: u32::try_from(available).unwrap_or(0),
    }
}

/// Converts a database error into the domain's [`BookingError::Storage`]:
/// the details go to the log, a generic message goes to the caller.
#[allow(
    clippy::needless_pass_by_value,
    reason = "by value so it can be passed as `map_err(storage)`"
)]
pub(crate) fn storage(error: sqlx::Error) -> BookingError {
    tracing::error!(%error, "booking store error");
    BookingError::Storage("database unavailable".into())
}
