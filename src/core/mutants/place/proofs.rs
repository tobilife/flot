//! The code a place spans is read without a panic, and is no longer than
//! the text, for any text and place: property tested, as CBMC cannot hold
//! it in 8 GiB even for three bytes.

use proptest::prelude::*;

use super::span;

proptest! {
    #[test]
    fn a_span_read_is_part_of_the_text(
        text in "[a\né한]{0,8}",
        start in (0u32..5, 0u32..6),
        end in (0u32..5, 0u32..6),
    ) {
        if let Some(code) = span(&text, start, end) {
            prop_assert!(code.len() <= text.len());
            prop_assert!(text.contains(code.split('\n').next().unwrap()));
        }
    }
}
