//! The catalog in PostgreSQL, through `SQLx`.
//!
//! Every query is written in SQL and checked against the schema **at
//! compile time** by `query!`/`query_as!`: a misspelt column or a wrong type
//! does not compile. Without a database at hand (CI), the macros read the
//! metadata saved by `cargo sqlx prepare` in `.sqlx/`.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use sqlx::types::Json;
use taquilla_domain::catalog::Filter;
use taquilla_domain::show::{Capacity, Session, Show, ShowKind};
use taquilla_domain::{Money, PublishError, SessionId, ShowId, validate};
use taquilla_events::{DomainEvent, Envelope, outbox};
use uuid::Uuid;

use super::{CatalogRepository, Found, RepoError, ShowSummary};

/// The SQL migrations of `migrations/`, embedded in the binary at compile
/// time. `MIGRATOR.run(&pool)` applies the pending ones at startup, like
/// Flyway; applied ones are recorded in `_sqlx_migrations`.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// The catalog stored in PostgreSQL. `PgPool` is already an `Arc` inside,
/// so cloning the repository shares the same pool.
#[derive(Debug, Clone)]
pub struct PgRepository {
    pool: PgPool,
}

impl PgRepository {
    /// A repository over a connection pool.
    #[must_use]
    pub const fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// The pool, for health checks and tests.
    #[must_use]
    pub const fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// Loads the sessions of every show in **one** query (`= any($1)`)
    /// instead of one query per show: the N+1 problem of a lazy JPA
    /// collection, avoided by hand.
    async fn with_sessions(&self, rows: Vec<ShowRow>) -> Result<Vec<Show>, RepoError> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let ids: Vec<Uuid> = rows.iter().map(|row| row.id).collect();
        let sessions = sqlx::query_as!(
            SessionRow,
            r#"select id, show_id, starts_at, price_cents, layout as "layout: Json<Capacity>", capacity
               from sessions
               where show_id = any($1)
               order by starts_at, id"#,
            &ids
        )
        .fetch_all(&self.pool)
        .await?;

        let mut shows = rows
            .into_iter()
            .map(Show::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        let position: HashMap<Uuid, usize> = ids
            .iter()
            .enumerate()
            .map(|(index, &id)| (id, index))
            .collect();
        for row in sessions {
            if let Some(show) = position.get(&row.show_id).and_then(|&i| shows.get_mut(i)) {
                show.sessions.push(Session::try_from(row)?);
            }
        }
        Ok(shows)
    }
}

impl CatalogRepository for PgRepository {
    async fn search(
        &self,
        filter: &Filter,
        number: usize,
        size: usize,
    ) -> Result<Found, RepoError> {
        // The same normalization as the in-memory catalog, compared with the
        // lowercased `*_key` columns written by `publish`.
        let Filter { kind, city, text } = filter.normalized();
        let kind = kind.map(ShowKind::as_str);
        let limit = i64::try_from(size).unwrap_or(i64::MAX);
        let offset = i64::try_from(number.saturating_mul(size)).unwrap_or(i64::MAX);

        // `$1::text is null or ..`: an absent criterion matches everything,
        // so one statement serves every combination of filters.
        let count = sqlx::query_scalar!(
            r#"select count(*) as "total!"
               from shows
               where ($1::text is null or kind = $1)
                 and ($2::text is null or city_key = $2)
                 and ($3::text is null or strpos(title_key, $3) > 0)"#,
            kind,
            city,
            text,
        )
        .fetch_one(&self.pool);
        // The page of shows with a summary of their sessions. The inner
        // `select` picks the page; `lateral` then runs the aggregate once
        // per show of the page, on the `sessions (show_id)` index. The
        // listing never reads the `layout` column of a session.
        let rows = sqlx::query_as!(
            SummaryRow,
            r#"select p.id, p.title, p.kind, p.city, p.venue, p.description,
                      s.session_count as "session_count!", s.first_session
               from (select id, title, kind, city, venue, description, seq
                       from shows
                      where ($1::text is null or kind = $1)
                        and ($2::text is null or city_key = $2)
                        and ($3::text is null or strpos(title_key, $3) > 0)
                      order by seq
                      limit $4 offset $5) p
               cross join lateral (select count(*) as session_count, min(starts_at) as first_session
                                     from sessions
                                    where show_id = p.id) s
               order by p.seq"#,
            kind,
            city,
            text,
            limit,
            offset,
        )
        .fetch_all(&self.pool);

        // Both queries at once, on two connections of the pool.
        let (total, rows) = tokio::try_join!(count, rows)?;
        Ok(Found {
            shows: rows
                .into_iter()
                .map(ShowSummary::try_from)
                .collect::<Result<_, _>>()?,
            total: usize::try_from(total).unwrap_or(usize::MAX),
        })
    }

    async fn find(&self, id: ShowId) -> Result<Option<Show>, RepoError> {
        let row = sqlx::query_as!(
            ShowRow,
            "select id, title, kind, city, venue, description from shows where id = $1",
            id.as_uuid()
        )
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(self.with_sessions(vec![row]).await?.pop())
    }

