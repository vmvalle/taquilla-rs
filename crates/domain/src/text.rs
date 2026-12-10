//! Small text helpers used to compare the `String` / `&str` pair.

/// Normalizes a promotional or booking code typed by a user: trims the
/// surrounding whitespace and uppercases it.
///
/// It receives `&str` (a borrowed view), because it only needs to read, and
/// returns `String` (an owned buffer), because the result is new text that
/// must outlive the input.
///
/// ```
/// use taquilla_domain::text::normalize_code;
/// assert_eq!(normalize_code("  jazz-2026 \n"), "JAZZ-2026");
/// ```
#[must_use]
pub fn normalize_code(input: &str) -> String {
    // `trim` returns a sub-slice of `input`: no allocation. `to_uppercase`
    // allocates exactly once, for the result.
    input.trim().to_uppercase()
}

/// Returns the first word of `text`, or the whole text if it has no spaces.
///
/// The result points *into* `text`; nothing is copied. Why does it not need
/// a lifetime annotation? There is exactly one reference among the inputs,
/// so the *lifetime elision* rules assume the output borrows from it: the
/// full signature is `fn first_word<'a>(text: &'a str) -> &'a str`.
///
/// ```
/// use taquilla_domain::text::first_word;
/// assert_eq!(first_word("Concierto de jazz"), "Concierto");
/// assert_eq!(first_word("Cine"), "Cine");
/// ```
#[must_use]
pub fn first_word(text: &str) -> &str {
    let text = text.trim_start();
    // Byte search is fine: ' ' is ASCII, so the index is a char boundary.
    match text.find(' ') {
        Some(end) => &text[..end],
        None => text,
    }
}

/// Lowercases a search criterion, or `None` if it is blank.
///
/// `pub(crate)`: the catalog uses it, but it is not part of the public API,
/// so it can change without breaking anyone outside this crate.
pub(crate) fn search_key(criterion: &str) -> Option<String> {
    let criterion = criterion.trim();
    (!criterion.is_empty()).then(|| criterion.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_spaces_and_case() {
        assert_eq!(normalize_code("\tabc-1 "), "ABC-1");
        assert_eq!(normalize_code(""), "");
    }

    #[test]
    fn normalizes_non_ascii_letters() {
        assert_eq!(normalize_code("niño"), "NIÑO");
    }

    #[test]
    fn first_word_borrows_from_the_input() {
        let owned = String::from("  Gran Teatro");
        let word = first_word(&owned);
        assert_eq!(word, "Gran");
        // Same memory: the slice starts inside `owned`'s buffer.
        let offset = word.as_ptr() as usize - owned.as_ptr() as usize;
        assert_eq!(offset, 2);
    }

    #[test]
    fn first_word_of_empty_text_is_empty() {
        assert_eq!(first_word(""), "");
        assert_eq!(first_word("   "), "");
    }

    #[test]
    fn search_keys_ignore_case_and_blanks() {
        assert_eq!(search_key("  CLÁSICO "), Some("clásico".to_owned()));
        assert_eq!(search_key("   "), None);
    }
}
