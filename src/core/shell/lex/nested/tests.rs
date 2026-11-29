use super::*;

fn chars(text: &str) -> Vec<char> {
    text.chars().collect()
}

/// Where the parenthesis closes in `text`, one open before its start.
fn closes(text: &str) -> usize {
    closing(&chars(text), 0, 1, usize::MAX)
}

fn substituted_in(text: &str, level: usize) -> Vec<String> {
    substitutions(&chars(text), level)
}

#[test]
fn a_parenthesis_closes_where_none_is_left_open() {
    assert_eq!(closes("ls)"), 2);
    assert_eq!(closes("a (b) c) d"), 7);
    assert_eq!(closing(&chars("x a) b)"), 2, 2, usize::MAX), 6);
    assert_eq!(closes("never"), 5);
}

#[test]
fn an_escaped_or_quoted_parenthesis_closes_nothing() {
    assert_eq!(closes("\\)a)"), 3);
    assert_eq!(closes("ab\\)c)"), 5);
    assert_eq!(closes("')' x)"), 5);
    assert_eq!(closes("a \")\" b)"), 7);
    // In double quotes a backslash escapes the quote; in single quotes it
    // is a backslash.
    assert_eq!(closes("\"\\\")\" x)"), 7);
    assert_eq!(closes("'\\')"), 3);
}

#[test]
fn a_quote_left_open_runs_to_the_end() {
    assert_eq!(closes("\"ab)"), 4);
    assert_eq!(closes("'ab)"), 4);
    assert_eq!(closes("\"a\\"), 3);
}

#[test]
fn a_parenthesis_past_the_limit_is_not_looked_for() {
    assert_eq!(closing(&chars("abc)"), 0, 1, 4), 3);
    assert_eq!(closing(&chars("abc)"), 0, 1, 3), 4);
    assert_eq!(closing(&chars("\"abc\")"), 0, 1, 4), 6);
    assert_eq!(closing(&chars("x abc)"), 2, 1, 3), 6);
    assert_eq!(closing(&chars("x abc)"), 2, 1, 4), 5);
}

#[test]
fn a_backquote_closes_where_the_next_unescaped_one_is() {
    let text = chars("ab`c");
    assert_eq!(backquoted(&text, 0), 2);
    assert_eq!(backquoted(&chars("a\\`b`"), 0), 4);
    assert_eq!(backquoted(&chars("`x\\`y` z"), 1), 5);
    assert_eq!(backquoted(&chars("abc"), 0), 3);
    assert_eq!(backquoted(&chars("ab\\"), 0), 3);
}

#[test]
fn the_commands_substituted_in_text_are_found() {
    assert_eq!(substituted_in("ab $(ls -a) c", 0), ["ls -a"]);
    assert_eq!(substituted_in("ab `ls -a` c `pwd`", 0), ["ls -a", "pwd"]);
    assert_eq!(substituted_in("$(a)$(b)", 0), ["a", "b"]);
    assert!(substituted_in("echo $HOME ${x}", 0).is_empty());
    assert!(substituted_in("\\$(rm -rf x) \\`rm y\\`", 0).is_empty());
    assert!(substituted_in("a \\$(rm -rf x)", 0).is_empty());
}

#[test]
fn arithmetic_is_read_for_the_commands_in_it() {
    assert!(arithmetic(&chars("(1 + 2)")));
    assert!(!arithmetic(&chars("(1 + 2")));
    assert!(!arithmetic(&chars("1 + 2)")));
    assert_eq!(substituted_in("x $((1 + $(wc -l))) y", 0), ["wc -l"]);
    assert_eq!(substituted(&chars("ls"), 0), ["ls"]);
}

#[test]
fn arithmetic_nested_past_the_depth_is_taken_for_a_command() {
    // Nine levels of `$((..))` around `$(ls)`: the ninth is past it.
    let mut text = "$(ls)".to_string();
    for _ in 0..DEPTH + 1 {
        text = format!("$(({text}))");
    }
    let inner = chars(&text);
    // The ninth `$((..))` holds `($(ls))`, read no further.
    assert_eq!(substituted_in(&text, 0), ["($(ls))"]);
    // Read from one level down, the same text is past it one sooner.
    assert_eq!(substitutions(&inner, 1), ["($(($(ls))))"]);
    assert_eq!(substituted_in("`a` $(b)", DEPTH), ["a", "b"]);
    assert_eq!(substituted_in("`a` $(b)", DEPTH + 1), ["`a` $(b)"]);
}

#[test]
fn a_brace_closes_past_quotes_escapes_and_substitutions() {
    let braces = |text: &str| braced(&chars(text), 0);
    assert_eq!(braces("x}"), Some(1));
    assert_eq!(braces("a\\}b}"), Some(4));
    assert_eq!(braces("'}' \"}\" x}"), Some(9));
    assert_eq!(braces("'a}' x}"), Some(6));
    assert_eq!(braces("$a} }"), Some(2));
    assert_eq!(braces("\"\\\"}\" }"), Some(6));
    assert_eq!(braces("$(echo }) }"), Some(10));
    assert_eq!(braces("${a} }"), Some(5));
    assert_eq!(braces("`echo }` }"), Some(9));
    assert_eq!(braces("{ }"), Some(2));
    assert_eq!(braces("${a"), None);
    assert_eq!(braces("'}"), None);
    assert_eq!(braces("x"), None);
}
