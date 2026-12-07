//! A change to Java, judged by PIT in a checkout of HEAD outside the work
//! tree.
//!
//! It needs Java and Maven, which fetches PIT, so it is ignored unless run
//! by name; CI's `gate-java` job runs it.

use crate::core::gate::Verdict;
use crate::core::mutants::Tested;

use super::Fixture;

const POM: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>com.example</groupId>
  <artifactId>age</artifactId>
  <version>1.0</version>
  <properties>
    <maven.compiler.release>17</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
  <dependencies>
    <dependency>
      <groupId>org.junit.jupiter</groupId>
      <artifactId>junit-jupiter</artifactId>
      <version>5.11.4</version>
      <scope>test</scope>
    </dependency>
  </dependencies>
  <build>
    <plugins>
      <plugin>
        <artifactId>maven-surefire-plugin</artifactId>
        <version>3.5.2</version>
      </plugin>
    </plugins>
  </build>
</project>
"#;

const AGE: &str = "package com.example.age;\n\npublic final class Age {\n    public static final int ADULT = 18;\n\n    public static boolean isAdult(int age) {\n        return age >= ADULT;\n    }\n}\n";

const TESTS: &str = "package com.example.age;\n\nimport static org.junit.jupiter.api.Assertions.assertTrue;\n\nimport org.junit.jupiter.api.Test;\n\nclass AgeTest {\n    @Test\n    void anAdultIsOne() {\n        assertTrue(Age.isAdult(30));\n    }\n}\n";

#[test]
#[ignore = "needs Java and Maven; CI's gate-java job runs it"]
fn a_change_to_java_fails_on_a_weak_test_and_passes_on_a_strong_one() {
    let fixture = Fixture::with(&[("pom.xml", POM), (".gitignore", "target\n")]);
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("no crate");
    fixture.git(&["branch", "-f", "main"]);
    let age = "src/main/java/com/example/age/Age.java";
    let test = "src/test/java/com/example/age/AgeTest.java";
    fixture.write(age, AGE);
    fixture.write(test, TESTS);
    fixture.commit("isAdult, with a weak test");
    let policy = fixture.policy("");

    let weak = fixture.gate(&policy, None).unwrap();
    let receipt = &weak.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Fail, "{receipt:#?}");
    assert_eq!(receipt.scope.judged, [age]);
    assert_eq!(receipt.scope.left_out, [test]);
    assert_eq!(receipt.engines, ["PIT 1.30.2"]);
    let missed: Vec<String> = receipt
        .mutants
        .iter()
        .filter(|m| m.result == Tested::Missed)
        .map(|m| format!("{}:{}: {}", m.file, m.line, m.mutation))
        .collect();
    assert_eq!(
        missed,
        [
            format!("{age}:7: changed conditional boundary in Age.isAdult"),
            format!("{age}:7: replaced boolean return with true in Age.isAdult"),
        ]
    );
    // Nothing of it is left in the work tree.
    assert_eq!(fixture.git(&["status", "--porcelain", "--ignored"]), "");

    let strong = TESTS.replace(
        "assertTrue(Age.isAdult(30));",
        "assertTrue(Age.isAdult(30) && Age.isAdult(18) && !Age.isAdult(17));",
    );
    fixture.write(test, &strong);
    fixture.commit("test isAdult at 17 and 18");
    let strong = fixture.gate(&policy, None).unwrap();
    let receipt = &strong.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    assert_eq!(receipt.mutants.len(), 3, "{receipt:#?}");
}

const RULE: &str = "package com.example.age;\n\n@FunctionalInterface\npublic interface Rule {\n    boolean test(int age);\n\n    Rule ADULT = age -> age >= 18;\n}\n";

const LIMITS: &str = "package com.example.age;\n\npublic final class Limits {\n    public static final int MAX;\n\n    static {\n        int max = 10;\n        max = max * 2;\n        MAX = max;\n    }\n\n    private Limits() {}\n}\n";

const RULE_TESTS: &str = "package com.example.age;\n\nimport static org.junit.jupiter.api.Assertions.*;\n\nimport org.junit.jupiter.api.Test;\n\nclass RuleTest {\n    @Test\n    void adults() {\n        assertTrue(Rule.ADULT.test(18));\n        assertFalse(Rule.ADULT.test(17));\n    }\n\n    @Test\n    void limits() {\n        assertEquals(20, Limits.MAX);\n    }\n}\n";

#[test]
#[ignore = "needs Java and Maven; CI's gate-java job runs it"]
fn a_lambda_pit_takes_for_static_is_judged_and_a_static_initializer_proves_nothing() {
    let fixture = Fixture::with(&[("pom.xml", POM), (".gitignore", "target\n")]);
    std::fs::remove_file(fixture.root().join("Cargo.toml")).unwrap();
    fixture.commit("no crate");
    fixture.git(&["branch", "-f", "main"]);
    let rule = "src/main/java/com/example/age/Rule.java";
    fixture.write(rule, RULE);
    let tests = "src/test/java/com/example/age/RuleTest.java";
    let limited =
        "\n    @Test\n    void limits() {\n        assertEquals(20, Limits.MAX);\n    }\n";
    fixture.write(tests, &RULE_TESTS.replace(limited, ""));
    fixture.commit("a rule, tested");
    let policy = fixture.policy("");
    // PIT's filter of static initializers leaves the lambda out; run
    // again without it, its tests catch each of its mutants.
    let gated = fixture.gate(&policy, None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Pass, "{receipt:#?}");
    assert!(
        receipt.mutants.len() >= 2
            && receipt
                .mutants
                .iter()
                .all(|m| m.file == rule && m.line == 7 && m.result == Tested::Caught),
        "{receipt:#?}"
    );

    // A static initializer runs once in a JVM, before PIT puts a mutant
    // in: that its tests did not catch one proves nothing.
    fixture.git(&["branch", "-f", "main", "HEAD"]);
    let limits = "src/main/java/com/example/age/Limits.java";
    fixture.write(limits, LIMITS);
    fixture.write(tests, RULE_TESTS);
    fixture.commit("MAX worked out as the class is initialized");
    let gated = fixture.gate(&policy, None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    let unproven: Vec<(&str, &str)> = receipt
        .scope
        .unproven
        .iter()
        .map(|u| (u.path.as_str(), u.reason.as_str()))
        .collect();
    assert_eq!(unproven.len(), 1, "{unproven:?}");
    assert_eq!(unproven[0].0, limits);
    assert!(
        unproven[0].1.starts_with("its mutants on line 8 are of code PIT mutates only with its filter of static initializers (FSTATI) off"),
        "{unproven:?}"
    );

    // A file of no code the class's initialization runs, as `javap` reads
    // its class: PIT does not run again.
    fixture.git(&["branch", "-f", "main", "HEAD"]);
    let named = "src/main/java/com/example/age/Named.java";
    fixture.write(
        named,
        "package com.example.age;\n\npublic interface Named {\n    String name();\n}\n",
    );
    fixture.commit("a name");
    let gated = fixture.gate(&policy, None).unwrap();
    let receipt = &gated.envelope.receipt;
    assert_eq!(receipt.verdict, Verdict::Unproven, "{receipt:#?}");
    assert_eq!(receipt.scope.unproven[0].path, named);
    let out = gated.path.parent().unwrap();
    assert!(out.join("javap.log").exists());
    assert!(!out.join("pit-statics.log").exists());
}
