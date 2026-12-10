//! A test harness for the sale saga: the four consumers (booking, payments,
//! tickets, notifications) against one database, with an in-process bus
//! that the test controls. Without NATS, a test can deliver an event twice,
//! out of order or not at all, and check the result deterministically.
//!
//! `tests/restart.rs` runs the real thing over NATS `JetStream`.

use std::collections::{HashMap, HashSet};
use std::future::{Future, ready};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use sqlx::PgPool;
use taquilla_booking::{BookingConfig, BookingHandler, BookingStore};
use taquilla_catalog::PgRepository;
use taquilla_catalog::repository::CatalogRepository;
use taquilla_domain::clock::ManualClock;
use taquilla_domain::show::{Capacity, Session, Show, ShowKind};
use taquilla_domain::{BookingId, Money, SessionId, ShowId};
use taquilla_events::consumer::{Outcome, ProcessError, process};
use taquilla_events::outbox::{Outgoing, PublishError, Publisher, publish_pending};
use taquilla_events::{DomainEvent, Envelope};
use taquilla_notifications::NotificationsHandler;
use taquilla_payments::gateway::{Payment, PaymentError, PaymentGateway};
use taquilla_payments::saga::PaymentsHandler;
use taquilla_tickets::saga::TicketsHandler;
use uuid::Uuid;

/// The business time the tests start at.
#[must_use]
pub fn start() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 1, 12, 0, 0).unwrap()
}

/// Publishes a cinema show with one session of `capacity` places at 9 €,
/// and delivers the catalog's `ShowPublished` to booking, which stocks the
/// session: nothing can be sold before that.
///
/// Call it before selling anything: it relays the whole outbox.
///
/// # Panics
/// If the catalog refuses it, or the outbox held other events.
pub async fn session(pool: &PgPool, capacity: u32) -> SessionId {
    let session = SessionId::from(Uuid::new_v4());
    let show = Show {
        id: ShowId::from(Uuid::new_v4()),
        title: "Saga".into(),
        kind: ShowKind::Cinema,
        city: "Madrid".into(),
        venue: "Sala 1".into(),
        description: None,
        sessions: vec![Session {
            id: session,
            starts_at: start() + TimeDelta::days(7),
            price: Money::from_cents(900),
            capacity: Capacity::General { capacity },
        }],
    };
    PgRepository::new(pool.clone()).publish(show).await.unwrap();

    let bus = Collector::default();
    publish_pending(pool, &bus, 1_000).await.unwrap();
    let booking = BookingHandler::new(Arc::new(ManualClock::new(start())));
    for message in bus.0.into_inner().unwrap_or_else(PoisonError::into_inner) {
        let envelope: Envelope<DomainEvent> = serde_json::from_slice(&message.payload).unwrap();
        assert!(
            matches!(envelope.data, DomainEvent::ShowPublished { .. }),
            "publish the sessions before selling: {} would be lost",
            message.subject
        );
        process(pool, taquilla_booking::saga::CONSUMER, &envelope, &booking)
            .await
            .unwrap();
    }
    session
}

/// A payment gateway the test scripts: it rejects the bookings it is told
/// to, approves the rest, and counts every charge.
#[derive(Debug, Clone, Default)]
pub struct ScriptedGateway {
    script: Arc<Mutex<Script>>,
}

#[derive(Debug, Default)]
struct Script {
    reject: HashSet<BookingId>,
    charges: HashMap<BookingId, u32>,
    delay: Duration,
}

impl ScriptedGateway {
    fn script(&self) -> std::sync::MutexGuard<'_, Script> {
        self.script.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Rejects every charge of `booking` from now on.
    pub fn reject(&self, booking: BookingId) {
        self.script().reject.insert(booking);
    }

    /// Every charge takes this long.
    pub fn slow_down(&self, delay: Duration) {
        self.script().delay = delay;
    }

    /// Calls made for `booking`.
    #[must_use]
    pub fn charges(&self, booking: BookingId) -> u32 {
        self.script().charges.get(&booking).copied().unwrap_or(0)
    }

    /// Calls made in total.
    #[must_use]
    pub fn total_charges(&self) -> u32 {
        self.script().charges.values().sum()
    }
}

