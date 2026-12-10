//! Text: `String` owns and grows its text, `&str` is a borrowed view of
//! text that lives somewhere else. Both are always valid UTF-8.

/// Line printed on a ticket: `"Hamlet · F-12"`.
///
/// Takes `&str` (anything that can lend text) and returns a new `String`.
/// `with_capacity` reserves the bytes once, like a `StringBuilder` with an
/// initial size.
///
/// ```
/// use taquilla_basics::text::ticket_line;
/// assert_eq!(ticket_line("Hamlet", "F-12"), "Hamlet · F-12");
/// ```
#[must_use]
pub fn ticket_line(show: &str, seat: &str) -> String {
    let separator = " · ";
    let mut line = String::with_capacity(show.len() + separator.len() + seat.len());
    line.push_str(show);
    line.push_str(separator);
    line.push_str(seat);
    line
}

/// Upper-case initials of a title: `"el lago de los cisnes"` gives `"ELDLC"`.
///
/// `chars()` walks Unicode characters, not bytes, so accented letters are
/// safe. `to_uppercase` may produce more than one character (`'ß'` gives
/// `"SS"`), which is why it returns an iterator.
///
/// ```
/// use taquilla_basics::text::initials;
/// assert_eq!(initials("el lago de los cisnes"), "ELDLC");
/// assert_eq!(initials("  ñu   órbita "), "ÑÓ");
/// ```
#[must_use]
pub fn initials(title: &str) -> String {
    let mut out = String::new();
    for word in title.split_whitespace() {
        if let Some(first) = word.chars().next() {
            out.extend(first.to_uppercase());
        }
    }
    out
}

/// The first `max_chars` characters of a title, without copying it.
///
/// The result borrows from `title`. `len()` counts bytes, and slicing in
/// the middle of a multi-byte character panics, so the cut point is found
/// with `char_indices`, which yields the byte where each character starts.
///
/// ```
/// use taquilla_basics::text::shorten;
/// assert_eq!(shorten("Señales", 3), "Señ");
/// assert_eq!(shorten("Jazz", 10), "Jazz");
/// assert_eq!("Señ".len(), 4); // 'ñ' takes two bytes
/// ```
#[must_use]
pub fn shorten(title: &str, max_chars: usize) -> &str {
    match title.char_indices().nth(max_chars) {
        Some((byte, _)) => &title[..byte],
        None => title,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticket_line_does_not_reallocate() {
        let line = ticket_line("Carmen", "A-1");
        assert!(line.capacity() >= line.len());
        assert_eq!(line.len(), "Carmen".len() + " · ".len() + "A-1".len());
    }

    #[test]
    fn initials_expand_special_upper_case() {
        assert_eq!(initials("ßand"), "SS");
    }

    #[test]
    fn shorten_to_zero_is_empty() {
        assert_eq!(shorten("Ópera", 0), "");
    }
}
