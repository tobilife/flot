//! Which `cfg`s hold where, in the forms code carries them.

use super::cfgs;

/// The predicates that hold at each of `marks`, words found once each in
/// `text`.
fn held(text: &str, marks: &[&str]) -> Vec<Vec<String>> {
    let cfgs = cfgs(text).unwrap();
    marks
        .iter()
        .map(|mark| {
            assert_eq!(text.matches(mark).count(), 1, "{mark}");
            cfgs.at(text.find(mark).unwrap())
        })
        .collect()
}

fn one(predicates: &[&str]) -> Vec<String> {
    predicates.iter().map(|p| p.to_string()).collect()
}

#[test]
fn an_attribute_holds_over_the_statement_item_arm_or_field_it_is_on() {
    let text = "fn f(x: u32) -> u32 {\n    #[cfg(target_feature = \"avx2\")]\n    let y = a1 + 1;\n    b1\n}\n\
                #[cfg(unix)]\nmod m {\n    #[cfg(test)]\n    fn g() { c1 }\n    fn h() { d1 }\n}\n\
                fn k() {\n    match v {\n        #[cfg(x)]\n        S { a } => e1,\n        T => f1,\n        #[cfg(y)]\n        1 => { g1 }\n        -2 => h1,\n    }\n    S { #[cfg(z)] a: i1, b: j1 };\n}\n";
    assert_eq!(
        held(
            text,
            &["a1", "b1", "c1", "d1", "e1", "f1", "g1", "h1", "i1", "j1"]
        ),
        [
            one(&["target_feature = \"avx2\""]),
            one(&[]),
            one(&["unix", "test"]),
            one(&["unix"]),
            one(&["x"]),
            one(&[]),
            one(&["y"]),
            one(&[]),
            one(&["z"]),
            one(&[]),
        ]
    );
}

#[test]
fn an_item_or_let_is_not_ended_by_a_comma_and_a_block_ends_what_it_does_not_go_on_with() {
    let text = "#[cfg(x)]\n/// { a doc\n#[inline]\npub(crate) fn g<A, B>(a: A, b: B) -> [u8; 2] { a1 }\nfn n() { b1 }\n\
                fn k() {\n    #[cfg(y)]\n    let f = |a, b| c1;\n    d1;\n    #[cfg(z)]\n    { e1 }.f(m1)?.g(n1) as u8 + o1;\n    f1;\n    #[cfg(w)]\n    if a { g1 } else { h1 }\n    i1;\n    #[cfg(v)]\n    foo(j1, 2);\n    k1(3);\n}\n";
    assert_eq!(
        held(
            text,
            &["a1", "b1", "c1", "d1", "e1", "m1", "n1", "o1", "f1", "g1", "h1", "i1", "j1", "k1"]
        ),
        [
            one(&["x"]),
            one(&[]),
            one(&["y"]),
            one(&[]),
            one(&["z"]),
            one(&["z"]),
            one(&["z"]),
            one(&["z"]),
            one(&[]),
            one(&["w"]),
            one(&["w"]),
            one(&[]),
            one(&["v"]),
            one(&[]),
        ]
    );
    // What an attribute is on ends where its `;` does, and at the end of
    // what it is in.
    let text = "fn f() {\n    #[cfg(x)]\n    let a = 1;p1();\n    match v {\n        1 => 2,\n        #[cfg(q)]\n        _ => q1\n    }\n    r1();\n}\n";
    assert_eq!(
        held(text, &["p1", "q1", "r1"]),
        [one(&[]), one(&["q"]), one(&[])]
    );
    // A `,` ends what is no item, as a field of a struct.
    let text = "struct S {\n    #[cfg(x)]\n    a: Vec<u8>,\n    b: [u8; a1],\n}\n";
    assert_eq!(held(text, &["a1"]), [one(&[])]);
}

#[test]
fn an_inner_attribute_holds_over_what_it_is_in_and_at_the_top_over_the_file() {
    let text = "#![cfg(windows)]\n//! a doc\nfn a() { a1 }\n";
    assert!(cfgs(text).unwrap().whole);
    assert_eq!(held(text, &["a1"]), [one(&["windows"])]);
    let text = "fn f() {\n    {\n        #![cfg(x)]\n        b1\n    }\n    c1\n}\n";
    assert!(!cfgs(text).unwrap().whole);
    assert_eq!(held(text, &["b1", "c1"]), [one(&["x"]), one(&[])]);
    let text = "#[cfg(x)]\nmod a {\n    #![cfg(x)]\n    fn b() { d1 }\n}\n";
    assert!(!cfgs(text).unwrap().whole);
    assert_eq!(held(text, &["d1"]), [one(&["x"])]);
}

#[test]
fn the_block_of_if_cfg_holds_its_predicate_and_the_else_chain_its_negation() {
    let text = "fn f() {\n    if cfg!(feature = \"x\") { a1 } else if y { b1 } else { c1 }\n    d1;\n    if !cfg!(unix) { e1 } else { f1 }\n    let v = if cfg!(test) { g1 } else if cfg!(miri) { h1 } else { i1 };\n    if cfg!(a) && b { j1 }\n    if cfg!(c) { k1 }\n    l1;\n    if m!(n) { m1 }\n}\n";
    assert_eq!(
        held(
            text,
            &["a1", "b1", "c1", "d1", "e1", "f1", "g1", "h1", "i1", "j1", "k1", "l1", "m1"]
        ),
        [
            one(&["feature = \"x\""]),
            one(&["not(feature = \"x\")"]),
            one(&["not(feature = \"x\")"]),
            one(&[]),
            one(&["not(unix)"]),
            one(&["not(not(unix))"]),
            one(&["test"]),
            one(&["not(test)", "miri"]),
            one(&["not(test)", "not(miri)"]),
            one(&[]),
            one(&["c"]),
            one(&[]),
            one(&[]),
        ]
    );
    // The `else` itself is in its chain; an `else` with no block, none.
    let text = "fn f() {\n    if cfg!(a) { x } else { y }\n}\n";
    assert_eq!(held(text, &["else"]), [one(&["not(a)"])]);
    let text = "fn f() {\n    if cfg!(a) { x } else ; s1 { t1 }\n}\n";
    assert_eq!(
        held(text, &["else", "s1", "t1"]),
        [one(&["not(a)"]), one(&[]), one(&[])]
    );
}

#[test]
fn comments_strings_and_other_attributes_hold_no_cfg_and_unpaired_tokens_none_at_all() {
    let text = "// #[cfg(x)]\n/* #[cfg(y)] */\nfn f() {\n    let s = \"#[cfg(z)]\";\n    let r = r#\"#[cfg(w)]\"#;\n    a1\n}\n#[cfg_attr(x, inline)]\nfn g() { b1 }\n#[cfg(any(unix, windows))] #[cfg(x)]\nfn h() { c1 }\n";
    assert_eq!(
        held(text, &["a1", "b1", "c1"]),
        [one(&[]), one(&[]), one(&["any(unix, windows)", "x"])]
    );
    assert!(!cfgs(text).unwrap().whole);
    assert_eq!(cfgs("fn f() { (] }"), None);
    assert_eq!(cfgs("fn f() { \"a }"), None);
    assert_eq!(cfgs("fn f() {"), None);
}
