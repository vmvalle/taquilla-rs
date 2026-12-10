//! Repositories as traits: the storage can change (memory today, Postgres in
//! module 11) without touching the code that uses it.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use thiserror::Error;

use crate::ids::ShowId;
use crate::show::Show;

/// Storage of shows. Synchronous and in memory for now; module 11 makes it
/// asynchronous.
pub trait ShowRepository {
    /// Inserts the show unless its id is taken; returns whether it inserted.
    fn insert(&mut self, show: Show) -> bool;
    /// The show with that id, borrowed from the repository.
    fn find(&self, id: &ShowId) -> Option<&Show>;
}

/// A `HashMap`-backed repository.
#[derive(Debug, Default)]
pub struct InMemoryShowRepository {
    shows: HashMap<ShowId, Show>,
}

impl InMemoryShowRepository {
    /// Number of stored shows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.shows.len()
    }

    /// Whether the repository is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shows.is_empty()
    }
}

impl ShowRepository for InMemoryShowRepository {
    fn insert(&mut self, show: Show) -> bool {
        // The entry API looks the key up once and either inserts or not.
        match self.shows.entry(show.id) {
            Entry::Occupied(_) => false,
            Entry::Vacant(slot) => {
                slot.insert(show);
                true
            }
        }
    }

    fn find(&self, id: &ShowId) -> Option<&Show> {
        self.shows.get(id)
    }
}

/// Why a show could not be published.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PublishError {
    /// The title is empty or blank.
    #[error("the title is empty")]
    EmptyTitle,
    /// The city is empty or blank.
    #[error("the city is empty")]
    EmptyCity,
    /// Another show already has this id.
    #[error("show {0} already exists")]
    AlreadyExists(ShowId),
}

/// Checks the rules every published show must follow, whatever the storage.
///
/// # Errors
/// [`PublishError::EmptyTitle`] or [`PublishError::EmptyCity`].
pub fn validate(show: &Show) -> Result<(), PublishError> {
    if show.title.trim().is_empty() {
        return Err(PublishError::EmptyTitle);
    }
    if show.city.trim().is_empty() {
        return Err(PublishError::EmptyCity);
    }
    Ok(())
}

/// Validates and stores a show in any repository.
///
/// Generic over `R`: there is one compiled copy per repository type and the
/// calls are static. The `&mut R` says the repository is borrowed mutably
/// only for the duration of the call.
///
/// # Errors
/// [`PublishError`] if the show is invalid or the id is taken.
pub fn publish<R: ShowRepository>(repo: &mut R, show: Show) -> Result<(), PublishError> {
    validate(&show)?;
    // `ShowId` is `Copy`: keep it for the error before `show` moves away.
    let id = show.id;
    if repo.insert(show) {
        Ok(())
    } else {
        Err(PublishError::AlreadyExists(id))
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::show::ShowKind;

    fn show(id: u128, title: &str) -> Show {
        Show {
            id: ShowId::from(Uuid::from_u128(id)),
            title: title.to_owned(),
            kind: ShowKind::Concert,
            city: "Madrid".to_owned(),
            venue: "WiZink Center".to_owned(),
            description: None,
            sessions: Vec::new(),
        }
    }

    #[test]
    fn publish_and_find() {
        let mut repo = InMemoryShowRepository::default();
        let id = ShowId::from(Uuid::from_u128(1));
        publish(&mut repo, show(1, "Rock")).unwrap();
        assert_eq!(repo.find(&id).map(|s| s.title.as_str()), Some("Rock"));
        assert_eq!(repo.len(), 1);
    }

    #[test]
    fn publish_rejects_duplicates_and_invalid_shows() {
        let mut repo = InMemoryShowRepository::default();
        let id = ShowId::from(Uuid::from_u128(1));
        publish(&mut repo, show(1, "Rock")).unwrap();
        assert_eq!(
            publish(&mut repo, show(1, "Pop")),
            Err(PublishError::AlreadyExists(id))
        );
        assert_eq!(
            publish(&mut repo, show(2, "  ")),
            Err(PublishError::EmptyTitle)
        );
        assert_eq!(
            repo.find(&id).map(|s| s.title.as_str()),
            Some("Rock"),
            "not overwritten"
        );
    }
}
