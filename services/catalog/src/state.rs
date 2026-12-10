//! Shared state handed to every handler.

use std::sync::Arc;

use taquilla_domain::catalog::{Catalog, SharedCatalog};
use taquilla_domain::clock::Clock;

/// What handlers need. Axum clones it for every request, so it must be
/// cheap to clone: two `Arc`s, two reference-count increments.
#[derive(Clone)]
pub struct AppState {
    /// The catalog, shared between requests.
    pub catalog: SharedCatalog,
    /// Business time. `dyn Clock` works here (unlike the async
    /// `PaymentGateway` of chapter 09) because `Clock` has no async methods.
    pub clock: Arc<dyn Clock>,
}

impl AppState {
    /// State over a catalog and a clock.
    #[must_use]
    pub fn new(catalog: Catalog, clock: Arc<dyn Clock>) -> Self {
        Self {
            catalog: catalog.into_shared(),
            clock,
        }
    }
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState").finish_non_exhaustive()
    }
}