impl PaymentGateway for ScriptedGateway {
    fn charge(
        &self,
        booking: BookingId,
        amount: Money,
    ) -> impl Future<Output = Result<Payment, PaymentError>> + Send {
        // The lock is taken and released here, before the future is built:
        // a `MutexGuard` kept across the `.await` below would make the
        // future `!Send` (chapter 14).
        let (result, delay) = {
            let mut script = self.script();
            *script.charges.entry(booking).or_default() += 1;
            let result = if script.reject.contains(&booking) {
                Err(PaymentError::Rejected)
            } else {
                Ok(Payment { booking, amount })
            };
            (result, script.delay)
        };
        async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            result
        }
    }
}

/// A publisher that keeps the messages instead of sending them.
#[derive(Debug, Default)]
struct Collector(Mutex<Vec<Outgoing>>);

impl Publisher for Collector {
    fn publish(&self, message: Outgoing) -> impl Future<Output = Result<(), PublishError>> + Send {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(message);
        ready(Ok(()))
    }
}

/// The result of delivering one event to one consumer.
pub type Delivery = (&'static str, Result<Outcome, ProcessError>);

/// The four consumers, a manual clock and an in-process bus.
pub struct Saga {
    /// The database every service shares.
    pub pool: PgPool,
    /// Business time; tests move it forward to make holds expire.
    pub clock: Arc<ManualClock>,
    /// The scripted payment gateway.
    pub gateway: ScriptedGateway,
    /// Every event delivered so far, to deliver again as duplicates.
    pub delivered: Mutex<Vec<Envelope<DomainEvent>>>,
    store: BookingStore,
    booking: BookingHandler,
    payments: PaymentsHandler<ScriptedGateway>,
    tickets: TicketsHandler,
    notifications: NotificationsHandler,
}

impl std::fmt::Debug for Saga {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Saga").finish_non_exhaustive()
    }
}

impl Saga {
    /// Every service over `pool`, at [`start`].
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        let clock = Arc::new(ManualClock::new(start()));
        let gateway = ScriptedGateway::default();
        Self {
            store: BookingStore::new(pool.clone(), BookingConfig::default()),
            booking: BookingHandler::new(clock.clone()),
            payments: PaymentsHandler::new(gateway.clone(), Duration::from_secs(1), clock.clone()),
            tickets: TicketsHandler::new(clock.clone()),
            notifications: NotificationsHandler,
            pool,
            clock,
            gateway,
            delivered: Mutex::default(),
        }
    }

    /// The booking store, as the gRPC service uses it.
    #[must_use]
    pub const fn store(&self) -> &BookingStore {
        &self.store
    }

    /// Delivers one event to every consumer subscribed to its subject.
    ///
    /// `Handler` is not dyn-compatible (its method returns `impl Future`),
    /// so the consumers cannot sit in a `Vec<Box<dyn Handler>>`: each one is
    /// called by name.
    pub async fn deliver(&self, envelope: &Envelope<DomainEvent>) -> Vec<Delivery> {
        let subject = envelope.data.subject();
        let pool = &self.pool;
        let mut results = Vec::new();
        if taquilla_booking::saga::SUBJECTS.contains(&subject) {
            let consumer = taquilla_booking::saga::CONSUMER;
            results.push((
                consumer,
                process(pool, consumer, envelope, &self.booking).await,
            ));
        }
        if taquilla_payments::saga::SUBJECTS.contains(&subject) {
            let consumer = taquilla_payments::saga::CONSUMER;
            results.push((
                consumer,
                process(pool, consumer, envelope, &self.payments).await,
            ));
        }
        if taquilla_tickets::saga::SUBJECTS.contains(&subject) {
            let consumer = taquilla_tickets::saga::CONSUMER;
            results.push((
                consumer,
                process(pool, consumer, envelope, &self.tickets).await,
            ));
        }
        if taquilla_notifications::SUBJECTS.contains(&subject) {
            let consumer = taquilla_notifications::CONSUMER;
            results.push((
                consumer,
                process(pool, consumer, envelope, &self.notifications).await,
            ));
        }
        results
    }

    /// Relays and delivers events until the outbox is empty: the saga runs
    /// to the end. Returns how many events were delivered.
    ///
    /// # Panics
    /// If a delivery fails: the flows that use it must not fail.
    pub async fn settle(&self) -> usize {
        let mut count = 0;
        loop {
            let bus = Collector::default();
            let published = publish_pending(&self.pool, &bus, 1_000).await.unwrap();
            if published == 0 {
                return count;
            }
            for message in bus.0.into_inner().unwrap_or_else(PoisonError::into_inner) {
                let envelope: Envelope<DomainEvent> =
                    serde_json::from_slice(&message.payload).unwrap();
                for (consumer, result) in self.deliver(&envelope).await {
                    if let Err(error) = result {
                        panic!("{consumer} failed on {}: {error}", message.subject);
                    }
                }
                count += 1;
                self.delivered
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(envelope);
            }
        }
    }
}

