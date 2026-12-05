use super::{change, each, replacement, reported, Reported, Status, OPERATORS};
use crate::core::digest;
use crate::core::mutants::Tested;

const PRINTED: &str = "Starting...
Gathering files diff...
Gathering coverage... done in 96.5ms
      KILLED INVERT_LOGICAL at age/age.go:6:22
       LIVED CONDITIONALS_BOUNDARY at age/age.go:6:13
 NOT COVERED ARITHMETIC_BASE at age/next.go:10:13
   TIMED OUT INCREMENT_DECREMENT at a:b/c.go:3:4
  NOT VIABLE INVERT_NEGATIVES at age/age.go:7:9
     SKIPPED CONDITIONALS_NEGATION at age/age.go:6:13
    RUNNABLE INVERT_LOOPCTRL at age/age.go:8:3
     UNKNOWN CONDITIONALS_NEGATION at age/age.go:6:13
     KILLED CONDITIONALS_NEGATION at age/age.go:x:13

Mutation testing completed in 383 milliseconds
Killed: 4, Lived: 2, Not covered: 0
";

fn at(status: Status, kind: &str, file: &str, line: u32, column: u32) -> Reported {
    Reported {
        status,
        kind: kind.into(),
        file: file.into(),
        line,
        column,
    }
}

#[test]
fn each_line_that_names_a_mutant_is_read_and_the_rest_left() {
    assert_eq!(
        reported(PRINTED),
        [
            at(
                Status::Tested(Tested::Caught),
                "INVERT_LOGICAL",
                "age/age.go",
                6,
                22
            ),
            at(
                Status::Tested(Tested::Missed),
                "CONDITIONALS_BOUNDARY",
                "age/age.go",
                6,
                13
            ),
            at(
                Status::Tested(Tested::Missed),
                "ARITHMETIC_BASE",
                "age/next.go",
                10,
                13
            ),
            at(
                Status::Tested(Tested::Timeout),
                "INCREMENT_DECREMENT",
                "a:b/c.go",
                3,
                4
            ),
            at(
                Status::Tested(Tested::Unviable),
                "INVERT_NEGATIVES",
                "age/age.go",
                7,
                9
            ),
            at(
                Status::Skipped,
                "CONDITIONALS_NEGATION",
                "age/age.go",
                6,
                13
            ),
            at(Status::Runnable, "INVERT_LOOPCTRL", "age/age.go", 8, 3),
        ]
    );
}

const SOURCE: &str = "package age

const Adult = 18

// IsAdult says whether age is of an adult.
func IsAdult(age int) bool {
\treturn age >= Adult && age < 200
}

func (g *Gate[T]) Ok(n int) int {
\tfor n > 0 {
\t\tn -= 1
\t\tbreak
\t}
\treturn n % 2
}
";

/// What the mutant of `kind` at `line`:`column` of [`SOURCE`] does.
fn does(kind: &str, line: u32, column: u32) -> String {
    let reported = at(Status::Runnable, kind, "age.go", line, column);
    change(&reported, SOURCE).map_or_else(|e| format!("{e:#}"), |(mutation, _, _)| mutation)
}

#[test]
fn a_mutant_reads_as_the_operator_it_replaces_what_with_and_in_which_function() {
    assert_eq!(
        does("CONDITIONALS_BOUNDARY", 7, 13),
        "replace >= with > in IsAdult"
    );
    assert_eq!(
        does("CONDITIONALS_NEGATION", 7, 13),
        "replace >= with < in IsAdult"
    );
    assert_eq!(
        does("INVERT_LOGICAL", 7, 22),
        "replace && with || in IsAdult"
    );
    assert_eq!(
        does("CONDITIONALS_NEGATION", 7, 29),
        "replace < with >= in IsAdult"
    );
    assert_eq!(
        does("CONDITIONALS_BOUNDARY", 11, 8),
        "replace > with >= in Gate.Ok"
    );
    assert_eq!(
        does("INVERT_ASSIGNMENTS", 12, 5),
        "replace -= with += in Gate.Ok"
    );
    assert_eq!(
        does("REMOVE_SELF_ASSIGNMENTS", 12, 5),
        "replace -= with = in Gate.Ok"
    );
    assert_eq!(
        does("INVERT_LOOPCTRL", 13, 3),
        "replace break with continue in Gate.Ok"
    );
    assert_eq!(
        does("ARITHMETIC_BASE", 15, 11),
        "replace % with * in Gate.Ok"
    );
    // Outside any function, it names none.
    assert_eq!(
        does("ARITHMETIC_BASE", 3, 7),
        "no operator gremlins mutates starts there"
    );
    let constant = "package age\n\nconst Twice = 2 * 9\n";
    let reported = at(Status::Runnable, "ARITHMETIC_BASE", "age.go", 3, 17);
    assert_eq!(change(&reported, constant).unwrap().0, "replace * with /");
}

