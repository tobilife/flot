//! The policy's `[java]` table.

use super::*;

#[test]
fn a_policy_left_empty_judges_java_with_pit_and_reviews_its_build_files() {
    let policy = parse_policy("").unwrap();
    for file in [
        "pom.xml",
        "api/pom.xml",
        "build.gradle",
        "app/build.gradle.kts",
        "settings.gradle",
        "settings.gradle.kts",
        "gradle.properties",
        ".mvn/wrapper/maven-wrapper.properties",
        "api/.mvn/jvm.config",
        "mvnw",
        "mvnw.cmd",
        "gradle/wrapper/gradle-wrapper.jar",
        "gradlew",
        "gradlew.bat",
    ] {
        assert!(Policy::matches(&policy.review, file), "{file}");
    }
    assert!(!Policy::matches(&policy.review, "src/main/java/Pom.java"));
    assert!(Policy::matches(&policy.java.code, "src/main/java/a/A.java"));
    assert!(Policy::matches(&policy.java.code, "A.java"));
    let java = &policy.java;
    assert_eq!(
        (
            java.maven.as_str(),
            java.pitest.as_str(),
            java.junit5.as_str()
        ),
        ("mvn", "1.30.2", "1.2.3")
    );
    let set = parse_policy("[java]\nmaven = \"./mvnw\"\npitest = \"1.31.0-RC_1\"").unwrap();
    assert_eq!(
        (set.java.maven.as_str(), set.java.pitest.as_str()),
        ("./mvnw", "1.31.0-RC_1")
    );
    let versions = "the policy's `java.pitest` and `java.junit5` are each a version, as `1.30.2`";
    for (text, said) in [
        (
            "[java]\nmaven = \" \"",
            "the policy's `java.maven` is a command",
        ),
        ("[java]\npitest = \"\"", versions),
        ("[java]\npitest = \"1</version>\"", versions),
        ("[java]\njunit5 = \"1.2 \"", versions),
        ("[java]\ncode = [\"[\"]", "`[` is not a glob"),
        ("[java]\ngradle = true", "not a gate policy"),
    ] {
        let error = format!("{:#}", parse_policy(text).unwrap_err());
        assert!(error.contains(said), "{text}: {error}");
    }
}
