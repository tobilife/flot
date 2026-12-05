use super::{class_of, each, mutation, of_file, reported, status, unescaped, Reported, Status};
use crate::core::digest;
use crate::core::mutants::Tested;

const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<mutations partial="true">
<mutation detected='false' status='SURVIVED' numberOfTestsRun='1'><sourceFile>Age.java</sourceFile><mutatedClass>com.example.age.Age</mutatedClass><mutatedMethod>isAdult</mutatedMethod><methodDescription>(I)Z</methodDescription><lineNumber>7</lineNumber><mutator>org.pitest.mutationtest.engine.gregor.mutators.ConditionalsBoundaryMutator</mutator><indexes><index>5</index></indexes><blocks><block>0</block></blocks><killingTest/><description>changed conditional boundary</description></mutation>
<mutation detected='true' status='KILLED' numberOfTestsRun='1'><sourceFile>Age.java</sourceFile><mutatedClass>com.example.age.Age$Rule</mutatedClass><mutatedMethod>&lt;init&gt;</mutatedMethod><methodDescription>(I)Z</methodDescription><lineNumber>12</lineNumber><mutator>M</mutator><killingTest>t</killingTest><description>replaced boolean return with true for com/example/age/Age$Rule::&lt;init&gt;</description></mutation>
<mutation detected="false" status="NO_COVERAGE" numberOfTestsRun="0"><sourceFile>Next.java</sourceFile><mutatedClass>Next</mutatedClass><mutatedMethod>next</mutatedMethod><lineNumber>3</lineNumber><description>Replaced integer addition with subtraction &amp; more</description></mutation>
</mutations>
"#;

