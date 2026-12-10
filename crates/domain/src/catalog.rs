//! The in-memory catalog: load from JSON, search, group and paginate shows.
//!
//! The `catalog` service (module 10) puts HTTP in front of this type; the
//! logic lives here, where it can be tested without a server.

use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, RwLock};

use chrono::{DateTime, Utc};
use memchr::memmem::Finder;
use serde::Deserialize;
use thiserror::Error;

use crate::ids::ShowId;
use crate::repository::ShowRepository;
use crate::show::{Session, Show, ShowKind};
use crate::text::search_key;

/// Search criteria. Every field is optional: `None` means "any".
///
/// `Deserialize` lets a web framework build it straight from a query string
/// (`?kind=concert&city=madrid`) in module 10.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Filter {
    /// Kind of show.
    pub kind: Option<ShowKind>,
    /// Exact city, case-insensitive.
    pub city: Option<String>,
    /// Text contained in the title, case-insensitive.
    pub text: Option<String>,
}

impl Filter {
    /// The criteria as the search compares them: trimmed and lowercased,
    /// with blank texts turned into `None`.
    ///
    /// Every storage applies this same rule, so the in-memory catalog and
    /// the PostgreSQL repository of module 11 find exactly the same shows.
    ///
    /// ```
    /// use taquilla_domain::catalog::Filter;
    ///
    /// let filter = Filter { city: Some(" MADRID ".into()), text: Some("  ".into()), kind: None };
    /// assert_eq!(filter.normalized().city.as_deref(), Some("madrid"));
    /// assert_eq!(filter.normalized().text, None);
    /// ```
    #[must_use]
    pub fn normalized(&self) -> Self {
        Self {
            kind: self.kind,
            city: self.city.as_deref().and_then(search_key),
            text: self.text.as_deref().and_then(search_key),
        }
    }
}

/// Why a catalog could not be loaded.
#[derive(Debug, Error)]
pub enum CatalogError {
    /// The text is not valid JSON or does not match the model.
    #[error("invalid catalog JSON")]
    Json(#[from] serde_json::Error),
    /// Two shows share an id.
    #[error("show {0} appears more than once")]
    DuplicateId(ShowId),
}

/// Lowercased copies of what the filter compares, computed once per show so
/// that a search does not allocate a new `String` for every show it visits.
#[derive(Debug, Clone)]
struct SearchKey {
    title: String,
    city: String,
}

impl SearchKey {
    fn of(show: &Show) -> Self {
        Self {
            title: show.title.to_lowercase(),
            city: show.city.to_lowercase(),
        }
    }
}

/// Shows in insertion order, plus an index by id.
///
/// `shows` and `keys` are parallel vectors (same position, same show): the
/// search walks both together with `zip`. `by_id` maps an id to that
/// position, so a lookup by id is O(1) instead of a linear scan.
#[derive(Debug, Default)]
pub struct Catalog {
    shows: Vec<Show>,
    keys: Vec<SearchKey>,
    by_id: HashMap<ShowId, usize>,
}

impl Catalog {
    /// An empty catalog.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a catalog from a list of shows.
    ///
    /// # Errors
    /// [`CatalogError::DuplicateId`] if two shows share an id.
    pub fn from_shows(shows: Vec<Show>) -> Result<Self, CatalogError> {
        let mut catalog = Self {
            shows: Vec::with_capacity(shows.len()),
            keys: Vec::with_capacity(shows.len()),
            by_id: HashMap::with_capacity(shows.len()),
        };
        // `into_iter` consumes the vector: each `Show` moves into the
        // catalog without being cloned.
        for show in shows {
            let id = show.id;
            if !catalog.insert(show) {
                return Err(CatalogError::DuplicateId(id));
            }
        }
        Ok(catalog)
    }

    /// Parses a JSON array of shows (the format of `data/seed.json`).
    ///
    /// # Errors
    /// [`CatalogError::Json`] if the text is not a valid catalog, or
    /// [`CatalogError::DuplicateId`].
    pub fn from_json(json: &str) -> Result<Self, CatalogError> {
        let shows: Vec<Show> = serde_json::from_str(json)?;
        Self::from_shows(shows)
    }

