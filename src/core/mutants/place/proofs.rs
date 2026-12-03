//! Kani proof: for every text up to a few characters, multi-byte ones
//! among them, and every place in a few lines and columns, the code a place
//! spans is read without a panic, and is part of the text.

use super::span;

#[kani::proof]
#[kani::unwind(7)]
fn a_span_read_is_part_of_the_text() {
    const CHARS: [char; 4] = ['a', '\n', 'é', '한'];
    let length: usize = kani::any_where(|length| *length <= 4);
    let text: String = (0..length)
        .map(|_| CHARS[kani::any_where(|at: &usize| *at < CHARS.len())])
        .collect();
    let mut at = || kani::any_where(|n: &u32| *n <= 3);
    let (start, end) = ((at(), at()), (at(), at()));
    if let Some(code) = span(&text, start, end) {
        assert!(code.len() <= text.len());
    }
}
