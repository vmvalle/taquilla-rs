//! What travels over HTTP. The API contract is kept apart from the domain
//! types: the domain can change (new fields, renamed types) without breaking
//! clients, and the conversion is the place to validate.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use taquilla_domain::catalog::Filter;
use taquilla_domain::query::{Query, QueryError};
use taquilla_domain::show::{Capacity, Session, Show, ShowKind};
use taquilla_domain::{Money, SessionId, ShowId};
use thiserror::Error;
use uuid::Uuid;

use crate::repository::ShowSummary;

/// A show as the API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShowDto {
    /// Identifier.
    pub id: ShowId,
    /// Title.
    pub title: String,
    /// Concert, sports or cinema.
    pub kind: ShowKind,
    /// City.
    pub city: String,
    /// Venue.
    pub venue: String,
    /// Optional description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Number of sessions (details at `/shows/{id}/sessions`).
    pub session_count: usize,
    /// Start of the earliest session, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_session: Option<DateTime<Utc>>,
}

impl From<&Show> for ShowDto {
    fn from(show: &Show) -> Self {
        Self {
            id: show.id,
            title: show.title.clone(),
            kind: show.kind,
            city: show.city.clone(),
            venue: show.venue.clone(),
            description: show.description.clone(),
            session_count: show.sessions.len(),
            first_session: show.sessions.iter().map(|s| s.starts_at).min(),
        }
    }
}

impl From<ShowSummary> for ShowDto {
    /// By value: the strings of the summary **move** into the DTO, so a
    /// page of results is answered without copying any text.
    fn from(show: ShowSummary) -> Self {
        Self {
            id: show.id,
            title: show.title,
            kind: show.kind,
            city: show.city,
            venue: show.venue,
            description: show.description,
            session_count: show.session_count,
            first_session: show.first_session,
        }
    }
}

/// A session with its capacity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionDto {
    /// Identifier.
    pub id: SessionId,
    /// Start time.
    pub starts_at: DateTime<Utc>,
    /// Total places; nothing is sold yet, so all are available (module 12).
    pub available: u32,
    /// Base price of one ticket.
    pub price: Money,
    /// How the places are organized.
    pub capacity: Capacity,
}

impl From<&Session> for SessionDto {
    fn from(session: &Session) -> Self {
        Self {
            id: session.id,
            starts_at: session.starts_at,
            available: session.capacity.total(),
            price: session.price,
            capacity: session.capacity.clone(),
        }
    }
}

/// One page of results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    /// The items of this page.
    pub items: Vec<T>,
    /// Page number, from 0.
    pub page: usize,
    /// Page size used.
    pub size: usize,
    /// Results across all pages.
    pub total: usize,
}

/// Query string of `GET /shows`.
///
/// `q` accepts the search syntax of chapter 08 (`noche city:Madrid`);
/// `kind` and `city`, when present, override what `q` says.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SearchParams {
    /// Free text plus optional `city:` and `kind:` filters.
    pub q: Option<String>,
    /// Kind of show.
    pub kind: Option<ShowKind>,
    /// City.
    pub city: Option<String>,
    /// Page number, from 0. Default 0.
    pub page: Option<usize>,
    /// Page size, clamped to 1..=100. Default 20.
    pub size: Option<usize>,
}

impl SearchParams {
    /// The domain filter: `q` parsed with the chapter 08 syntax, then
    /// `kind` and `city` on top.
    ///
    /// # Errors
    /// [`QueryError`] if `q` names an unknown kind.
    pub fn filter(&self) -> Result<Filter, QueryError> {
        let mut filter = match self.q.as_deref() {
            Some(q) => Filter::try_from(Query::parse(q))?,
            None => Filter::default(),
        };
        if self.kind.is_some() {
            filter.kind = self.kind;
        }
        if self.city.is_some() {
            filter.city.clone_from(&self.city);
        }
        Ok(filter)
    }
}

/// Body of `POST /shows`.
#[derive(Debug, Clone, Deserialize)]
pub struct NewShowDto {
    /// Title; must not be blank.
    pub title: String,
    /// Kind of show.
    pub kind: ShowKind,
    /// City; must not be blank.
    pub city: String,
    /// Venue.
    pub venue: String,
    /// Optional description.
    #[serde(default)]
    pub description: Option<String>,
    /// At least one, all in the future.
    pub sessions: Vec<NewSessionDto>,
}

/// A session in a [`NewShowDto`].
#[derive(Debug, Clone, Deserialize)]
pub struct NewSessionDto {
    /// Start time; must be in the future.
    pub starts_at: DateTime<Utc>,
    /// Base price of one ticket; must not be negative.
    pub price: Money,
    /// Places; must be more than zero.
    pub capacity: Capacity,
}

/// A new show that breaks a rule.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum InvalidShow {
    /// No sessions given.
    #[error("a show needs at least one session")]
    NoSessions,
    /// A session starts at or before the current time.
    #[error("session {index} starts in the past ({starts_at})")]
    PastSession {
        /// Position of the session in the request.
        index: usize,
        /// Its start time.
        starts_at: DateTime<Utc>,
    },
    /// A session has no places.
    #[error("session {index} has no places")]
    EmptyCapacity {
        /// Position of the session in the request.
        index: usize,
    },
    /// A session has a negative price.
    #[error("session {index} has a negative price")]
    NegativePrice {
        /// Position of the session in the request.
        index: usize,
    },
}

impl NewShowDto {
    /// Validates the request and builds the domain show with fresh ids.
    ///
    /// Not a `TryFrom`: validation needs "now", which `TryFrom` cannot
    /// receive. Title and city are checked by the domain's `publish`.
    ///
    /// # Errors
    /// [`InvalidShow`] if a rule is broken.
    pub fn into_show(self, now: DateTime<Utc>) -> Result<Show, InvalidShow> {
        if self.sessions.is_empty() {
            return Err(InvalidShow::NoSessions);
        }
        let sessions = self
            .sessions
            .into_iter()
            .enumerate()
            .map(|(index, session)| {
                if session.starts_at <= now {
                    Err(InvalidShow::PastSession {
                        index,
                        starts_at: session.starts_at,
                    })
                } else if session.capacity.total() == 0 {
                    Err(InvalidShow::EmptyCapacity { index })
                } else if session.price.cents() < 0 {
                    Err(InvalidShow::NegativePrice { index })
                } else {
                    Ok(Session {
                        id: SessionId::from(Uuid::new_v4()),
                        starts_at: session.starts_at,
                        price: session.price,
                        capacity: session.capacity,
                    })
                }
            })
            // Collecting into `Result<Vec<_>, _>` stops at the first error.
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Show {
            id: ShowId::from(Uuid::new_v4()),
            title: self.title,
            kind: self.kind,
            city: self.city,
            venue: self.venue,
            description: self.description,
            sessions,
        })
    }
}
