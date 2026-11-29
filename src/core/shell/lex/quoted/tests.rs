use super::*;

/// What the escape at the start of `text`, past its backslash, adds to a
/// word, and how many characters it takes.
fn escaped(text: &str) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let mut word = String::new();
    let taken = escape(&chars, &mut word);
    (word, taken)
}

fn one(text: &str) -> String {
    let (word, taken) = escaped(text);
    assert_eq!(taken, 1, "{text}");
    word
}

#[test]
fn a_letter_escape_is_its_control_character() {
    let letters = [
        ("n", "\n"),
        ("t", "\t"),
        ("r", "\r"),
        ("a", "\u{7}"),
        ("b", "\u{8}"),
        ("e", "\u{1b}"),
        ("E", "\u{1b}"),
        ("f", "\u{c}"),
        ("v", "\u{b}"),
    ];
    for (letter, control) in letters {
        assert_eq!(one(&format!("{letter}rest")), control, "{letter}");
    }
    for quoted in ["\\", "'", "\"", "?"] {
        assert_eq!(one(quoted), quoted);
    }
    assert_eq!(one("q"), "\\q");
    assert_eq!(escaped(""), (String::new(), 0));
}

#[test]
fn a_hexadecimal_escape_takes_as_many_digits_as_it_may() {
    assert_eq!(escaped("x41"), ("A".to_string(), 3));
    assert_eq!(escaped("x414"), ("A".to_string(), 3));
    assert_eq!(escaped("x4g"), ("\u{4}".to_string(), 2));
    assert_eq!(escaped("xg"), ("\\x".to_string(), 1));
    assert_eq!(escaped("u00e9ab"), ("é".to_string(), 5));
    assert_eq!(escaped("u"), ("\\u".to_string(), 1));
    assert_eq!(escaped("U0001F600a"), ("😀".to_string(), 9));
    // A code that is no character adds nothing.
    assert_eq!(escaped("uD800"), (String::new(), 5));
}

#[test]
fn an_octal_escape_takes_up_to_three_digits() {
    assert_eq!(escaped("1014"), ("A".to_string(), 3));
    assert_eq!(escaped("7"), ("\u{7}".to_string(), 1));
    assert_eq!(escaped("08"), ("\0".to_string(), 1));
}

#[test]
fn a_control_escape_is_the_low_bits_of_the_next_character() {
    assert_eq!(escaped("cA"), ("\u{1}".to_string(), 2));
    assert_eq!(escaped("c?x"), ("\u{1f}".to_string(), 2));
    assert_eq!(escaped("c"), ("\\c".to_string(), 1));
}

#[test]
fn the_script_is_named_by_zero_or_its_source_spelled_whole() {
    let origin = Origin {
        zero: Some("run.sh".to_string()),
        source: Some("lib.sh".to_string()),
        ..Origin::default()
    };
    let named = |text: &str, at: usize| {
        let chars: Vec<char> = text.chars().collect();
        script_name(&chars, at, &origin)
    };
    assert_eq!(named("ab $0 c", 3), Some(("run.sh", 4)));
    assert_eq!(named("ab $01", 3), Some(("run.sh", 4)));
    assert_eq!(named("${0}", 0), Some(("run.sh", 3)));
    assert_eq!(named("x $BASH_SOURCE/a", 2), Some(("lib.sh", 13)));
    assert_eq!(named("${BASH_SOURCE[0]}", 0), Some(("lib.sh", 16)));
    assert_eq!(named("$BASH_SOURCE_DIR", 0), None);
    assert_eq!(named("$BASH_SOURCES", 0), None);
    assert_eq!(named("$HOME", 0), None);
    assert_eq!(named("ab $0", 2), None);
    assert_eq!(script_name(&['$', '0'], 0, &Origin::default()), None);
}