    /// The catalog as pretty-printed JSON, readable by [`Catalog::from_json`].
    ///
    /// # Errors
    /// Only if a value cannot be represented in JSON, which no domain type
    /// does; the `Result` comes from `serde_json`.
    pub fn to_json_pretty(&self) -> Result<String, CatalogError> {
        Ok(serde_json::to_string_pretty(&self.shows)?)
    }

    /// Number of shows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.shows.len()
    }

    /// Whether the catalog has no shows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shows.is_empty()
    }

    /// All shows, in insertion order. Returns a borrowed slice: no copies.
    #[must_use]
    pub fn shows(&self) -> &[Show] {
        &self.shows
    }

    /// Shows that match `filter`, lazily and in insertion order.
    ///
    /// Nothing is computed until the caller consumes the iterator (`collect`,
    /// `count`, `for`...). The criteria are normalized once here, not once
    /// per show.
    ///
    /// `+ use<'_>` says the iterator borrows only `self`, not `filter`: the
    /// caller may drop the filter while still iterating. Chapter 08 explains
    /// lifetimes in detail.
    pub fn search(&self, filter: &Filter) -> impl Iterator<Item = &Show> + use<'_> {
        let Filter { kind, city, text } = filter.normalized();
        // `str::contains` prepares a substring searcher on every call, that
        // is, once per show. A `Finder` is prepared once per search and then
        // scans with SIMD. Measured in chapter 17: almost twice as fast on
        // 10,000 shows. `into_owned` frees it from the borrow of `text`.
        let text = text.map(|t| Finder::new(t.as_bytes()).into_owned());

        self.shows
            .iter()
            .zip(&self.keys)
            .filter(move |(show, _)| kind.is_none_or(|k| show.kind == k))
            .filter(move |(_, key)| city.as_deref().is_none_or(|c| key.city == c))
            .filter(move |(_, key)| {
                text.as_ref()
                    .is_none_or(|finder| finder.find(key.title.as_bytes()).is_some())
            })
            .map(|(show, _)| show)
    }

    /// Shows grouped by kind.
    ///
    /// Written as a loop on purpose: `entry(..).or_default().push(..)` reads
    /// better than the equivalent `fold`.
    #[must_use]
    pub fn by_kind(&self) -> HashMap<ShowKind, Vec<&Show>> {
        let mut groups: HashMap<ShowKind, Vec<&Show>> = HashMap::new();
        for show in &self.shows {
            groups.entry(show.kind).or_default().push(show);
        }
        groups
    }

    /// Distinct cities, sorted. A `BTreeSet` keeps its elements ordered and
    /// unique; the `&str` borrow from the catalog instead of copying.
    #[must_use]
    pub fn cities(&self) -> BTreeSet<&str> {
        self.shows.iter().map(|show| show.city.as_str()).collect()
    }

    /// Total places across every session of every show.
    ///
    /// The accumulator loop becomes a chain: `flat_map` flattens the sessions
    /// of all shows into a single sequence.
    #[must_use]
    pub fn total_places(&self) -> u64 {
        self.shows
            .iter()
            .flat_map(|show| &show.sessions)
            .map(|session| u64::from(session.capacity.total()))
            .sum()
    }

    /// The next `limit` sessions that start after `now`, earliest first,
    /// with the show each one belongs to.
    #[must_use]
    pub fn upcoming(&self, now: DateTime<Utc>, limit: usize) -> Vec<(&Show, &Session)> {
        let mut upcoming: Vec<(&Show, &Session)> = self
            .shows
            .iter()
            .flat_map(|show| show.sessions.iter().map(move |session| (show, session)))
            .filter(|(_, session)| session.starts_at > now)
            .collect();
        // Unstable sort: faster, no extra allocation; equal dates may swap.
        upcoming.sort_unstable_by_key(|(_, session)| session.starts_at);
        upcoming.truncate(limit);
        upcoming
    }
}

