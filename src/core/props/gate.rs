use proptest::prelude::*;

use crate::core::gate::schemata::{plan, rewrite, Function};
use crate::core::gate::{judge, parse_policy, Language, Mutant, Scope, Verdict};
use crate::core::mutants::Tested;

fn tested() -> impl Strategy<Value = Tested> {
    prop::sample::select(vec![
        Tested::Caught,
        Tested::Missed,
        Tested::Timeout,
        Tested::OutOfMemory,
        Tested::Unviable,
    ])
}

fn mutants() -> impl Strategy<Value = Vec<Mutant>> {
    prop::collection::vec((tested(), any::<bool>()), 0..12).prop_map(|results| {
        results
            .into_iter()
            .enumerate()
            .map(|(line, (result, allowed))| Mutant {
                file: "src/lib.rs".into(),
                line: u32::try_from(line).unwrap(),
                mutation: format!("m{line}"),
                language: Language::Rust,
                code: format!("sha256:{line}"),
                result,
                diff: None,
                // The policy allows only a mutant no test caught.
                allowed: (allowed && !matches!(result, Tested::Caught | Tested::Unviable))
                    .then(|| "equal either way".into()),
            })
            .collect()
    })
}

proptest! {
    /// 0.2.14: a mutant whose tests timed out or ran out of memory was
    /// counted as caught. It fails the gate unless the policy allows it,
    /// and a missed one fails it always, unless the policy allows that
    /// mutant; a pass needs one caught. 0.3.0: a gate past its budget
    /// judged nothing. One tested missed fails it still, and any left
    /// untested keeps it from a pass.
    #[test]
    fn only_a_caught_mutant_counts_for_the_tests(
        mutants in mutants(),
        allow in any::<bool>(),
        untested in 0usize..3,
    ) {
        let scope = Scope { judged: vec!["src/lib.rs".into()], ..Scope::default() };
        let policy = parse_policy(if allow { "allow_timeouts = true" } else { "" }).unwrap();
        let (verdict, reasons) = judge(&mutants, untested, &scope, &policy);
        let has = |result| mutants.iter().any(|m| m.result == result && m.allowed.is_none());
        let unfinished = has(Tested::Timeout) || has(Tested::OutOfMemory);
        let expected = if has(Tested::Missed) || (unfinished && !allow) {
            Verdict::Fail
        } else if has(Tested::Caught) && untested == 0 {
            Verdict::Pass
        } else {
            Verdict::Unproven
        };
        prop_assert_eq!(verdict, expected);
        prop_assert_eq!(reasons.is_empty(), verdict == Verdict::Pass);
    }

    /// The schemata leave everything outside a function as it was, and keep
    /// its body, as it was, for any mutant not chosen.
    #[test]
    fn a_function_built_into_schemata_keeps_its_body_for_any_other_mutant(
        before in "[a-z ;\n]{0,20}",
        body in "[a-z0-9 +*;\n]{0,30}",
        after in "[a-z ;\n]{0,20}",
    ) {
        let text = format!("{before}\nfn f() {{{body}}}\n{after}");
        let line = u32::try_from(before.matches('\n').count() + 2).unwrap();
        let end = u32::try_from(body.matches('\n').count()).unwrap() + line;
        let last = text.lines().nth(usize::try_from(end - 1).unwrap()).unwrap();
        let function = Function {
            id: 1,
            place: ((line, 1), (end, u32::try_from(last.chars().count() + 1).unwrap())),
            arms: Vec::new(),
        };
        let built = rewrite(&text, &[function], "").unwrap().text;
        prop_assert_eq!(
            built,
            format!("{before}\nfn f() {{ match __flot_schemata(1) {{\n_ => {{{body}}}\n}} }}\n{after}")
        );
    }

    /// Each mutant is in at most one function of a plan, numbered as listed.
    #[test]
    fn a_plan_places_each_mutant_once(spans in prop::collection::vec((1u32..6, 1u32..4), 0..10)) {
        let mutants: Vec<_> = spans
            .iter()
            .map(|&(start, length)| {
                let span = |a: u32, b: u32| serde_json::json!({"start": {"line": a, "column": 1}, "end": {"line": b, "column": 2}});
                serde_json::from_value(serde_json::json!({
                    "name": format!("a.rs:{start}:1: m"),
                    "file": "a.rs",
                    "span": span(start, start),
                    "function": {"span": span(start, start + length)},
                    "replacement": "x",
                }))
                .unwrap()
            })
            .collect();
        let (files, left) = plan(&mutants);
        let mut placed: Vec<usize> = files
            .values()
            .flatten()
            .flat_map(|f| f.arms.iter().map(|arm| arm.mutant as usize - 1))
            .chain(left)
            .collect();
        placed.sort_unstable();
        prop_assert_eq!(placed, (0..mutants.len()).collect::<Vec<_>>());
    }
}
