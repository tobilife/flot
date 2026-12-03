//! Kani proof: for every text of up to a few bytes, a multi-byte
//! character among them, and every place in a few lines and columns, the
//! code a place spans is read without a panic, and is no longer than the
//! text.

use super::span;

#[kani::proof]
#[kani::unwind(5)]
fn a_span_read_is_part_of_the_text() {
    let bytes: [u8; 3] = kani::any();
    let length: usize = kani::any_where(|length| *length <= 3);
    for byte in &bytes[..length] {
        // `é` is 0xC3 0xA9.
        kani::assume([b'a', b'\n', 0xC3, 0xA9].contains(byte));
    }
    let Ok(text) = std::str::from_utf8(&bytes[..length]) else {
        return;
    };
    let mut at = || kani::any_where(|n: &u32| *n <= 2);
    let (start, end) = ((at(), at()), (at(), at()));
    if let Some(code) = span(text, start, end) {
        assert!(code.len() <= text.len());
    }
}