/// A catalog shared by many threads: several owners (`Arc`) and many
/// simultaneous readers or one writer (`RwLock`).
///
/// ```
/// use std::sync::Arc;
/// use taquilla_domain::catalog::{Catalog, Filter};
///
/// let shared = Catalog::new().into_shared();
/// let reader = Arc::clone(&shared); // a new owner, not a copy of the catalog
/// let handle = std::thread::spawn(move || reader.read().unwrap().len());
/// assert_eq!(handle.join().unwrap(), 0);
/// ```
pub type SharedCatalog = Arc<RwLock<Catalog>>;

impl Catalog {
    /// Wraps the catalog to share it between threads.
    #[must_use]
    pub fn into_shared(self) -> SharedCatalog {
        Arc::new(RwLock::new(self))
    }
}

impl ShowRepository for Catalog {
    fn insert(&mut self, show: Show) -> bool {
        match self.by_id.entry(show.id) {
            Entry::Occupied(_) => false,
            Entry::Vacant(slot) => {
                slot.insert(self.shows.len());
                self.keys.push(SearchKey::of(&show));
                self.shows.push(show);
                true
            }
        }
    }

    fn find(&self, id: &ShowId) -> Option<&Show> {
        // `get` on the slice instead of `[]`: no panic path, even if the
        // index were ever out of sync.
        self.by_id.get(id).and_then(|&index| self.shows.get(index))
    }
}

