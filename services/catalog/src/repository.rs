//! Where the catalog is stored, behind one asynchronous trait.
//!
//! The handlers only know [`CatalogRepository`]. Two implementations:
//! [`MemoryRepository`] (the catalog of chapters 06 and 08, used by the HTTP
//! tests) and [`PgRepository`] (PostgreSQL through `SQLx`, used in production).

mod memory;
mod postgres;

use std::future::Future;

use taquilla_domain::catalog::Filter;
use taquilla_domain::show::Show;
use taquilla_domain::{PublishError, ShowId};
use thiserror::Error;

pub use memory::MemoryRepository;
pub use postgres::{MIGRATOR, PgRepository};

/// One page of a search, plus how many shows match in total.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The shows of the requested page, in publication order.
    pub shows: Vec<Show>,
    /// Matches across all pages.
    pub total: usize,
}

/// Why a repository operation failed.
#[derive(Debug, Error)]
pub enum RepoError {
    /// The show breaks a domain rule or its id is taken.
    #[error(transparent)]
    Publish(#[from] PublishError),
    /// The database failed or could not be reached.
    #[error("database error")]
    Database(#[from] sqlx::Error),
    /// The show is valid for the domain but cannot be stored (e.g. more
    /// places than an `integer` column holds).
    #[error("cannot store: {0}")]
    Unsupported(String),
    /// The database returned data the domain does not accept.
    #[error("corrupt row: {0}")]
    CorruptRow(String),
    /// A thread panicked while holding the in-memory catalog lock.
    #[error("the catalog lock is poisoned")]
    Poisoned,
}

/// Storage of the catalog.
///
/// Each method is declared as `fn .. -> impl Future<Output = ..> + Send`
/// instead of `async fn`: that is how a trait promises that its futures can
/// move between threads, which Axum requires of handlers. Implementations
/// still write plain `async fn`, and the compiler checks the promise.
///
/// The trait is not *dyn-compatible* (each implementation returns its own
/// future type), so the state is generic over it: `AppState<R>`.
pub trait CatalogRepository: Clone + Send + Sync + 'static {
    /// Page `page` (from 0) of `size` shows that match `filter`.
    fn search(
        &self,
        filter: &Filter,
        page: usize,
        size: usize,
    ) -> impl Future<Output = Result<Found, RepoError>> + Send;

    /// The show with this id, with its sessions.
    fn find(&self, id: ShowId) -> impl Future<Output = Result<Option<Show>, RepoError>> + Send;

    /// Validates and stores a new show with its sessions, all or nothing.
    fn publish(&self, show: Show) -> impl Future<Output = Result<(), RepoError>> + Send;
}
