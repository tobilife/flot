//! A recorded run checked against the workspace as it is now.

use super::support::Workspace;
use crate::core::flow::Flow;
use crate::core::receipt::{Receipt, ToolIdentity};
use crate::engine::runner::{Revision, RunOptions, RunReport, Runner, StaleStep};

const FLOW: &str = r#"
[flow]
name = "stale"

[[step]]
id = "make"
run = "cat a.txt > out.txt"
inputs = ["a.txt"]
outputs = ["out.txt"]
claims = ["out.txt is a.txt"]
verify = "sh check.sh"
verify_inputs = ["check.sh"]

[[step]]
id = "use"
run = "cat b.txt"
needs = ["make"]
inputs = ["b.txt"]
"#;

fn workspace() -> Workspace {
    let workspace = Workspace::new(FLOW);
    workspace.write("a.txt", "a\n");
    workspace.write("b.txt", "b\n");
    workspace.write("check.sh", "cmp a.txt out.txt\n");
    workspace
}

fn receipts(workspace: &Workspace, report: &RunReport) -> Vec<Receipt> {
    report
        .steps
        .iter()
        .map(|step| workspace.receipt(report, &step.step_id))
        .collect()
}

fn stale_in(runner: &Runner<'_>, receipts: &[Receipt]) -> Vec<StaleStep> {
    runner.stale(receipts, true, Revision::Made).unwrap()
}

fn stale(step_id: &str, reason: &str) -> StaleStep {
    StaleStep {
        step_id: step_id.into(),
        reasons: vec![reason.into()],
    }
}

#[test]
fn a_run_stands_until_what_a_step_read_changes_and_then_only_that_step_is_stale() {
    let workspace = workspace();
    let report = workspace.run(&RunOptions::default());
    let receipts = receipts(&workspace, &report);
    assert!(stale_in(&workspace.runner(), &receipts).is_empty());
    workspace.write("a.txt", "changed\n");
    // `use` follows the receipt `make` had in the run, so what changed under
    // `make` is not said of it.
    assert_eq!(
        stale_in(&workspace.runner(), &receipts),
        [stale("make", "inputs changed: a.txt")]
    );
    workspace.write("a.txt", "a\n");
    workspace.write("check.sh", "cmp out.txt a.txt\n");
    workspace.write("b.txt", "changed\n");
    assert_eq!(
        stale_in(&workspace.runner(), &receipts),
        [
            stale("make", "proof inputs changed: check.sh"),
            stale("use", "inputs changed: b.txt")
        ]
    );
}

#[test]
fn an_output_put_back_is_as_recorded_and_one_changed_is_stale() {
    let workspace = workspace();
    let report = workspace.run(&RunOptions::default());
    let receipts = receipts(&workspace, &report);
    std::fs::remove_file(workspace.root().join("out.txt")).unwrap();
    assert!(stale_in(&workspace.runner(), &receipts).is_empty());
    workspace.write("out.txt", "edited\n");
    assert_eq!(
        stale_in(&workspace.runner(), &receipts),
        [stale(
            "make",
            "output out.txt changed since its receipt; the step runs again"
        )]
    );
}

#[test]
fn a_flow_that_changed_since_makes_its_run_stale() {
    let workspace = workspace();
    let report = workspace.run(&RunOptions::default());
    let receipts = receipts(&workspace, &report);
    let check = |flow: &str, whole: bool| {
        let flow = Flow::parse(flow).unwrap();
        Runner::new(&flow, workspace.root(), &workspace.store)
            .stale(&receipts, whole, Revision::Made)
            .unwrap()
    };
    let edited = FLOW.replace("cat b.txt", "cat b.txt b.txt");
    assert_eq!(
        check(&edited, true),
        [stale("use", "the flow defines the step differently now")]
    );
    let more = format!("{FLOW}\n[[step]]\nid = \"more\"\nrun = \"true\"\n");
    assert_eq!(
        check(&more, true),
        [stale(
            "more",
            "the flow has this step now; the run did not record it"
        )]
    );
    // A run of only some steps says nothing of the others.
    assert!(check(&more, false).is_empty());
    let fewer = FLOW[..FLOW.find("[[step]]\nid = \"use\"").unwrap()].to_string();
    assert_eq!(
        check(&fewer, true),
        [stale("use", "the flow no longer has this step")]
    );
}

