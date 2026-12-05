use serde_json::json;

use super::{change, chosen, each, meta, status, Status, Tested};
use crate::core::digest;

/// A file as mutmut 3.10 writes it of `SOURCE`, cut to what the gate reads.
const MUTATED: &str = r#"ADULT = 18
@_mutmut_mutated(mutants_x_is_adult__mutmut)
def is_adult(age):
    return age >= ADULT


def x_is_adult__mutmut_orig(age):
    return age >= ADULT


def x_is_adult__mutmut_1(age):
    return age > ADULT

mutants_x_is_adult__mutmut['x_is_adult__mutmut_1'] = x_is_adult__mutmut_1


class Gate:
    def xǁGateǁok__mutmut_orig(self, n):
        total = sum(
            [n, self.low]
        )
        return total > 3

    def xǁGateǁok__mutmut_1(self, n):
        total = None
        return total > 3

    def xǁGateǁok__mutmut_10(self, n):
        total = sum(
            [n, self.low]
        )

mutants_xǁGateǁok__mutmut['xǁGateǁok__mutmut_1'] = 1
"#;

const SOURCE: &str = r#"ADULT = 18


def is_adult(age):
    return age >= ADULT


class Gate:
    def ok(self, n):
        total = sum(
            [n, self.low]
        )
        return total > 3
"#;

fn meta_of(codes: [Option<i64>; 3]) -> super::Meta {
    let value = json!({
        "exit_code_by_key": {
            "agepkg.x_is_adult__mutmut_1": codes[0],
            "agepkg.xǁGateǁok__mutmut_1": codes[1],
            "agepkg.xǁGateǁok__mutmut_10": codes[2],
        },
        "source_span_by_key": {
            "agepkg.x_is_adult__mutmut_1": [5, 14, 5, 23],
            "agepkg.xǁGateǁok__mutmut_1": [10, 16, 12, 9],
            "agepkg.xǁGateǁok__mutmut_10": [13, 8, 13, 24],
        },
        "hash_by_function_name": {},
    });
    meta(&serde_json::to_vec(&value).unwrap()).unwrap()
}

#[test]
fn a_mutant_reads_as_the_lines_it_replaces_in_its_function() {
    assert_eq!(
        change(MUTATED, "agepkg.x_is_adult__mutmut_1").unwrap(),
        (
            "replace return age >= ADULT with return age > ADULT in is_adult".to_string(),
            "-    return age >= ADULT\n+    return age > ADULT\n".to_string()
        )
    );
    // A method, and lines it joins.
    assert_eq!(
        change(MUTATED, "pkg.sub.xǁGateǁok__mutmut_1").unwrap().0,
        "replace total = sum( [n, self.low] ) with total = None in Gate.ok"
    );
    // A line it deletes; `_10` is not `_1`.
    assert_eq!(
        change(MUTATED, "agepkg.xǁGateǁok__mutmut_10").unwrap(),
        (
            "delete return total > 3 in Gate.ok".to_string(),
            "-        return total > 3\n".to_string()
        )
    );
    let refused = |name: &str| format!("{:#}", change(MUTATED, name).unwrap_err());
    assert_eq!(
        refused("agepkg.x_label__mutmut_1"),
        "mutmut wrote no function of agepkg.x_label__mutmut_1"
    );
    assert_eq!(
        refused("agepkg.is_adult"),
        "agepkg.is_adult is not the name of a mutant of mutmut's"
    );
    let same = "def x_f__mutmut_orig():\n    a\n\ndef x_f__mutmut_1():\n    a\n";
    assert_eq!(
        format!("{:#}", change(same, "m.x_f__mutmut_1").unwrap_err()),
        "m.x_f__mutmut_1 is the same as the code it mutates"
    );
}

#[test]
fn only_mutants_on_the_changed_lines_are_chosen() {
    let meta = meta_of([None; 3]);
    assert_eq!(chosen(&meta, &[(5, 5)]), ["agepkg.x_is_adult__mutmut_1"]);
    // A span that starts above the lines and ends in them, and one in.
    assert_eq!(
        chosen(&meta, &[(12, 13)]),
        ["agepkg.xǁGateǁok__mutmut_1", "agepkg.xǁGateǁok__mutmut_10"]
    );
    assert!(chosen(&meta, &[(1, 4), (6, 9), (14, 20)]).is_empty());
}

