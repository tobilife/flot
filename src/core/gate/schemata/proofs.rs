//! Kani proofs: for every text up to a few characters of those that steer
//! the readers, finding a body and a place never panics, and what they
//! find is where they say.

use super::{lex, offset};

/// The characters a reader acts on, and one it does not.
const STEERING: [char; 10] = ['{', '}', '"', '\'', '\\', '/', '*', '\n', 'r', 'a'];

/// Any text of up to `N` of [`STEERING`].
fn text<const N: usize>() -> String {
    let length: usize = kani::any_where(|length| *length <= N);
    (0..length)
        .map(|_| STEERING[kani::any_where(|at: &usize| *at < STEERING.len())])
        .collect()
}

/// A body found is the braces the text ends with and the one that opens
/// them, the end its last byte.
#[kani::proof]
#[kani::unwind(8)]
fn a_body_found_opens_and_closes_with_braces() {
    let text = text::<6>();
    if let Some((open, close)) = lex::body(&text) {
        assert_eq!(close, text.len() - 1);
        assert!(open < close);
        assert_eq!(text.as_bytes()[open], b'{');
        assert_eq!(text.as_bytes()[close], b'}');
    }
}

/// A place found is a character boundary of the text, on the line asked.
#[kani::proof]
#[kani::unwind(8)]
fn a_place_found_is_a_boundary_on_its_line() {
    let text = text::<5>();
    let line: u32 = kani::any_where(|line| *line <= 4);
    let column: u32 = kani::any_where(|column| *column <= 7);
    if let Some(at) = offset(&text, (line, column)) {
        assert!(at <= text.len());
        assert!(text.is_char_boundary(at));
        assert_eq!(text[..at].matches('\n').count() + 1, line as usize);
    }
}
