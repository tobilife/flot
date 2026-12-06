//! Which functions a build compiles: each marked with a `compile_error!`
//! naming it, the first thing in its body. The compiler expands every
//! macro of the code it compiles and none of the code a `cfg` leaves out,
//! so the errors a check of the marked code reports name the functions it
//! compiled, and only those.

use crate::core::mutants::Place;

/// The message of the mark of the function numbered `id`.
pub fn mark(id: u32) -> String {
    format!("flot compiled function {id}")
}

/// The message of the mark of the file numbered `id`.
pub fn file_mark(id: u32) -> String {
    format!("flot compiled file {id}")
}

/// `text`, the file numbered `file`, marked at its end, and each of
/// `functions`, a number and the place of a function, marked, and the
/// numbers of those it marked: a function not where it says, with no body,
/// or inside another, is not. The file's mark is compiled when anything in
/// it is, so a function not compiled in a file that is was left out.
pub fn marked(text: &str, file: u32, functions: &[(u32, Place)]) -> (String, Vec<u32>) {
    let mut opens: Vec<(usize, usize, u32)> = Vec::new();
    for &(id, place) in functions {
        let Some((start, end)) = super::offset(text, place.0).zip(super::offset(text, place.1))
        else {
            continue;
        };
        let Some((open, close)) = text.get(start..end).and_then(super::lex::body) else {
            continue;
        };
        opens.push((start + open, start + close, id));
    }
    opens.sort();
    // A function inside another is marked by the other's mark: the
    // compiler expands both or neither.
    let mut kept: Vec<(usize, usize, u32)> = Vec::new();
    for function in opens {
        if kept
            .last()
            .is_none_or(|last| !(last.0..=last.1).contains(&function.0))
        {
            kept.push(function);
        }
    }
    let mut out = String::with_capacity(text.len() + kept.len() * 48);
    let mut done = 0;
    for &(open, _, id) in &kept {
        out.push_str(&text[done..=open]);
        out.push_str(&format!(" compile_error!({:?});", mark(id)));
        done = open + 1;
    }
    out.push_str(&text[done..]);
    out.push_str(&format!("\ncompile_error!({:?});\n", file_mark(file)));
    (out, kept.iter().map(|&(_, _, id)| id).collect())
}

#[cfg(test)]
mod tests {
    use super::{file_mark, mark, marked};

    #[test]
    fn each_function_is_marked_first_in_its_body_on_its_line() {
        let text =
            "/// a\nfn a() -> u32 {\n    1\n}\n\nmod m {\n    pub fn b() { let _ = \"}\"; }\n}\n";
        let (out, ids) = marked(text, 3, &[(7, ((2, 1), (4, 2))), (9, ((7, 5), (7, 32)))]);
        assert_eq!(ids, [7, 9]);
        assert_eq!(
            out,
            "/// a\nfn a() -> u32 { compile_error!(\"flot compiled function 7\");\n    1\n}\n\nmod m {\n    pub fn b() { compile_error!(\"flot compiled function 9\"); let _ = \"}\"; }\n}\n\ncompile_error!(\"flot compiled file 3\");\n"
        );
        assert_eq!(out.lines().count(), text.lines().count() + 2);
        assert_eq!(mark(12), "flot compiled function 12");
        assert_eq!(file_mark(12), "flot compiled file 12");
    }

    #[test]
    fn a_function_not_where_it_says_or_inside_another_is_not_marked() {
        let text = "fn a() {\n    fn b() {}\n}\nconst C: u32 = 1;\n";
        let (out, ids) = marked(
            text,
            1,
            &[
                (1, ((1, 1), (3, 2))),
                (2, ((2, 5), (2, 14))),
                (3, ((4, 1), (4, 18))),
                (4, ((9, 1), (9, 2))),
            ],
        );
        assert_eq!(ids, [1]);
        assert_eq!(
            out,
            "fn a() { compile_error!(\"flot compiled function 1\");\n    fn b() {}\n}\nconst C: u32 = 1;\n\ncompile_error!(\"flot compiled file 1\");\n"
        );
        let (out, ids) = marked(text, 2, &[]);
        assert_eq!(
            out,
            format!("{text}\ncompile_error!(\"flot compiled file 2\");\n")
        );
        assert!(ids.is_empty());
    }
}