    async fn publish(&self, show: Show) -> Result<(), RepoError> {
        validate(&show)?;
        let sessions = SessionColumns::of(&show.sessions)?;

        // `begin` opens the transaction. If anything below returns early
        // with `?`, `tx` is dropped without `commit` and SQLx rolls back: the
        // show is never stored without its sessions.
        let mut tx = self.pool.begin().await?;

        // `on conflict do nothing` turns a duplicate id into "0 rows", which
        // reads better than decoding the unique-violation error code.
        let inserted = sqlx::query!(
            "insert into shows (id, title, kind, city, venue, description, title_key, city_key)
             values ($1, $2, $3, $4, $5, $6, $7, $8)
             on conflict (id) do nothing",
            show.id.as_uuid(),
            show.title,
            show.kind.as_str(),
            show.city,
            show.venue,
            show.description,
            show.title.to_lowercase(),
            show.city.to_lowercase(),
        )
        // `&mut *tx`: the query runs on the transaction's connection. `tx`
        // derefs to that connection; `&mut *` reborrows it for this call.
        .execute(&mut *tx)
        .await?;
        if inserted.rows_affected() == 0 {
            return Err(PublishError::AlreadyExists(show.id).into());
        }

        // Every session in one statement: `unnest` turns the parallel arrays
        // into rows.
        sqlx::query!(
            "insert into sessions (id, show_id, starts_at, price_cents, layout, capacity)
             select id, $1, starts_at, price_cents, layout, capacity
             from unnest($2::uuid[], $3::timestamptz[], $4::int8[], $5::jsonb[], $6::int4[])
                  as s (id, starts_at, price_cents, layout, capacity)",
            show.id.as_uuid(),
            &sessions.ids,
            &sessions.starts_at,
            &sessions.prices,
            &sessions.layouts as _,
            &sessions.capacities,
        )
        .execute(&mut *tx)
        .await?;

        // Announced in the same transaction (chapter 14): published to the
        // bus later by the relay, but only if the show was stored.
        // It carries capacity and price of every session: booking keeps its
        // own copy of what it sells instead of reading these tables.
        let event = DomainEvent::show_published(&show);
        outbox::enqueue(&mut tx, &[Envelope::new(event, None, Utc::now())]).await?;

        tx.commit().await?;
        Ok(())
    }
}

/// A row of `shows`, exactly as the database returns it. It is converted to
/// the domain with `TryFrom`, which checks what SQL cannot express.
#[derive(Debug)]
struct ShowRow {
    id: Uuid,
    title: String,
    kind: String,
    city: String,
    venue: String,
    description: Option<String>,
}

impl TryFrom<ShowRow> for Show {
    type Error = RepoError;

    fn try_from(row: ShowRow) -> Result<Self, Self::Error> {
        let kind = row
            .kind
            .parse()
            .map_err(|error| RepoError::CorruptRow(format!("show {}: {error}", row.id)))?;
        Ok(Self {
            id: ShowId::from_uuid(row.id),
            title: row.title,
            kind,
            city: row.city,
            venue: row.venue,
            description: row.description,
            sessions: Vec::new(),
        })
    }
}

/// A row of the listing query: a show and the summary of its sessions.
#[derive(Debug)]
struct SummaryRow {
    id: Uuid,
    title: String,
    kind: String,
    city: String,
    venue: String,
    description: Option<String>,
    session_count: i64,
    first_session: Option<DateTime<Utc>>,
}

impl TryFrom<SummaryRow> for ShowSummary {
    type Error = RepoError;

    fn try_from(row: SummaryRow) -> Result<Self, Self::Error> {
        let kind = row
            .kind
            .parse()
            .map_err(|error| RepoError::CorruptRow(format!("show {}: {error}", row.id)))?;
        Ok(Self {
            id: ShowId::from_uuid(row.id),
            title: row.title,
            kind,
            city: row.city,
            venue: row.venue,
            description: row.description,
            session_count: usize::try_from(row.session_count).unwrap_or(0),
            first_session: row.first_session,
        })
    }
}

/// A row of `sessions`. `layout` arrives as JSON and serde turns it into a
/// [`Capacity`]; `capacity` is the stored total, checked against it.
#[derive(Debug)]
struct SessionRow {
    id: Uuid,
    show_id: Uuid,
    starts_at: DateTime<Utc>,
    price_cents: i64,
    layout: Json<Capacity>,
    capacity: i32,
}

impl TryFrom<SessionRow> for Session {
    type Error = RepoError;

    fn try_from(row: SessionRow) -> Result<Self, Self::Error> {
        let Json(capacity) = row.layout;
        if u32::try_from(row.capacity).ok() != Some(capacity.total()) {
            return Err(RepoError::CorruptRow(format!(
                "session {}: capacity {} does not match its layout ({})",
                row.id,
                row.capacity,
                capacity.total()
            )));
        }
        Ok(Self {
            id: SessionId::from_uuid(row.id),
            starts_at: row.starts_at,
            price: Money::from_cents(row.price_cents),
            capacity,
        })
    }
}

/// The sessions of a show as column arrays, for the `unnest` insert.
struct SessionColumns<'a> {
    ids: Vec<Uuid>,
    starts_at: Vec<DateTime<Utc>>,
    prices: Vec<i64>,
    /// Borrowed: `Json(&capacity)` is serialized when the query is sent,
    /// with no intermediate `serde_json::Value`.
    layouts: Vec<Json<&'a Capacity>>,
    capacities: Vec<i32>,
}

impl<'a> SessionColumns<'a> {
    fn of(sessions: &'a [Session]) -> Result<Self, RepoError> {
        let mut columns = Self {
            ids: Vec::with_capacity(sessions.len()),
            starts_at: Vec::with_capacity(sessions.len()),
            prices: Vec::with_capacity(sessions.len()),
            layouts: Vec::with_capacity(sessions.len()),
            capacities: Vec::with_capacity(sessions.len()),
        };
        for session in sessions {
            let capacity = i32::try_from(session.capacity.total()).map_err(|_| {
                RepoError::Unsupported(format!("session {} has too many places", session.id))
            })?;
            columns.ids.push(*session.id.as_uuid());
            columns.starts_at.push(session.starts_at);
            columns.prices.push(session.price.cents());
            columns.layouts.push(Json(&session.capacity));
            columns.capacities.push(capacity);
        }
        Ok(columns)
    }
}
