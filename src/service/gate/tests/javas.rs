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
