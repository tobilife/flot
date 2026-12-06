//! Where a body is, which mutants are built together, and the text and
//! regions of a file built with them.

use super::*;

/// A mutant of `file` as cargo-mutants lists it: in the function at
/// `function`, putting `replacement` at `place`.
fn mutant(
    file: &str,
    function: Option<Place>,
    place: Place,
    replacement: Option<&str>,
) -> CargoMutant {
    let span = |((a, b), (c, d)): Place| serde_json::json!({"start": {"line": a, "column": b}, "end": {"line": c, "column": d}});
    serde_json::from_value(serde_json::json!({
        "name": format!("{file}:{}:{}: m", place.0 .0, place.0 .1),
        "file": file,
        "span": span(place),
        "function": function.map(|f| serde_json::json!({"span": span(f)})),
        "replacement": replacement,
    }))
    .unwrap()
}

#[test]
fn a_body_is_the_block_the_last_brace_closes_past_comments_strings_and_characters() {
    fn body(text: &str) -> Option<&str> {
        lex::body(text).map(|(open, close)| &text[open..=close])
    }
    let item = "/// { a doc\nfn f<'a>(x: &'a str) -> [u8; 2] where u8: Copy {\n    let _ = '{'; let _ = '\\''; // }\n    /* } /* } */ { */\n    let _ = \"}\\\"\"; let _ = r#\"}\"#; let _ = br\"}\"; let r#type = 1;\n    { [0, 1] }\n}";
    let found = body(item).unwrap();
    assert!(found.starts_with("{\n    let _ = '{';"), "{found}");
    assert!(found.ends_with("{ [0, 1] }\n}"), "{found}");
    assert_eq!(body("fn f() { }"), Some("{ }"));
    assert_eq!(body("fn f() { 1 / 2 }"), Some("{ 1 / 2 }"));
    // A lifetime is not a character; an escaped one is.
    assert_eq!(body("fn f<'a>() { '}' }"), Some("{ '}' }"));
    assert_eq!(
        body("fn f() { 'a: loop { break 'a} }"),
        Some("{ 'a: loop { break 'a} }")
    );
    assert_eq!(body(r"fn f() { '\\' '}' }"), Some(r"{ '\\' '}' }"));
    // A raw string ends at its quote and hashes, not at a quote.
    assert_eq!(body(r##"fn f() { r#"a"}"# }"##), Some(r##"{ r#"a"}"# }"##));
    assert_eq!(
        body(r###"fn f() { r##"a"#}"## }"###),
        Some(r###"{ r##"a"#}"## }"###)
    );
    assert_eq!(
        body(r###"fn f() { r#"#}"# }"###),
        Some(r###"{ r#"#}"# }"###)
    );
    // A string ends at its own quote.
    assert_eq!(body(r#"fn f() { "a}" }"#), Some(r#"{ "a}" }"#));
    // A word that ends in `r` is not a raw string's prefix, as in a macro's
    // input in the 2018 edition.
    assert_eq!(
        body(r#"fn f() { m!(ar"\"}") }"#),
        Some(r#"{ m!(ar"\"}") }"#)
    );
    assert_eq!(body("fn f();"), None);
    assert_eq!(body("fn f() } {}"), None);
    assert_eq!(body("fn f() { \"}"), None);
    assert_eq!(body("fn f() {} }"), None);
}

#[test]
fn tokens_are_what_the_text_is_past_comments_and_spaces_each_bracket_paired() {
    use lex::Kind::*;
    let text = "a1 ; /* b /* c */ */ (\"d\" 'e' '\\'' r#\"f\"#)// g\n{x}";
    let tokens: Vec<(lex::Kind, &str, Option<usize>)> = lex::tokens(text)
        .unwrap()
        .into_iter()
        .map(|t| (t.kind, &text[t.start..t.end], t.within))
        .collect();
    assert_eq!(
        tokens,
        [
            (Word, "a1", None),
            (Punct(';'), ";", None),
            (Open('(', 7), "(", None),
            (Literal, "\"d\"", Some(2)),
            (Literal, "'e'", Some(2)),
            (Literal, "'\\''", Some(2)),
            (Literal, "r#\"f\"#", Some(2)),
            (Close, ")", Some(2)),
            (Open('{', 10), "{", None),
            (Word, "x", Some(8)),
            (Close, "}", Some(8)),
        ]
    );
    assert_eq!(lex::tokens("/* a /* b */"), None);
}

#[test]
fn the_mutants_of_a_function_are_built_together_and_those_of_nested_ones_are_not() {
    let f = ((1, 1), (3, 2));
    let g = ((5, 1), (9, 2));
    let inner = ((6, 5), (8, 6));
    let mutants = [
        mutant("a.rs", Some(g), ((7, 9), (7, 10)), Some("-")),
        mutant("a.rs", Some(f), ((2, 5), (2, 6)), Some("1")),
        mutant("a.rs", None, ((4, 1), (4, 2)), Some("x")),
        mutant("a.rs", Some(f), ((2, 5), (2, 10)), None),
        mutant("b.rs", Some(f), ((2, 7), (2, 8)), Some("<")),
        mutant("a.rs", Some(inner), ((7, 9), (7, 10)), Some("+")),
        mutant("a.rs", Some(f), ((2, 7), (2, 8)), Some("0")),
    ];
    let (files, left) = plan(&mutants);
    assert_eq!(left, [0, 2, 3, 5]);
    let arm = |mutant, place, replacement: &str| Arm {
        mutant,
        place,
        replacement: replacement.into(),
    };
    assert_eq!(
        files["a.rs"],
        [Function {
            id: 1,
            place: f,
            arms: vec![arm(2, ((2, 5), (2, 6)), "1"), arm(7, ((2, 7), (2, 8)), "0")],
        }]
    );
    assert_eq!(files["b.rs"][0].id, 2);
    assert_eq!(files.len(), 2);

    // One function ending where the next starts is in neither.
    let (h, k) = (((1, 1), (1, 9)), ((1, 9), (1, 17)));
    let touching = [
        mutant("c.rs", Some(h), ((1, 7), (1, 8)), Some("1")),
        mutant("c.rs", Some(k), ((1, 15), (1, 16)), Some("2")),
    ];
    let (files, left) = plan(&touching);
    assert_eq!((files["c.rs"].len(), left), (2, vec![]));
}

const TEXT: &str = "use x;\n\n/// Adds.\nfn add(a: u32) -> u32 {\n    a + 1\n}\n\nfn other() {}\n";

#[test]
fn a_function_becomes_a_match_on_the_mutant_chosen_with_its_body_for_any_other() {
    let function = Function {
        id: 4,
        place: ((3, 1), (6, 2)),
        arms: vec![
            Arm {
                mutant: 9,
                place: ((5, 7), (5, 8)),
                replacement: "-".into(),
            },
            Arm {
                mutant: 10,
                place: ((5, 5), (5, 10)),
                replacement: "0".into(),
            },
            Arm {
                mutant: 11,
                place: ((8, 1), (8, 3)),
                replacement: "0".into(),
            },
            // On the brace that opens the body, outside it.
            Arm {
                mutant: 12,
                place: ((4, 23), (4, 24)),
                replacement: "0".into(),
            },
        ],
    };
    let rewritten = rewrite(TEXT, &[function], "<choose>").unwrap();
    let expected = "use x;\n\n/// Adds.\nfn add(a: u32) -> u32 { match __flot_schemata(4) {\n9 => {\n    a - 1\n}\n10 => {\n    0\n}\n_ => {\n    a + 1\n}\n} }\n\nfn other() {}\n";
    assert_eq!(&rewritten.text[..expected.len()], expected);
    assert_eq!(&rewritten.text[expected.len()..], "<choose>");
    assert_eq!(rewritten.unplaced, [11, 12]);
    let regions: Vec<Region> = (1..=16).map(|line| rewritten.region(line)).collect();
    use Region::{Arm as A, File as N, Function as F};
    assert_eq!(
        regions,
        [
            N,
            N,
            F(4),
            F(4),
            A(9),
            A(9),
            A(9),
            A(10),
            A(10),
            A(10),
            F(4),
            F(4),
            F(4),
            F(4),
            N,
            N
        ]
    );
}

#[test]
fn a_function_not_where_it_says_or_without_a_body_is_not_rewritten() {
    let at = |place: Place| Function {
        id: 1,
        place,
        arms: Vec::new(),
    };
    assert_eq!(rewrite(TEXT, &[at(((3, 1), (6, 9)))], "<choose>"), None);
    assert_eq!(rewrite(TEXT, &[at(((30, 1), (31, 1)))], "<choose>"), None);
    assert_eq!(rewrite(TEXT, &[at(((1, 1), (1, 7)))], "<choose>"), None);
    assert_eq!(
        rewrite(
            TEXT,
            &[at(((8, 1), (8, 14))), at(((3, 1), (6, 2)))],
            "<choose>"
        ),
        None
    );
    let both = rewrite(
        TEXT,
        &[at(((3, 1), (6, 2))), at(((8, 1), (8, 14)))],
        "<choose>",
    )
    .unwrap();
    assert!(both
        .text
        .contains("fn other() { match __flot_schemata(1) {\n_ => {}\n} }\n"));
    assert_eq!(offset("ab\ncd", (2, 3)), Some(5));
    assert_eq!(offset("ab\ncd", (1, 4)), None);
    assert_eq!(offset("ab\ncd", (1, 0)), None);
    // Line 0 is no line: it overflowed, a panic in a debug build.
    assert_eq!(offset("ab\ncd", (0, 1)), None);
}

#[test]
fn only_a_default_of_a_type_with_none_is_unbuildable_alone_too() {
    let arm = |replacement: &str| Arm {
        mutant: 1,
        place: ((1, 1), (1, 2)),
        replacement: replacement.into(),
    };
    let none = "the trait bound `Receipt: Default` is not satisfied";
    let default = arm("Ok(Default::default())");
    assert!(unbuildable(&default, Some("E0277"), none));
    // Another refusal may be the schemata's own.
    assert!(!unbuildable(&default, Some("E0308"), "mismatched types"));
    assert!(!unbuildable(&default, None, none));
    let bound = "the trait bound `Receipt: Clone` is not satisfied";
    assert!(!unbuildable(&default, Some("E0277"), bound));
    // Of another mutant, the type need not be the one it returns.
    assert!(!unbuildable(&arm("vec![]"), Some("E0277"), none));
}
