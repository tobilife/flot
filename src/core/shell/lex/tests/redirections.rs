use super::*;

use Token::{Break, Input, ReadFrom, WriteTo};

#[test]
fn a_number_or_a_braced_name_before_a_redirection_names_its_stream() {
    assert_eq!(lexed("echo 2>err"), [word("echo"), WriteTo, word("err")]);
    assert_eq!(lexed("exec {fd}>log"), [word("exec"), WriteTo, word("log")]);
    assert_eq!(
        lexed("echo x2>err"),
        [word("echo"), word("x2"), WriteTo, word("err")]
    );
    assert_eq!(
        lexed("exec {1x}>log"),
        [word("exec"), word("{1x}"), WriteTo, word("log")]
    );
    assert_eq!(
        lexed("echo \"2\">err"),
        [word("echo"), word("2"), WriteTo, word("err")]
    );
    assert_eq!(
        lexed("echo $(n)>err"),
        [
            word("echo"),
            nested("n"),
            printing("", &[(0, "n")]),
            WriteTo,
            word("err")
        ]
    );
    assert_eq!(lexed("cat 0<in"), [word("cat"), ReadFrom, word("in")]);
}

#[test]
fn a_redirection_to_a_stream_writes_no_file() {
    for line in ["a >&2", "a >& 2", "a >&-", "a >&  12"] {
        assert_eq!(lexed(line), [word("a")], "{line}");
    }
    assert_eq!(lexed("a >&2;b"), [word("a"), Break, word("b")]);
    assert_eq!(lexed("a >&file"), [word("a"), WriteTo, word("file")]);
    assert_eq!(lexed("a >&2x"), [word("a"), WriteTo, word("2x")]);
    assert_eq!(lexed("a >&"), [word("a"), WriteTo]);
    assert_eq!(lexed("a >&;b"), [word("a"), WriteTo, Break, word("b")]);
    assert_eq!(lexed("a >>f"), [word("a"), WriteTo, word("f")]);
    assert_eq!(lexed("a >|f"), [word("a"), WriteTo, word("f")]);
    assert_eq!(lexed("a >>&2"), [word("a")]);
}

#[test]
fn a_here_document_is_its_command_input_up_to_its_delimiter() {
    assert_eq!(
        lexed("cat <<END >out\nhi $(id)\nEND\nls"),
        [
            word("cat"),
            Input("hi $(id)".to_string()),
            WriteTo,
            word("out"),
            Break,
            nested("id"),
            word("ls")
        ]
    );
    assert_eq!(
        lexed("cat <<-  END\n\thi\n\tEND\n"),
        [word("cat"), Input("hi".to_string()), Break]
    );
    assert_eq!(
        lexed("cat <<END\n\tEND\nEND"),
        [word("cat"), Input("\tEND".to_string()), Break]
    );
    assert_eq!(
        lexed("cat <<END\nno end"),
        [word("cat"), Input("no end".to_string()), Break]
    );
    assert_eq!(lexed("cat <<END"), [word("cat")]);
}

#[test]
fn a_quoted_delimiter_keeps_the_body_literal() {
    for line in [
        "cat <<'END'\n$(id)\nEND\n",
        "cat <<\"END\"\n$(id)\nEND\n",
        "cat <<E\"N\"D\n$(id)\nEND\n",
        "cat <<\\END\n$(id)\nEND\n",
        "cat <<E\\ND\n$(id)\nEND\n",
    ] {
        assert_eq!(
            lexed(line),
            [word("cat"), Input("$(id)".to_string()), Break],
            "{line:?}"
        );
    }
    assert_eq!(lexed("cat <<'END"), [word("cat")]);
    assert_eq!(lexed("cat <<\\"), [word("cat")]);
}
