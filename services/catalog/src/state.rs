//! Shared state handed to every handler.

use std::sync::Arc;

use taquilla_domain::clock::Clock;

use crate::repository::CatalogRepository;

/// What handlers need, generic over where the catalog is stored.
///
/// Axum clones it for every request, so it must be cheap to clone: `R` is
/// an `Arc` inside (`SharedCatalog` or `PgPool`) and the clock is another.
/// Each `R` gets its own compiled copy of the handlers, with static calls.
#[derive(Clone)]
pub struct AppState<R> {
    /// The catalog storage.
    pub repo: R,
    /// Business time. `dyn Clock` works here (unlike the repository)
    /// because `Clock` has no async methods.
    pub clock: Arc<dyn Clock>,
}

impl<R: CatalogRepository> AppState<R> {
    /// State over a repository and a clock.
    #[must_use]
    pub fn new(repo: R, clock: Arc<dyn Clock>) -> Self {
        Self { repo, clock }
    }
}

impl<R> std::fmt::Debug for AppState<R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState").finish_non_exhaustive()
    }
}
