//! Kani proofs: for every text of up to a few bytes of those that steer
//! the readers, finding a body and a place never panics, and what they
//! find is where they say.

use super::{lex, offset};

/// Any text of up to `N` bytes of `alphabet`, as far as it is UTF-8.
macro_rules! text {
    ($bytes:ident, $n:literal, $alphabet:expr) => {{
        let length: usize = kani::any_where(|length| *length <= $n);
        for byte in &$bytes[..length] {
            kani::assume($alphabet.contains(byte));
        }
        match std::str::from_utf8(&$bytes[..length]) {
            Ok(text) => text,
            Err(_) => return,
        }
    }};
}

/// A body found is the braces the text ends with and the one that opens
/// them, the end its last byte.
#[kani::proof]
#[kani::unwind(5)]
fn a_body_found_opens_and_closes_with_braces() {
    let bytes: [u8; 3] = kani::any();
    let text = text!(bytes, 3, b"{}\"'\\/*\nr#");
    if let Some((open, close)) = lex::body(text) {
        assert_eq!(close, text.len() - 1);
        assert!(open < close);
        assert_eq!(text.as_bytes()[open], b'{');
        assert_eq!(text.as_bytes()[close], b'}');
    }
}

/// A place found is a character boundary of the text, on the line asked.
#[kani::proof]
#[kani::unwind(6)]
fn a_place_found_is_a_boundary_on_its_line() {
    let bytes: [u8; 4] = kani::any();
    // `é` is 0xC3 0xA9.
    let text = text!(bytes, 4, [b'a', b'\n', 0xC3, 0xA9]);
    let line: u32 = kani::any_where(|line| *line <= 3);
    let column: u32 = kani::any_where(|column| *column <= 5);
    if let Some(at) = offset(text, (line, column)) {
        assert!(text.is_char_boundary(at));
        let newlines = text.as_bytes()[..at]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
        assert_eq!(newlines + 1, line as usize);
    }
}