#[test]
fn each_mutation_is_read_with_its_entities() {
    let read = reported(XML).unwrap();
    let said: Vec<(Status, &str, &str, &str, u32, &str)> = read
        .iter()
        .map(|r| {
            (
                r.status,
                r.source_file.as_str(),
                r.class.as_str(),
                r.method.as_str(),
                r.line,
                r.description.as_str(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (
                Status::Tested(Tested::Missed),
                "Age.java",
                "com.example.age.Age",
                "isAdult",
                7,
                "changed conditional boundary"
            ),
            (
                Status::Tested(Tested::Caught),
                "Age.java",
                "com.example.age.Age$Rule",
                "<init>",
                12,
                "replaced boolean return with true for com/example/age/Age$Rule::<init>"
            ),
            (
                Status::Tested(Tested::Missed),
                "Next.java",
                "Next",
                "next",
                3,
                "Replaced integer addition with subtraction & more"
            ),
        ]
    );
    assert!(reported("<mutations></mutations>").unwrap().is_empty());
}

#[test]
fn what_is_not_as_pit_writes_it_is_refused() {
    let one = |body: &str| format!("<mutation status='KILLED'>{body}</mutation>");
    let whole = "<sourceFile>A.java</sourceFile><mutatedClass>A</mutatedClass><mutatedMethod>m</mutatedMethod><lineNumber>1</lineNumber><description>d</description>";
    assert!(reported(&one(whole)).is_ok());
    let said = |xml: &str| format!("{:#}", reported(xml).unwrap_err());
    assert_eq!(
        said(&one(&whole.replace("<description>d</description>", ""))),
        "PIT's mutations.xml has a mutation with no <description>"
    );
    assert_eq!(
        said(&one(&whole.replace(">1<", ">x<"))),
        "PIT's line x is not a number: invalid digit found in string"
    );
    assert_eq!(
        said(&one(whole).replace("status='KILLED'", "status='ODD'")),
        "PIT's status ODD, which flot does not know"
    );
    assert_eq!(
        said(&one(whole).replace(" status='KILLED'", " detected='true'")),
        "PIT's mutations.xml has a mutation with no status"
    );
    assert_eq!(
        said(&one(whole).replace("</mutation>", "")),
        "PIT's mutations.xml has a mutation that is not closed"
    );
    assert_eq!(
        said(&one(&whole.replace("</lineNumber>", ""))),
        "<lineNumber> is not closed"
    );
}

#[test]
fn each_status_reads_as_the_gate_judges_it() {
    for (word, said) in [
        ("KILLED", Status::Tested(Tested::Caught)),
        ("SURVIVED", Status::Tested(Tested::Missed)),
        ("NO_COVERAGE", Status::Tested(Tested::Missed)),
        ("TIMED_OUT", Status::Tested(Tested::Timeout)),
        ("MEMORY_ERROR", Status::Tested(Tested::OutOfMemory)),
        ("NON_VIABLE", Status::Tested(Tested::Unviable)),
        ("RUN_ERROR", Status::Tested(Tested::Unviable)),
        ("NOT_STARTED", Status::Untested),
        ("STARTED", Status::Untested),
    ] {
        assert_eq!(status(word).unwrap(), said, "{word}");
    }
}

#[test]
fn entities_and_character_references_are_read() {
    assert_eq!(
        unescaped("a&lt;b&gt;c&amp;d&quot;e&apos;f&#65;&#x42;").unwrap(),
        "a<b>c&d\"e'fAB"
    );
    assert_eq!(unescaped("plain").unwrap(), "plain");
    let said = |text: &str| format!("{:#}", unescaped(text).unwrap_err());
    assert_eq!(said("a & b"), "an `&` that ends no entity");
    assert_eq!(said("&nope;"), "the entity &nope; flot does not know");
    assert_eq!(said("&#xD800;"), "the entity &#xD800; flot does not know");
}

#[test]
fn a_file_is_named_for_its_class_in_its_package() {
    let source = "// x\npackage com.example.age;\n\npublic final class Age {}\n";
    let path = "src/main/java/com/example/age/Age.java";
    assert_eq!(
        class_of(path, source).as_deref(),
        Some("com.example.age.Age")
    );
    assert_eq!(
        class_of("Top.java", "class Top {}\n").as_deref(),
        Some("Top")
    );
    assert_eq!(class_of("a/package-info.java", "package a;\n"), None);
    assert_eq!(class_of("a/.java", ""), None);
    assert_eq!(class_of("a/Age.kt", "package a\n"), None);
    // `packaged` is no package.
    assert_eq!(
        class_of("A.java", "  package\tx.y ;\nint packaged;\n").as_deref(),
        Some("x.y.A")
    );
    assert_eq!(class_of("A.java", "int packaged;\n").as_deref(), Some("A"));
}

fn mutant(class: &str, source_file: &str, description: &str) -> Reported {
    Reported {
        status: Status::Untested,
        source_file: source_file.into(),
        class: class.into(),
        method: "isAdult".into(),
        line: 2,
        description: description.into(),
    }
}

#[test]
fn a_mutant_is_of_a_file_by_its_outer_class_and_source_file() {
    let path = "src/main/java/a/Age.java";
    assert!(of_file(&mutant("a.Age", "Age.java", ""), path, "a.Age"));
    assert!(of_file(
        &mutant("a.Age$Rule$1", "Age.java", ""),
        path,
        "a.Age"
    ));
    assert!(!of_file(&mutant("a.Ages", "Age.java", ""), path, "a.Age"));
    assert!(!of_file(&mutant("a.Age", "Other.java", ""), path, "a.Age"));
}

#[test]
fn a_mutant_reads_as_what_it_does_in_its_class_and_method() {
    let said = |class: &str, description: &str| mutation(&mutant(class, "A.java", description));
    assert_eq!(
        said("com.example.Age", "changed conditional boundary"),
        "changed conditional boundary in Age.isAdult"
    );
    assert_eq!(
        said(
            "Age$Rule",
            "replaced boolean return with true for Age$Rule::isAdult"
        ),
        "replaced boolean return with true in Age.Rule.isAdult"
    );
    assert_eq!(
        said("Age", "removed call to for loop"),
        "removed call to for loop in Age.isAdult"
    );
    let source = "class Age {\n    boolean isAdult(int a) { return a >= 18; }\n}\n";
    let made = each(
        "src/Age.java",
        &mutant("Age", "Age.java", "negated conditional"),
        Tested::Missed,
        source,
    )
    .unwrap();
    assert_eq!(
        (
            made.line,
            made.mutation.as_str(),
            made.diff.as_str(),
            made.tested
        ),
        (2, "negated conditional in Age.isAdult", "", Tested::Missed)
    );
    assert_eq!(
        made.code,
        digest::bytes(b"boolean isAdult(int a) { return a >= 18; }")
    );
    let far = Reported {
        line: 9,
        ..mutant("Age", "Age.java", "x")
    };
    assert_eq!(
        format!(
            "{:#}",
            each("src/Age.java", &far, Tested::Caught, source).unwrap_err()
        ),
        "PIT places a mutant of src/Age.java at line 9, past its end"
    );
}
