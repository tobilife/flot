//! JSON whose strings may escape half of a UTF-16 surrogate pair alone.
//! JavaScript strings are UTF-16 and may hold one, as a test's message
//! does that prints a string a mutant broke (`'\udbae'`); `JSON.stringify`
//! writes it as an escape no UTF-8 string can hold, and a strict parser
//! refuses the whole report for it.

use std::borrow::Cow;

/// `json` with each escape of half a surrogate pair standing alone written
/// `\ufffd`, the replacement character, and all else as it was.
pub fn mended(json: &[u8]) -> Cow<'_, [u8]> {
    let mut out: Option<Vec<u8>> = None;
    let mut at = 0;
    while at < json.len() {
        if json[at] != b'\\' {
            if let Some(out) = &mut out {
                out.push(json[at]);
            }
            at += 1;
            continue;
        }
        let unit = unit(json, at);
        let taken = match unit {
            Some(high @ 0xD800..=0xDBFF) if unit_after(json, at).is_some_and(low) => {
                let _ = high;
                12
            }
            Some(0xD800..=0xDFFF) => {
                let out = out.get_or_insert_with(|| json[..at].to_vec());
                out.extend_from_slice(b"\\ufffd");
                at += 6;
                continue;
            }
            Some(_) => 6,
            // Any other escape is two bytes, the backslash and the one it
            // escapes, which may be a backslash itself.
            None => 2.min(json.len() - at),
        };
        if let Some(out) = &mut out {
            out.extend_from_slice(&json[at..at + taken]);
        }
        at += taken;
    }
    match out {
        Some(out) => Cow::Owned(out),
        None => Cow::Borrowed(json),
    }
}

/// The UTF-16 code unit a `\uXXXX` escape at `at` writes.
fn unit(json: &[u8], at: usize) -> Option<u16> {
    let escape = json.get(at..at + 6)?;
    if escape[1] != b'u' {
        return None;
    }
    u16::from_str_radix(std::str::from_utf8(&escape[2..]).ok()?, 16).ok()
}

/// The code unit of a `\uXXXX` escape right after the one at `at`.
fn unit_after(json: &[u8], at: usize) -> Option<u16> {
    (json.get(at + 6) == Some(&b'\\')).then(|| unit(json, at + 6))?
}

fn low(unit: u16) -> bool {
    (0xDC00..=0xDFFF).contains(&unit)
}

#[cfg(test)]
mod tests {
    use super::mended;

    fn mend(json: &str) -> String {
        String::from_utf8(mended(json.as_bytes()).into_owned()).unwrap()
    }

    #[test]
    fn half_a_surrogate_pair_alone_is_the_replacement_character() {
        // As StrykerJS wrote it, in a test's message on ufo `0181677`.
        let report = r#"{"statusReason":"expected 'http://xn--df-\udbae珤y.ws/123'"}"#;
        assert!(serde_json::from_str::<serde_json::Value>(report).is_err());
        let value: serde_json::Value = serde_json::from_str(&mend(report)).unwrap();
        assert_eq!(
            value["statusReason"],
            "expected 'http://xn--df-\u{fffd}珤y.ws/123'"
        );
        assert_eq!(mend(r#""\udc00a""#), r#""\ufffda""#);
        assert_eq!(mend(r#""\uD800\u0041""#), r#""\ufffd\u0041""#);
        assert_eq!(mend(r#""\uDBFF""#), r#""\ufffd""#);
    }

    #[test]
    fn whole_pairs_other_escapes_and_plain_text_are_left_as_they_are() {
        for json in [
            r#""\ud83d\ude00""#,
            r#""\u00e9\n\"\\""#,
            r#""\\udbae""#,
            r#""\\\\""#,
            r#"{"a":[1,2.5,null]}"#,
            r#""\u12""#,
            "\"ends in a backslash\\",
        ] {
            assert!(
                matches!(mended(json.as_bytes()), std::borrow::Cow::Borrowed(_)),
                "{json}"
            );
        }
        // An escaped backslash before `u` is no escape of a code unit.
        assert_eq!(mend(r#""\\\udbae""#), r#""\\\ufffd""#);
    }
}
