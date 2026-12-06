//! The profile the gate adds to a checkout's POM: PIT's Maven plugin with
//! the gate's settings over any of the project's own, which are not read.

use anyhow::{bail, Result};

use crate::core::gate::Java;

/// `pom`, a POM's text, with the profile `flot-gate` added: PIT's plugin,
/// of the policy's versions, mutating `classes` and those inside them,
/// `jobs` at once, with `features` turned on or off, as `-FSTATI`, writing
/// its XML report where `flot.reports` says.
pub(super) fn profiled(
    pom: &str,
    java: &Java,
    classes: &[&str],
    jobs: usize,
    features: &[&str],
) -> Result<String> {
    let targets: String = classes
        .iter()
        .flat_map(|class| [class.to_string(), format!("{class}$*")])
        .map(|target| format!("<param>{target}</param>"))
        .collect();
    let features: String = features
        .iter()
        .map(|feature| format!("<value>{feature}</value>"))
        .collect();
    let profile = format!(
        "<profile><id>flot-gate</id><build><plugins><plugin>\
<groupId>org.pitest</groupId><artifactId>pitest-maven</artifactId><version>{pitest}</version>\
<dependencies><dependency><groupId>org.pitest</groupId><artifactId>pitest-junit5-plugin</artifactId><version>{junit5}</version></dependency></dependencies>\
<configuration combine.self=\"override\">\
<targetClasses>{targets}</targetClasses>\
<outputFormats><outputFormat>XML</outputFormat></outputFormats>\
<timestampedReports>false</timestampedReports>\
<reportsDirectory>${{flot.reports}}</reportsDirectory>\
<threads>{jobs}</threads>\
<failWhenNoMutations>false</failWhenNoMutations>\
<withHistory>false</withHistory>\
<features>{features}</features>\
</configuration></plugin></plugins></build></profile>",
        pitest = java.pitest,
        junit5 = java.junit5,
    );
    let code = without_comments(pom);
    if let Some(at) = code.find("<profiles>") {
        let at = at + "<profiles>".len();
        return Ok(format!("{}{profile}{}", &pom[..at], &pom[at..]));
    }
    let Some(at) = code.rfind("</project>") else {
        bail!("the project's pom.xml has no </project>: it is no POM the gate can add PIT to");
    };
    Ok(format!(
        "{}<profiles>{profile}</profiles>{}",
        &pom[..at],
        &pom[at..]
    ))
}

/// `text` with each XML comment blanked out, its length kept, so what is
/// found in it is found where it is in `text`.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("<!--") {
        out.push_str(&rest[..at]);
        let end = rest[at..]
            .find("-->")
            .map_or(rest.len(), |end| at + end + 3);
        out.extend(
            rest[at..end]
                .chars()
                .map(|c| if c.is_ascii() { ' ' } else { c }),
        );
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::{profiled, without_comments};
    use crate::core::gate::Java;

    const POM: &str = "<project>\n  <!-- <profiles> and </project> -->\n  <artifactId>a</artifactId>\n</project>\n";

    #[test]
    fn the_profile_is_added_where_a_pom_has_its_profiles_else_before_its_end() {
        let java = Java::default();
        let added = profiled(POM, &java, &["a.Age", "a.Next"], 3, &["-FSTATI"]).unwrap();
        let (before, after) = added
            .split_once("<profiles><profile><id>flot-gate</id>")
            .unwrap();
        assert_eq!(before, &POM[..POM.rfind("</project>").unwrap()]);
        assert!(
            after.ends_with("</profile></profiles></project>\n"),
            "{after}"
        );
        for part in [
            "<artifactId>pitest-maven</artifactId><version>1.30.2</version>",
            "<artifactId>pitest-junit5-plugin</artifactId><version>1.2.3</version>",
            "<configuration combine.self=\"override\">",
            "<targetClasses><param>a.Age</param><param>a.Age$*</param><param>a.Next</param><param>a.Next$*</param></targetClasses>",
            "<reportsDirectory>${flot.reports}</reportsDirectory>",
            "<threads>3</threads>",
            "<failWhenNoMutations>false</failWhenNoMutations>",
            "<features><value>-FSTATI</value></features>",
        ] {
            assert!(after.contains(part), "{part}: {after}");
        }
        let with = "<project><profiles><profile><id>x</id></profile></profiles></project>";
        let added = profiled(with, &java, &["A"], 1, &[]).unwrap();
        assert!(added.contains("<features></features>"));
        assert!(added.starts_with("<project><profiles><profile><id>flot-gate</id>"));
        assert!(added.ends_with("</profile><profile><id>x</id></profile></profiles></project>"));
        assert_eq!(added.matches("<profiles>").count(), 1);
        let said = profiled("<!-- </project> -->", &java, &["A"], 1, &[]).unwrap_err();
        assert!(said
            .to_string()
            .starts_with("the project's pom.xml has no </project>"));
    }

    #[test]
    fn comments_are_blanked_where_they_are() {
        assert_eq!(without_comments("a<!-- b -->c"), "a          c");
        assert_eq!(without_comments("a<!-- é -->c").len(), "a<!-- é -->c".len());
        assert_eq!(without_comments("a<!-- open"), "a         ");
        assert_eq!(without_comments("plain"), "plain");
    }
}
