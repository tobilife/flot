//! `flot guard --replay`: the tool calls in Claude Code transcripts,
//! judged as the hook would judge them now.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use serde::Serialize;

use crate::service::{answer, judge, Call, Workspace};

use super::hook::{tool_call, unpanicked, GUARDED_TOOLS};
use super::render::print_json;
use super::terminal_safe;

/// One tool call the hook would have refused, read back from a transcript.
#[derive(Serialize)]
struct Replayed {
    transcript: String,
    at: String,
    tool: String,
    cwd: String,
    reasons: Vec<String>,
}

#[derive(Serialize, Default)]
struct Replay {
    transcripts: usize,
    /// Calls to the tools the hook sees.
    calls: usize,
    /// Of those, calls where a flow was found.
    in_a_flow: usize,
    /// Calls whose working directory is gone, so they were not judged.
    unjudged: usize,
    refused: Vec<Replayed>,
}

/// Judge every edit, shell command and other call naming a path in Claude
/// Code transcripts (JSONL files, or directories holding them; by default
/// `~/.claude/projects`) as the hook would today, against the flows as they
/// are now. Exits 2 when no file there is a transcript, or no call in them
/// could be judged: a replay that judged nothing shows nothing.
pub(super) fn replay_transcripts(paths: &[PathBuf], json: bool) -> Result<ExitCode> {
    let roots: Vec<PathBuf> = if paths.is_empty() {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .context("no home directory to find ~/.claude/projects in; name the transcripts")?;
        vec![PathBuf::from(home).join(".claude").join("projects")]
    } else {
        paths.to_vec()
    };
    let mut files = Vec::new();
    for root in &roots {
        transcripts_in(root, &mut files)
            .with_context(|| format!("cannot read {}", root.display()))?;
    }
    files.sort();
    let mut replay = Replay::default();
    let mut seen = std::collections::HashSet::new();
    for file in &files {
        let text =
            std::fs::read(file).with_context(|| format!("cannot read {}", file.display()))?;
        let entries: Vec<serde_json::Value> = text
            .split(|&byte| byte == b'\n')
            .filter_map(|line| serde_json::from_slice(line).ok())
            .collect();
        // Every message of a Claude Code session, and most other records,
        // name the session; a file with none is not a transcript.
        if !entries
            .iter()
            .any(|entry| entry["type"].is_string() && entry["sessionId"].is_string())
        {
            continue;
        }
        replay.transcripts += 1;
        for entry in entries {
            if entry["type"] != "assistant" {
                continue;
            }
            let Some(content) = entry["message"]["content"].as_array() else {
                continue;
            };
            for item in content {
                let tool = item["name"].as_str().unwrap_or_default();
                if item["type"] != "tool_use" {
                    continue;
                }
                // Another tool counts when it names a path it may change.
                // One that only reads counts when what it reads is a
                // secret, which is all it is judged for.
                let cwd = entry["cwd"].as_str().unwrap_or_default();
                let base = PathBuf::from(cwd);
                let call = tool_call(&base, tool, &item["input"]);
                let reads = call
                    .as_ref()
                    .is_ok_and(|call| call.is_empty() && !call.named.is_empty());
                if !GUARDED_TOOLS.contains(&tool)
                    && call.as_ref().map_or(true, Call::is_empty)
                    && !reads
                {
                    continue;
                }
                // A call is written again when its message is.
                if let Some(id) = item["id"].as_str() {
                    if !seen.insert(id.to_string()) {
                        continue;
                    }
                }
                if cwd.is_empty() || !base.is_dir() {
                    if !reads {
                        replay.calls += 1;
                        replay.unjudged += 1;
                    }
                    continue;
                }
                let workspace = Workspace::locate(&base, None)?;
                // As the hook does, a call that cannot be judged is refused
                // where a flow is.
                let judged = unpanicked(|| judge(&workspace, true, call?));
                let answer = answer(&workspace, &[&base], judged);
                let in_a_flow = !answer.flows.is_empty();
                let reasons = answer.reasons;
                if reads && reasons.is_empty() {
                    continue;
                }
                replay.calls += 1;
                if in_a_flow {
                    replay.in_a_flow += 1;
                }
                if !reasons.is_empty() {
                    replay.refused.push(Replayed {
                        transcript: file.display().to_string(),
                        at: entry["timestamp"].as_str().unwrap_or_default().to_string(),
                        tool: tool.to_string(),
                        cwd: cwd.to_string(),
                        reasons,
                    });
                }
            }
        }
    }
    let judged = replay.calls - replay.unjudged;
    if json {
        print_json(&replay)?;
    } else if replay.transcripts == 0 {
        let roots: Vec<String> = roots
            .iter()
            .map(|root| root.display().to_string())
            .collect();
        say!(
            "no Claude Code transcript in {}, so nothing was judged; name the transcripts, or the directories that hold them",
            roots.join(", ")
        );
    } else {
        for found in &replay.refused {
            say!(
                "refused  {}  {}  {}: {}",
                found.at,
                found.tool,
                found.cwd,
                found.reasons.join("; ")
            );
        }
        say!(
            "{} transcripts, {} edits and commands: {} where a flow is, {} refused, {} not judged because their directory is gone",
            replay.transcripts,
            replay.calls,
            replay.in_a_flow,
            replay.refused.len(),
            replay.unjudged
        );
        if judged == 0 {
            say!("no call was judged, so this shows nothing of what the guard would refuse");
        }
    }
    Ok(if judged == 0 {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    })
}

/// The files at `path` that may be transcripts: the file itself, or the
/// `.jsonl` files beneath it.
fn transcripts_in(path: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    if !path.is_dir() {
        std::fs::metadata(path)?;
        files.push(path.to_path_buf());
        return Ok(());
    }
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            transcripts_in(&path, files)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "jsonl")
        {
            files.push(path);
        }
    }
    Ok(())
}