/// Page `number` (from 0) of `size` items. Out-of-range pages are empty,
/// never a panic.
///
/// Generic over `T`: works for `&[Show]`, `&[&Show]` or anything else.
///
/// ```
/// use taquilla_domain::catalog::page;
///
/// let items = [1, 2, 3, 4, 5];
/// assert_eq!(page(&items, 0, 2), &[1, 2]);
/// assert_eq!(page(&items, 2, 2), &[5]);
/// assert!(page(&items, 9, 2).is_empty());
/// ```
#[must_use]
pub fn page<T>(items: &[T], number: usize, size: usize) -> &[T] {
    let start = number.saturating_mul(size).min(items.len());
    let end = start.saturating_add(size).min(items.len());
    &items[start..end]
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use uuid::Uuid;

    use super::*;

    const SEED: &str = include_str!("../../../data/seed.json");

    fn seed() -> Catalog {
        Catalog::from_json(SEED).expect("data/seed.json is a valid catalog")
    }

    fn filter(kind: Option<ShowKind>, city: Option<&str>, text: Option<&str>) -> Filter {
        Filter {
            kind,
            city: city.map(str::to_owned),
            text: text.map(str::to_owned),
        }
    }

    #[test]
    fn seed_has_four_shows_of_each_kind_in_three_cities() {
        let catalog = seed();
        assert_eq!(catalog.len(), 12);
        let groups = catalog.by_kind();
        for kind in [ShowKind::Concert, ShowKind::Sports, ShowKind::Cinema] {
            assert_eq!(groups[&kind].len(), 4, "{kind:?}");
        }
        assert_eq!(
            catalog.cities().into_iter().collect::<Vec<_>>(),
            ["Barcelona", "Madrid", "Sevilla"]
        );
    }

    #[test]
    fn search_table() {
        use ShowKind::{Cinema, Concert, Sports};
        let catalog = seed();
        // (filter, expected titles in insertion order)
        let cases: [(Filter, &[&str]); 7] = [
            (
                filter(Some(Concert), Some("madrid"), None),
                &["Noche de jazz", "Rock en el Palacio"],
            ),
            (
                filter(None, Some("SEVILLA"), None),
                &["Flamenco de madrugada", "Final de copa", "Noche de terror"],
            ),
            (
                filter(None, None, Some("noche")),
                &["Noche de jazz", "Noche de terror"],
            ),
            (
                filter(Some(Cinema), None, Some("  noche ")),
                &["Noche de terror"],
            ),
            (
                filter(Some(Sports), Some("Barcelona"), None),
                &["Clásico de balonmano", "Maratón popular"],
            ),
            (filter(None, Some("Bilbao"), None), &[]),
            (filter(Some(Concert), None, Some("CLÁSICO")), &[]),
        ];
        for (f, expected) in &cases {
            let titles: Vec<&str> = catalog.search(f).map(|s| s.title.as_str()).collect();
            assert_eq!(&titles, expected, "{f:?}");
        }
        assert_eq!(
            catalog.search(&Filter::default()).count(),
            12,
            "no criteria"
        );
    }

    #[test]
    fn search_ignores_case_beyond_ascii() {
        let catalog = seed();
        let found: Vec<_> = catalog
            .search(&filter(None, None, Some("CLÁSICO")))
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(found, ["Clásico de balonmano"]);
    }

    #[test]
    fn the_iterator_outlives_the_filter() {
        let catalog = seed();
        let results = {
            let f = filter(Some(ShowKind::Cinema), None, None);
            catalog.search(&f)
        }; // `f` is dropped here; the iterator only borrows `catalog`
        assert_eq!(results.count(), 4);
    }

    #[test]
    fn pages() {
        let catalog = seed();
        let all: Vec<&Show> = catalog.search(&Filter::default()).collect();
        assert_eq!(page(&all, 0, 5).len(), 5);
        assert_eq!(page(&all, 2, 5).len(), 2);
        assert_eq!(page(&all, 3, 5), &[] as &[&Show]);
        assert!(page(&all, usize::MAX, usize::MAX).is_empty(), "no overflow");
        assert_eq!(page(&all, 0, 0), &[] as &[&Show]);
    }

    #[test]
    fn find_by_id_and_reject_duplicates() {
        let mut catalog = seed();
        let id = ShowId::from(Uuid::parse_str("5b0f6a1e-0000-4000-8000-000000000005").unwrap());
        assert_eq!(
            catalog.find(&id).map(|s| s.title.as_str()),
            Some("Final de copa")
        );

        let copy = catalog.find(&id).cloned().unwrap();
        assert!(!catalog.insert(copy.clone()));
        assert!(matches!(
            Catalog::from_shows(vec![copy.clone(), copy]),
            Err(CatalogError::DuplicateId(dup)) if dup == id
        ));
    }

    #[test]
    fn json_round_trip() {
        let catalog = seed();
        let again = Catalog::from_json(&catalog.to_json_pretty().unwrap()).unwrap();
        assert_eq!(again.shows(), catalog.shows());
    }

    #[test]
    fn broken_json_keeps_the_cause() {
        let error = Catalog::from_json(r#"[{"title": "no id"}]"#).unwrap_err();
        assert!(matches!(error, CatalogError::Json(_)));
        let cause = std::error::Error::source(&error).unwrap().to_string();
        assert!(cause.contains("missing field `id`"), "{cause}");
    }

    #[test]
    fn upcoming_sessions_are_sorted_and_limited() {
        let catalog = seed();
        let now = Utc.with_ymd_and_hms(2027, 3, 1, 0, 0, 0).unwrap();
        let next: Vec<_> = catalog
            .upcoming(now, 3)
            .into_iter()
            .map(|(show, session)| (show.title.as_str(), session.starts_at.to_rfc3339()))
            .collect();
        assert_eq!(
            next,
            [
                ("Maratón popular", "2027-03-07T08:00:00+00:00".to_owned()),
                ("Noche de jazz", "2027-03-14T20:00:00+00:00".to_owned()),
                (
                    "Derbi de baloncesto",
                    "2027-03-21T17:00:00+00:00".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn total_places_adds_every_session() {
        let catalog = seed();
        let by_loop = {
            let mut total = 0_u64;
            for show in catalog.shows() {
                for session in &show.sessions {
                    total += u64::from(session.capacity.total());
                }
            }
            total
        };
        assert_eq!(catalog.total_places(), by_loop);
    }
}