#[test]
fn what_it_cannot_place_or_does_not_know_is_refused() {
    assert_eq!(
        does("ARITHMETIC_BASE", 99, 1),
        "it is past the end of the file"
    );
    assert_eq!(
        does("ARITHMETIC_BASE", 7, 99),
        "it is past the end of its line"
    );
    assert_eq!(
        does("INVERT_LOGICAL", 7, 13),
        "it makes nothing flot knows of >="
    );
    let reported = at(Status::Runnable, "INVERT_LOGICAL", "age.go", 7, 13);
    let said = format!(
        "{:#}",
        each("age/age.go", &reported, Tested::Caught, SOURCE).unwrap_err()
    );
    assert_eq!(
        said,
        "gremlins' INVERT_LOGICAL at age/age.go:7:13: it makes nothing flot knows of >="
    );
}

#[test]
fn a_mutant_holds_its_line_s_digest_and_the_line_before_and_after() {
    let reported = at(Status::Runnable, "CONDITIONALS_BOUNDARY", "age.go", 7, 13);
    let made = each("age/age.go", &reported, Tested::Missed, SOURCE).unwrap();
    assert_eq!(
        (made.file.as_str(), made.line, made.tested),
        ("age/age.go", 7, Tested::Missed)
    );
    assert_eq!(
        made.diff,
        "-\treturn age >= Adult && age < 200\n+\treturn age > Adult && age < 200\n"
    );
    assert_eq!(
        made.code,
        digest::bytes(b"return age >= Adult && age < 200")
    );
}

/// gremlins' own table, 0.7.0's `mappings.go`, as kind, operator and what
/// it makes of it.
const TABLE: [(&str, &str, &str); 54] = [
    ("ARITHMETIC_BASE", "+", "-"),
    ("ARITHMETIC_BASE", "-", "+"),
    ("ARITHMETIC_BASE", "*", "/"),
    ("ARITHMETIC_BASE", "/", "*"),
    ("ARITHMETIC_BASE", "%", "*"),
    ("CONDITIONALS_BOUNDARY", ">=", ">"),
    ("CONDITIONALS_BOUNDARY", ">", ">="),
    ("CONDITIONALS_BOUNDARY", "<=", "<"),
    ("CONDITIONALS_BOUNDARY", "<", "<="),
    ("CONDITIONALS_NEGATION", "==", "!="),
    ("CONDITIONALS_NEGATION", "!=", "=="),
    ("CONDITIONALS_NEGATION", ">=", "<"),
    ("CONDITIONALS_NEGATION", ">", "<="),
    ("CONDITIONALS_NEGATION", "<=", ">"),
    ("CONDITIONALS_NEGATION", "<", ">="),
    ("INCREMENT_DECREMENT", "++", "--"),
    ("INCREMENT_DECREMENT", "--", "++"),
    ("INVERT_ASSIGNMENTS", "+=", "-="),
    ("INVERT_ASSIGNMENTS", "-=", "+="),
    ("INVERT_ASSIGNMENTS", "*=", "/="),
    ("INVERT_ASSIGNMENTS", "/=", "*="),
    ("INVERT_ASSIGNMENTS", "%=", "*="),
    ("INVERT_BITWISE", "&", "|"),
    ("INVERT_BITWISE", "|", "&"),
    ("INVERT_BITWISE", "^", "&"),
    ("INVERT_BITWISE", "&^", "&"),
    ("INVERT_BITWISE", "<<", ">>"),
    ("INVERT_BITWISE", ">>", "<<"),
    ("INVERT_BWASSIGN", "&=", "|="),
    ("INVERT_BWASSIGN", "|=", "&="),
    ("INVERT_BWASSIGN", "^=", "&="),
    ("INVERT_BWASSIGN", "&^=", "&="),
    ("INVERT_BWASSIGN", "<<=", ">>="),
    ("INVERT_BWASSIGN", ">>=", "<<="),
    ("INVERT_LOGICAL", "&&", "||"),
    ("INVERT_LOGICAL", "||", "&&"),
    ("INVERT_LOOPCTRL", "break", "continue"),
    ("INVERT_LOOPCTRL", "continue", "break"),
    ("INVERT_NEGATIVES", "-", "+"),
    ("REMOVE_SELF_ASSIGNMENTS", "+=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "-=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "*=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "/=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "%=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "&=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "|=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "^=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "<<=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", ">>=", "="),
    ("REMOVE_SELF_ASSIGNMENTS", "&^=", "="),
    // Not of gremlins' table: none.
    ("REMOVE_SELF_ASSIGNMENTS", "==", ""),
    ("REMOVE_SELF_ASSIGNMENTS", "<=", ""),
    ("INVERT_NEGATIVES", "+", ""),
    ("NO_SUCH_KIND", "+", ""),
];

#[test]
fn each_kind_makes_of_each_operator_what_gremlins_table_says_and_nothing_else() {
    for (kind, operator, made) in TABLE {
        let made = Some(made).filter(|made| !made.is_empty());
        assert_eq!(replacement(kind, operator), made, "{kind} of {operator}");
    }
    // Every pair the table does not name makes nothing.
    let kinds: Vec<&str> = TABLE.iter().map(|(kind, _, _)| *kind).collect();
    for kind in kinds {
        for operator in OPERATORS {
            let named = TABLE
                .iter()
                .any(|(k, o, made)| (*k, *o) == (kind, operator) && !made.is_empty());
            assert_eq!(
                replacement(kind, operator).is_some(),
                named,
                "{kind} of {operator}"
            );
        }
    }
}