/// The rules that must hold whatever happened, as readable violations.
///
/// - No session has more tickets than places.
/// - `sold` equals the places of the bookings still alive.
/// - An issued booking has exactly `quantity` tickets, and only issued
///   bookings have tickets.
/// - A paid or issued booking has a confirmed charge; any other charged
///   booking was rejected or refunded.
///
/// # Panics
/// If a query fails.
pub async fn violations(pool: &PgPool) -> Vec<String> {
    let checks = [
        (
            "more tickets than places",
            "select i.session_id::text from inventory i
               join tickets t on t.session_id = i.session_id
              group by i.session_id, i.capacity having count(*) > i.capacity",
        ),
        (
            "sold does not match the live bookings",
            "select i.session_id::text from inventory i
               left join bookings b on b.session_id = i.session_id and b.status in ('pending', 'paid', 'issued')
              group by i.session_id, i.sold having i.sold <> coalesce(sum(b.quantity), 0)",
        ),
        (
            "wrong number of tickets",
            "select b.id::text from bookings b
               left join tickets t on t.booking_id = b.id
              group by b.id, b.status, b.quantity
             having count(t.id) <> case when b.status = 'issued' then b.quantity else 0 end",
        ),
        (
            "charge does not match the booking",
            "select b.id::text from bookings b join charges c on c.booking_id = b.id
              where (b.status in ('paid', 'issued')) <> (c.status = 'confirmed')",
        ),
    ];
    let mut found = Vec::new();
    for (rule, query) in checks {
        let ids: Vec<String> = sqlx::query_scalar(query).fetch_all(pool).await.unwrap();
        found.extend(ids.into_iter().map(|id| format!("{rule}: {id}")));
    }
    found
}

/// The status of a booking.
///
/// # Panics
/// If the booking does not exist.
pub async fn status(pool: &PgPool, booking: BookingId) -> String {
    sqlx::query_scalar("select status from bookings where id = $1")
        .bind(booking.as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A table of the saga that is keyed by booking.
#[derive(Debug, Clone, Copy)]
pub enum Table {
    /// `charges` (payments).
    Charges,
    /// `tickets` (tickets).
    Tickets,
    /// `notifications` (notifications).
    Notifications,
}

/// How many rows of `table` belong to `booking`.
///
/// A fixed query per table: `SQLx` 0.9 refuses a `format!`-built SQL string
/// unless it is wrapped in `AssertSqlSafe`, to make injection risks visible.
///
/// # Panics
/// If the query fails.
pub async fn rows(pool: &PgPool, table: Table, booking: BookingId) -> i64 {
    let query = match table {
        Table::Charges => "select count(*) from charges where booking_id = $1",
        Table::Tickets => "select count(*) from tickets where booking_id = $1",
        Table::Notifications => "select count(*) from notifications where booking_id = $1",
    };
    sqlx::query_scalar(query)
        .bind(booking.as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

/// The kinds of notice a booking received, in order.
///
/// # Panics
/// If the query fails.
pub async fn notices(pool: &PgPool, booking: BookingId) -> Vec<String> {
    sqlx::query_scalar("select kind from notifications where booking_id = $1 order by id")
        .bind(booking.as_uuid())
        .fetch_all(pool)
        .await
        .unwrap()
}
