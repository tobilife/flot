use super::*;

#[test]
fn double_quotes_hold_a_word_to_their_end_or_the_line_end() {
    assert_eq!(lexed("echo \"a b\"c"), [word("echo"), word("a bc")]);
    assert_eq!(lexed("echo \"abc"), [word("echo"), word("abc")]);
    assert_eq!(lexed("echo \"\""), [word("echo"), word("")]);
}

#[test]
fn the_script_is_put_in_where_double_quotes_expand_it() {
    let origin = Origin {
        zero: Some("run.sh".to_string()),
        ..Origin::default()
    };
    assert_eq!(
        tokens("echo \"a$0b\" '$0'", &origin),
        [word("echo"), word("arun.shb"), word("$0")]
    );
}

#[test]
fn arithmetic_in_double_quotes_is_text() {
    assert_eq!(
        lexed("echo \"$((1+2))x\""),
        [word("echo"), word("$((1+2))x")]
    );
    assert_eq!(
        lexed("echo \"$(($(id)))\""),
        [word("echo"), nested("id"), word("$(($(id)))")]
    );
}

#[test]
fn an_expansion_in_double_quotes_is_whole_past_the_quotes_in_it() {
    assert_eq!(
        lexed("echo \"ab${a:-\"b c\"}\" d"),
        [word("echo"), word("ab${a:-\"b c\"}"), word("d")]
    );
    assert_eq!(
        lexed("echo \"$x $(id)}\""),
        [word("echo"), nested("id"), printing("$x }", &[(3, "id")])]
    );
    assert_eq!(
        lexed("echo \"${a:-$(id)}\""),
        [word("echo"), nested("id"), word("${a:-$(id)}")]
    );
    assert_eq!(lexed("echo \"${a\""), [word("echo"), word("${a")]);
}
