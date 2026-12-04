//! What `flot gate --json` prints: one shape for every verdict, ERROR
//! included, led by the verdict and naming where the output went; a
//! receipt checked; a key made; and a policy's allow entry.

use std::path::Path;

use serde::Serialize;

use crate::core::gate::{Envelope, Verdict};
use crate::core::mutants::Allowed;
use crate::service::gate::Checked;

use super::text::out;

/// The gate's answer: the verdict, why it could not judge when it could
/// not, where its output and its receipt are, and the receipt itself.
#[derive(Serialize)]
struct Answer<'a> {
    verdict: Verdict,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    out: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    receipt_path: Option<String>,
    #[serde(flatten)]
    envelope: Option<&'a Envelope>,
}

fn shown(path: &Path) -> String {
    path.display().to_string()
}

/// The receipt at `path`, with its verdict and where it was written.
pub(super) fn gated(envelope: &Envelope, path: &Path) -> String {
    let answer = Answer {
        verdict: envelope.receipt.verdict,
        error: None,
        out: Some(shown(out(path))),
        receipt_path: Some(shown(path)),
        envelope: Some(envelope),
    };
    serde_json::to_string_pretty(&answer).expect("a receipt serializes")
}

/// Why the gate could not judge, `said`.
pub(super) fn failed(said: &str, out: Option<&Path>) -> String {
    let answer = Answer {
        verdict: Verdict::Error,
        error: Some(said),
        out: out.map(shown),
        receipt_path: None,
        envelope: None,
    };
    serde_json::to_string(&answer).expect("an error serializes")
}

/// A receipt checked: whether it holds, and its verdict only when it does.
pub(super) fn verified(checked: &Checked) -> String {
    serde_json::to_string(&checked.verified()).expect("a checked receipt serializes")
}

/// A key made at `path`, as `flot key init --json` names one.
pub(super) fn key(path: &Path, public_key: &str) -> String {
    serde_json::json!({ "path": shown(path), "public_key": public_key }).to_string()
}

/// The policy's allow entry, as the TOML printed without `--json` holds it.
pub(super) fn allowed(entry: &Allowed) -> String {
    serde_json::json!({ "allow": [entry] }).to_string()
}
