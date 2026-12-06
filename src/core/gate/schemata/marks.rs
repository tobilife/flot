//! Marks a check finds compiled: a `macro_rules!` no code uses, at the end
//! of a file, which the compiler warns of once for each build that compiles
//! it, naming it. One with no `cfg` is compiled wherever its file is; one
//! behind the `cfg`s that hold at a place in the file is compiled where
//! they all hold. A warning, not an error, so the crate builds and every
//! target that uses it is checked too; warned of in spite of the crate's
//! own levels, which the macro's attribute is inside.

/// The name of the mark of the file numbered `file`.
pub fn file_mark(file: u32) -> String {
    format!("flot_compiled_{file}")
}

/// The name of the mark of the `cfg`s numbered `cfgs` in the file numbered
/// `file`.
pub fn mark(file: u32, cfgs: u32) -> String {
    format!("flot_compiled_{file}_{cfgs}")
}

/// `text`, the file numbered `file`, with its mark at its end, and that of
/// each of `cfgs`, the predicates that hold at places in it, numbered from
/// 1. Each predicate is on lines of its own, as it may end in a comment.
pub fn marked(text: &str, file: u32, cfgs: &[Vec<String>]) -> String {
    let unused = |name: String| {
        format!("#[warn(unused_macros)]\nmacro_rules! {name} {{\n    () => {{}};\n}}\n")
    };
    let mut out = format!("{text}\n{}", unused(file_mark(file)));
    for (number, predicates) in (1..).zip(cfgs) {
        out.push_str(&format!(
            "#[cfg(all(\n{}\n))]\n{}",
            predicates.join("\n,\n"),
            unused(mark(file, number))
        ));
    }
    out
}

/// The name of the mark a compiler's warning, `message`, is of; none for
/// another.
pub fn warned(message: &str) -> Option<&str> {
    let name = message.strip_prefix("unused macro definition: `")?;
    let name = name.strip_suffix('`')?;
    name.starts_with("flot_compiled_").then_some(name)
}

#[cfg(test)]
mod tests {
    use super::{file_mark, mark, marked, warned};

    #[test]
    fn a_file_is_marked_at_its_end_and_each_set_of_cfgs_behind_them_all() {
        let text = "fn a() {} // ends in a comment";
        let cfgs = [
            vec!["unix".to_string()],
            vec!["feature = \"x\" // why".to_string(), "test".to_string()],
        ];
        assert_eq!(
            marked(text, 3, &cfgs),
            "fn a() {} // ends in a comment\n\
             #[warn(unused_macros)]\nmacro_rules! flot_compiled_3 {\n    () => {};\n}\n\
             #[cfg(all(\nunix\n))]\n\
             #[warn(unused_macros)]\nmacro_rules! flot_compiled_3_1 {\n    () => {};\n}\n\
             #[cfg(all(\nfeature = \"x\" // why\n,\ntest\n))]\n\
             #[warn(unused_macros)]\nmacro_rules! flot_compiled_3_2 {\n    () => {};\n}\n"
        );
        assert_eq!(
            marked(text, 1, &[]),
            format!("{text}\n#[warn(unused_macros)]\nmacro_rules! flot_compiled_1 {{\n    () => {{}};\n}}\n")
        );
        assert_eq!(
            (file_mark(12), mark(12, 4)),
            ("flot_compiled_12".into(), "flot_compiled_12_4".into())
        );
    }

    #[test]
    fn a_warning_is_of_a_mark_only_when_it_names_an_unused_mark() {
        assert_eq!(
            warned("unused macro definition: `flot_compiled_3_1`"),
            Some("flot_compiled_3_1")
        );
        assert_eq!(warned("unused macro definition: `mine`"), None);
        assert_eq!(warned("unused macro definition: `flot_compiled_3"), None);
        assert_eq!(warned("unused variable: `flot_compiled_3`"), None);
    }
}