#[test]
fn each_chosen_mutant_is_judged_by_its_exit_code_or_left_untested() {
    let meta = meta_of([Some(0), Some(1), None]);
    let names: Vec<String> = meta.exit_code_by_key.keys().cloned().collect();
    let (each, untested) = each("src/agepkg/__init__.py", &meta, &names, SOURCE, MUTATED).unwrap();
    let said: Vec<(u32, &str, Tested)> = each
        .iter()
        .map(|each| (each.line, each.mutation.as_str(), each.tested))
        .collect();
    assert_eq!(
        said,
        [
            (
                5,
                "replace return age >= ADULT with return age > ADULT in is_adult",
                Tested::Missed
            ),
            (
                10,
                "replace total = sum( [n, self.low] ) with total = None in Gate.ok",
                Tested::Caught
            ),
        ]
    );
    assert_eq!(each[0].code, digest::bytes(b" >= ADULT"));
    assert_eq!(
        each[1].code,
        digest::bytes(b"sum(\n            [n, self.low]\n        )")
    );
    assert_eq!(each[0].file, "src/agepkg/__init__.py");
    assert_eq!(
        untested,
        [(
            "src/agepkg/__init__.py".to_string(),
            13,
            "delete return total > 3 in Gate.ok".to_string()
        )]
    );
    // Skipped is not counted; a code mutmut does not name is refused.
    let skipped = meta_of([Some(34), Some(34), Some(34)]);
    let (each, untested) = super::each("a.py", &skipped, &names, SOURCE, MUTATED).unwrap();
    assert!(each.is_empty() && untested.is_empty());
    let odd = meta_of([Some(99), None, None]);
    let error = super::each("a.py", &odd, &names, SOURCE, MUTATED).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "for agepkg.x_is_adult__mutmut_1 of a.py: mutmut's exit code 99, which flot does not know"
    );
    let outside = meta_of([Some(1), None, None]);
    let mut outside = outside;
    outside
        .source_span_by_key
        .insert("agepkg.x_is_adult__mutmut_1".into(), [50, 0, 50, 1]);
    let error = super::each("a.py", &outside, &names, SOURCE, MUTATED).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "mutmut places agepkg.x_is_adult__mutmut_1 outside a.py"
    );
}

#[test]
fn every_exit_code_of_mutmuts_table_is_judged() {
    let tested = |code| status(Some(code)).unwrap();
    for code in [1, 3, -11] {
        assert_eq!(tested(code), Status::Tested(Tested::Caught), "{code}");
    }
    for code in [0, 5, 33] {
        assert_eq!(tested(code), Status::Tested(Tested::Missed), "{code}");
    }
    for code in [36, 24, -24, 152, 255, -9] {
        assert_eq!(tested(code), Status::Tested(Tested::Timeout), "{code}");
    }
    assert_eq!(tested(37), Status::Tested(Tested::Unviable));
    assert_eq!(tested(34), Status::Skipped);
    assert_eq!(tested(2), Status::Untested);
    assert_eq!(status(None).unwrap(), Status::Untested);
    for code in [35, 4, 6, -1] {
        assert!(status(Some(code)).is_err(), "{code}");
    }
}

#[test]
fn a_meta_that_does_not_place_a_mutant_is_refused() {
    let unplaced = json!({"exit_code_by_key": {"m.x_f__mutmut_1": null}});
    assert_eq!(
        format!(
            "{:#}",
            meta(&serde_json::to_vec(&unplaced).unwrap()).unwrap_err()
        ),
        "mutmut does not say where it made m.x_f__mutmut_1: the gate needs mutmut 3.10 or later"
    );
    assert_eq!(
        format!("{:#}", meta(br#"{"exit_code_by_key": 3}"#).unwrap_err())
            .split(':')
            .next(),
        Some("mutmut's .meta is malformed")
    );
}

/// Functions as mutmut 3.10 writes them: a method whose signature takes
/// lines, a comment and a string among them, and a function whose default
/// mutmut mutates on its `def` line.
const SIGNED: &str = r#"class Signer:
    def xǁSignerǁunsign__mutmut_orig(  # (
        self,
        value: str = "(",
    ) -> bytes:
        try:
            return decode(value)
        except ValueError:
            raise Bad("Malformed")

    def xǁSignerǁunsign__mutmut_1(  # (
        self,
        value: str = "(",
    ) -> bytes:
        try:
            return decode(value)
        except ValueError:
            raise Bad(None)

    def xǁSignerǁunsign__mutmut_2(  # (
        self,
        value: str = "XX(XX",
    ) -> bytes:
        try:
            return decode(value)
        except ValueError:
            raise Bad("Malformed")


def x_sha__mutmut_orig(string: bytes = b"") -> t.Any:
    return sha1(string)


def x_sha__mutmut_1(string: bytes = b"XXXX") -> t.Any:
    return sha1(string)
"#;

#[test]
fn a_mutant_past_a_signature_of_many_lines_or_in_a_default_is_read() {
    let said = |name: &str| change(SIGNED, name).unwrap();
    assert_eq!(
        said("m.xǁSignerǁunsign__mutmut_1"),
        (
            "replace raise Bad(\"Malformed\") with raise Bad(None) in Signer.unsign".to_string(),
            "-            raise Bad(\"Malformed\")\n+            raise Bad(None)\n".to_string()
        )
    );
    assert_eq!(
        said("m.xǁSignerǁunsign__mutmut_2"),
        (
            "replace value: str = \"(\", with value: str = \"XX(XX\", in Signer.unsign".to_string(),
            "-        value: str = \"(\",\n+        value: str = \"XX(XX\",\n".to_string()
        )
    );
    assert_eq!(
        said("m.x_sha__mutmut_1"),
        (
            "replace def sha(string: bytes = b\"\") -> t.Any: with def sha(string: bytes = b\"XXXX\") -> t.Any: in sha".to_string(),
            "-def sha(string: bytes = b\"\") -> t.Any:\n+def sha(string: bytes = b\"XXXX\") -> t.Any:\n".to_string()
        )
    );
}
