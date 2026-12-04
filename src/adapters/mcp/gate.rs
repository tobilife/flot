//! The gate over MCP: `flot_gate` judges HEAD's change as `flot gate`
//! does and says what to do next; `flot_gate_verify` checks a receipt as
//! `flot gate verify` does. Both need no flow, and both run at the top of
//! the work tree that holds the server's directory.

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{json, Value};

use crate::core::gate::Verdict;
use crate::service::gate::{self, Request};
use crate::service::StopSignal;

use super::Server;

/// What an agent does on each verdict.
pub(super) fn next(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Pass => "A test caught every mutant of the change. Report PASS as that: the tests catch these changes to the code, which does not say the code is right.",
        Verdict::Fail => "For each entry of `receipt.mutants` with a `diff`, write or tighten a test that fails on that change and passes on the code as committed, commit it, and call flot_gate again until it passes. Do not change the code only to make the mutant go away, weaken or delete a test, change or pass another policy, or add `#[mutants::skip]` or a `.cargo/mutants.toml`. If no test could tell a mutant from the code, ask the user rather than force one.",
        Verdict::Unproven => "Nothing shows the tests catch the change: report each of `receipt.reasons` to the user as it is, and do not call the change proven.",
        Verdict::Error => "The gate could not judge: report `error` to the user as it is. Commit uncommitted or untracked files it names and call flot_gate again; anything else is for the user to fix.",
    }
}

/// What an agent does when a receipt could not be checked at all.
pub(super) const UNCHECKED: &str = "The receipt could not be checked, so it does not hold: report `error` to the user as it is, and rely on no verdict it states. If `receipt` did not name the receipt flot_gate wrote, its `receipt_path`, call flot_gate_verify again with that; anything else is for the user to fix.";

/// The gate's answer when it could not judge, as `flot gate --json` gives it.
fn failed(error: &anyhow::Error) -> Value {
    json!({
        "verdict": Verdict::Error,
        "error": format!("{error:#}"),
        "next": next(Verdict::Error),
    })
}

/// A receipt's check when it could not be made: one that does not hold.
fn unchecked(error: &anyhow::Error) -> Value {
    json!({
        "verified": false,
        "verdict": Verdict::Error,
        "error": format!("{error:#}"),
        "next": UNCHECKED,
    })
}

impl Server {
    /// A gate tool's reply, and whether it is an error: one the gate could
    /// not judge, or a receipt that does not hold.
    pub(super) fn gate_tool(
        &self,
        name: &str,
        arguments: &Value,
        stop: &StopSignal,
    ) -> (Value, bool) {
        match name {
            "flot_gate" => self
                .gate(arguments, stop)
                .map(|value| (value, false))
                .unwrap_or_else(|error| (failed(&error), true)),
            _ => self
                .gate_verify(arguments)
                .unwrap_or_else(|error| (unchecked(&error), true)),
        }
    }

    /// `arguments[key]` as a path from the top of the work tree, `top`.
    fn path(top: &std::path::Path, arguments: &Value, key: &str) -> Option<PathBuf> {
        arguments
            .get(key)
            .and_then(Value::as_str)
            .map(|path| top.join(path))
    }

    fn gate(&self, arguments: &Value, stop: &StopSignal) -> Result<Value> {
        let top = gate::top(self.workspace.root())?;
        let (policy, out) = (
            Self::path(&top, arguments, "policy"),
            Self::path(&top, arguments, "out"),
        );
        let gated = gate::gate(&Request {
            root: &top,
            base: arguments.get("base").and_then(Value::as_str),
            policy: policy.as_deref(),
            out: out.as_deref(),
            // A receipt an agent asks for is unsigned: no key is the agent's.
            key: None,
            cache: None,
            stop,
            // MCP has no progress here: a tool call answers once.
            shard: None,
            progress: None,
        })?;
        let verdict = gated.envelope.receipt.verdict;
        let mut value = serde_json::to_value(&gated.envelope)?;
        value["verdict"] = serde_json::to_value(verdict)?;
        value["out"] = json!(gated.path.parent());
        value["receipt_path"] = json!(gated.path);
        value["next"] = json!(next(verdict));
        Ok(value)
    }

    fn gate_verify(&self, arguments: &Value) -> Result<(Value, bool)> {
        let top = gate::top(self.workspace.root())?;
        // The catalog requires it.
        let receipt = Self::path(&top, arguments, "receipt").unwrap_or_default();
        let policy = Self::path(&top, arguments, "policy");
        let trust = arguments.get("trust").and_then(Value::as_str);
        let checked = gate::verify(&top, &receipt, policy.as_deref(), trust)?;
        Ok((
            serde_json::to_value(checked.verified())?,
            !checked.refusals.is_empty(),
        ))
    }
}