#[test]
fn a_receipt_another_flot_recorded_is_stale_and_says_which() {
    let workspace = workspace();
    let report = workspace.run(&RunOptions::default());
    let mut receipts = receipts(&workspace, &report);
    // Another flot keys a step with its own version, so the key differs too.
    receipts[1].identity.tool.version = "0.0.1".into();
    receipts[1].identity.step_key = "sha256:keyed by flot 0.0.1".into();
    assert_eq!(
        stale_in(&workspace.runner(), &receipts),
        [stale(
            "use",
            &format!(
                "recorded by flot 0.0.1; this is flot {}",
                ToolIdentity::default().version
            )
        )]
    );
}

#[test]
fn many_changed_files_are_named_up_to_five_and_counted() {
    let workspace = Workspace::new(
        "[flow]\nname = \"many\"\n\n[[step]]\nid = \"all\"\nrun = \"true\"\ninputs = [\"*.txt\"]\n",
    );
    let names: Vec<String> = (1..=7).map(|n| format!("{n}.txt")).collect();
    for name in &names {
        workspace.write(name, "before\n");
    }
    let report = workspace.run(&RunOptions::default());
    let receipts = receipts(&workspace, &report);
    for (count, more) in [(5, ""), (6, " and 1 more"), (7, " and 2 more")] {
        for name in &names[..count] {
            workspace.write(name, &format!("after {count}\n"));
        }
        assert_eq!(
            stale_in(&workspace.runner(), &receipts),
            [stale(
                "all",
                &format!("inputs changed: 1.txt, 2.txt, 3.txt, 4.txt, 5.txt{more}")
            )]
        );
    }
}

#[test]
fn a_candidates_receipt_is_keyed_as_that_candidate_while_the_flow_still_names_it() {
    let flow = r#"
[flow]
name = "picks"

[[step]]
id = "pick"
run = '''printf '%s\n' "$FLOT_CANDIDATE" > pick.txt'''
outputs = ["pick.txt"]
candidates = ["one", "two"]
"#;
    let workspace = Workspace::new(flow);
    let report = workspace.run(&RunOptions::default());
    let receipts = receipts(&workspace, &report);
    let kept = receipts[0].identity.candidate.clone().unwrap();
    assert!(stale_in(&workspace.runner(), &receipts).is_empty());
    let other = if kept == "one" { "two" } else { "one" };
    let narrowed =
        Flow::parse(&flow.replace(r#"["one", "two"]"#, &format!("[\"{other}\", \"three\"]")))
            .unwrap();
    assert_eq!(
        Runner::new(&narrowed, workspace.root(), &workspace.store)
            .stale(&receipts, true, Revision::Made)
            .unwrap(),
        [stale(
            "pick",
            &format!("{kept} is no longer one of the step's candidates")
        )]
    );
}

#[test]
fn an_output_a_later_step_reads_is_read_as_recorded_while_it_is_not_on_disk() {
    let workspace =
        Workspace::new(&FLOW.replace("inputs = [\"b.txt\"]", "inputs = [\"b.txt\", \"out.txt\"]"));
    workspace.write("a.txt", "a\n");
    workspace.write("b.txt", "b\n");
    workspace.write("check.sh", "cmp a.txt out.txt\n");
    let report = workspace.run(&RunOptions::default());
    let receipts = receipts(&workspace, &report);
    // A run now puts `out.txt` back before `use` reads it.
    std::fs::remove_file(workspace.root().join("out.txt")).unwrap();
    assert!(stale_in(&workspace.runner(), &receipts).is_empty());
}
