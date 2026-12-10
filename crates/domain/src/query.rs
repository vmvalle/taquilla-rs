//! Search queries typed by a person: `jazz city:Madrid kind:concert`.
//!
//! The parser does not copy the input. Every piece of a [`Query`] is a
//! `&str` that points into the original text, and the lifetime `'a` makes
//! the compiler check that the query never outlives that text.

use std::borrow::Cow;

use thiserror::Error;

use crate::catalog::Filter;
use crate::show::{ShowKind, UnknownKind};

/// A parsed search query. It borrows from the text it was parsed from.
///
/// ```
/// use taquilla_domain::query::Query;
///
/// let query = Query::parse("noche city:Madrid jazz");
/// assert_eq!(query.words, ["noche", "jazz"]);
/// assert_eq!(query.city, Some("Madrid"));
/// assert_eq!(query.text(), "noche jazz");
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query<'a> {
    /// Free words, in order: matched against the title.
    pub words: Vec<&'a str>,
    /// Value of the last `city:` filter.
    pub city: Option<&'a str>,
    /// Value of the last `kind:` filter, not validated yet.
    pub kind: Option<&'a str>,
}

impl<'a> Query<'a> {
    /// Splits `input` on whitespace. `city:x` and `kind:x` are filters (the
    /// last one wins); anything else, including unknown `key:value` pairs
    /// and keys with an empty value, is a word.
    ///
    /// The signature, written in full, is
    /// `fn parse<'a>(input: &'a str) -> Query<'a>`: the result lives at most
    /// as long as `input`. *Lifetime elision* lets us leave it out because
    /// there is a single input reference.
    #[must_use]
    pub fn parse(input: &'a str) -> Self {
        let mut query = Self::default();
        for token in input.split_whitespace() {
            match token.split_once(':') {
                Some(("city", value)) if !value.is_empty() => query.city = Some(value),
                Some(("kind", value)) if !value.is_empty() => query.kind = Some(value),
                _ => query.words.push(token),
            }
        }
        query
    }

    /// The free words joined by spaces.
    ///
    /// [`Cow`] (*clone on write*) avoids allocating when it is not needed:
    /// with zero or one word the result borrows from the input
    /// (`Cow::Borrowed`); only with several words does it build a new
    /// `String` (`Cow::Owned`).
    #[must_use]
    pub fn text(&self) -> Cow<'a, str> {
        match self.words.as_slice() {
            [] => Cow::Borrowed(""),
            [word] => Cow::Borrowed(word),
            words => Cow::Owned(words.join(" ")),
        }
    }
}

/// Why a query cannot become a [`Filter`].
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum QueryError {
    /// `kind:` names a kind that does not exist.
    #[error(transparent)]
    UnknownKind(#[from] UnknownKind),
}

/// A query becomes a filter that owns its data, so the filter can outlive
/// the text. `TryFrom` and not `From`, because the kind may be invalid: an
/// unknown kind must not silently turn into "any kind".
impl TryFrom<Query<'_>> for Filter {
    type Error = QueryError;

    fn try_from(query: Query<'_>) -> Result<Self, Self::Error> {
        let text = query.text();
        Ok(Self {
            kind: query.kind.map(str::parse::<ShowKind>).transpose()?,
            city: query.city.map(str::to_owned),
            text: (!text.is_empty()).then(|| text.into_owned()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input() {
        assert_eq!(Query::parse(""), Query::default());
        assert_eq!(Query::parse("   \t\n"), Query::default());
    }

    #[test]
    fn only_words() {
        let query = Query::parse("  noche  de jazz ");
        assert_eq!(query.words, ["noche", "de", "jazz"]);
        assert_eq!((query.city, query.kind), (None, None));
    }

    #[test]
    fn last_filter_wins() {
        let query = Query::parse("city:Madrid kind:cinema city:Sevilla");
        assert_eq!(query.city, Some("Sevilla"));
        assert_eq!(query.kind, Some("cinema"));
        assert_eq!(query.words, [] as [&str; 0]);
    }

    #[test]
    fn unknown_keys_and_empty_values_are_words() {
        let query = Query::parse("venue:Palau city: 10:30");
        assert_eq!(query.words, ["venue:Palau", "city:", "10:30"]);
        assert_eq!(query.city, None);
    }

    #[test]
    fn pieces_point_into_the_input() {
        let input = String::from("jazz city:Madrid");
        let query = Query::parse(&input);
        let city = query.city.unwrap();
        // Same bytes in memory: nothing was copied.
        assert!(input.as_bytes().as_ptr_range().contains(&city.as_ptr()));
    }

    #[test]
    fn text_borrows_unless_it_has_to_join() {
        assert!(matches!(Query::parse("jazz").text(), Cow::Borrowed("jazz")));
        assert!(matches!(Query::parse("").text(), Cow::Borrowed("")));
        let joined = Query::parse("noche de jazz").text();
        assert!(matches!(joined, Cow::Owned(ref s) if s == "noche de jazz"));
    }

    #[test]
    fn query_into_filter() {
        let filter = Filter::try_from(Query::parse("Noche city:madrid kind:Concert")).unwrap();
        assert_eq!(
            filter,
            Filter {
                kind: Some(ShowKind::Concert),
                city: Some("madrid".to_owned()),
                text: Some("Noche".to_owned()),
            }
        );
        assert_eq!(Filter::try_from(Query::parse("")), Ok(Filter::default()));
    }

    #[test]
    fn unknown_kind_is_an_error() {
        assert_eq!(
            Filter::try_from(Query::parse("kind:opera")),
            Err(QueryError::UnknownKind(UnknownKind("opera".to_owned())))
        );
    }

    #[test]
    fn the_filter_outlives_the_text() {
        let filter = {
            let typed = String::from("city:Sevilla");
            Filter::try_from(Query::parse(&typed)).unwrap()
        }; // `typed` is freed here; the filter owns copies of what it needs
        assert_eq!(filter.city.as_deref(), Some("Sevilla"));
    }
}
