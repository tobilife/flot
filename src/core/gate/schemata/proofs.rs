//! What finding a body and a place in a text never do, and where what they
//! find is. Kani proves the place for every text of up to three bytes; the
//! body, which CBMC cannot hold in 8 GiB even for three, is property
//! tested.

/// A body found is the braces the text ends with and the one that opens
/// them, the end its last byte.
#[cfg(test)]
fn holds_for_body(text: &str) {
    if let Some((open, close)) = super::lex::body(text) {
        assert_eq!(close, text.len() - 1);
        assert!(open < close);
        assert_eq!(text.as_bytes()[open], b'{');
        assert_eq!(text.as_bytes()[close], b'}');
    }
}

#[cfg(test)]
proptest::proptest! {
    #[test]
    fn a_body_found_opens_and_closes_with_braces(text in r#"[{}"'\\/*\nr#a]{0,12}"#) {
        holds_for_body(&text);
    }
}

/// Kani's harness: its name holds `tests::`, as the mutants the gate and
/// the self-check make leave out, since a build without Kani has none of it.
#[cfg(kani)]
mod kani_tests {
    /// A place found is a character boundary of the text, on the line asked.
    #[kani::proof]
    #[kani::unwind(5)]
    fn a_place_found_is_a_boundary_on_its_line() {
        let bytes: [u8; 3] = kani::any();
        let length: usize = kani::any_where(|length| *length <= 3);
        for byte in &bytes[..length] {
            // `é` is 0xC3 0xA9.
            kani::assume([b'a', b'\n', 0xC3, 0xA9].contains(byte));
        }
        let Ok(text) = std::str::from_utf8(&bytes[..length]) else {
            return;
        };
        let line: u32 = kani::any_where(|line| *line <= 3);
        let column: u32 = kani::any_where(|column| *column <= 4);
        if let Some(at) = super::super::offset(text, (line, column)) {
            assert!(text.is_char_boundary(at));
            let newlines = text.as_bytes()[..at]
                .iter()
                .filter(|&&b| b == b'\n')
                .count();
            assert_eq!(newlines + 1, line as usize);
        }
    }
}
