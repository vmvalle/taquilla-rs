//! The in-memory catalog behind the asynchronous trait.

use std::future::{Future, ready};
use std::sync::{PoisonError, RwLockReadGuard};

use taquilla_domain::catalog::{Catalog, Filter, SharedCatalog, page};
use taquilla_domain::show::Show;
use taquilla_domain::{ShowId, ShowRepository, publish};

use super::{CatalogRepository, Found, RepoError, ShowSummary};

/// The catalog of chapters 06 and 08 in an `Arc<RwLock<_>>`. Cloning it
/// clones the `Arc`, not the shows.
#[derive(Debug, Clone, Default)]
pub struct MemoryRepository {
    catalog: SharedCatalog,
}

impl MemoryRepository {
    /// A repository over an already loaded catalog.
    #[must_use]
    pub fn new(catalog: Catalog) -> Self {
        Self {
            catalog: catalog.into_shared(),
        }
    }

    fn read(&self) -> Result<RwLockReadGuard<'_, Catalog>, RepoError> {
        self.catalog.read().map_err(poisoned)
    }
}

// Nothing here waits: the lock is the standard one and is released before
// returning. So the work is done synchronously and wrapped in
// `std::future::ready`, a future that is complete from its first poll. An
// `async fn` with no `.await` would build a state machine for nothing
// (Clippy's `unused_async_trait_impl`).
impl CatalogRepository for MemoryRepository {
    fn search(
        &self,
        filter: &Filter,
        number: usize,
        size: usize,
    ) -> impl Future<Output = Result<Found, RepoError>> + Send {
        ready(self.read().map(|catalog| {
            let found: Vec<&Show> = catalog.search(filter).collect();
            // Only the page is copied into summaries; the other matches
            // are only counted.
            let shows = page(&found, number, size)
                .iter()
                .map(|&show| ShowSummary::from(show))
                .collect();
            Found {
                shows,
                total: found.len(),
            }
        }))
    }

    fn find(&self, id: ShowId) -> impl Future<Output = Result<Option<Show>, RepoError>> + Send {
        ready(self.read().map(|catalog| catalog.find(&id).cloned()))
    }

    fn publish(&self, show: Show) -> impl Future<Output = Result<(), RepoError>> + Send {
        let published = self
            .catalog
            .write()
            .map_err(poisoned)
            .and_then(|mut catalog| Ok(publish(&mut *catalog, show)?));
        ready(published)
    }
}

fn poisoned<T>(_: PoisonError<T>) -> RepoError {
    RepoError::Poisoned
}
