//! Escaped processes on Linux, where flot is the child subreaper of
//! everything below it and reads each process from /proc.

use std::time::{Duration, Instant};

use super::{State, TOKEN_ENV};

/// Have flot adopt every process orphaned below it.
pub(super) fn watch_orphans() {
    // SAFETY: sets a flag of this process; no memory is passed. Should
    // it fail, orphans go to init as before and none is found.
    unsafe {
        libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0);
    }
}

struct Process {
    pid: libc::pid_t,
    ppid: libc::pid_t,
    pgid: libc::pid_t,
    zombie: bool,
    /// Past the start of its exit: it runs nothing of its own any more.
    /// A large one stays so a while, its environment no longer readable,
    /// as its memory is given back (some 50 ms for 3 GB measured).
    exiting: bool,
}

/// Every process, read from /proc: after the parenthesized command name
/// of /proc/<pid>/stat come its state, parent and process group.
fn processes() -> Vec<Process> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse::<libc::pid_t>().ok()?;
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            read_stat(pid, &stat)
        })
        .collect()
}

/// A process from its /proc/<pid>/stat: after the parenthesized command
/// name come its state, parent, process group, session, terminal, the
/// terminal's group and its flags.
fn read_stat(pid: libc::pid_t, stat: &str) -> Option<Process> {
    let after = &stat[stat.rfind(')')? + 1..];
    let mut fields = after.split_whitespace();
    let zombie = fields.next()? == "Z";
    let ppid = fields.next()?.parse().ok()?;
    let pgid = fields.next()?.parse().ok()?;
    let flags: u32 = fields.nth(3)?.parse().ok()?;
    Some(Process {
        pid,
        ppid,
        pgid,
        zombie,
        exiting: flags & libc::PF_EXITING as u32 != 0,
    })
}

/// How long an orphan whose environment reads empty is looked at again
/// before it counts as having none. It reads empty while the process is
/// inside `execve`, between dropping the old program and setting up the
/// new one's environment; that takes far less than this.
const UNREAD: Duration = Duration::from_millis(50);

/// What the environment a process was started with says of its command.
#[derive(Debug, PartialEq, Eq)]
enum Mark {
    Token(String),
    /// It has an environment, without a token in it.
    Tokenless,
    /// Its environment read empty, or could not be read.
    Unread,
}

fn mark_of(pid: libc::pid_t) -> Mark {
    let environ = match std::fs::read(format!("/proc/{pid}/environ")) {
        Ok(environ) if !environ.is_empty() => environ,
        _ => return Mark::Unread,
    };
    let prefix = format!("{TOKEN_ENV}=");
    environ
        .split(|byte| *byte == 0)
        .find_map(|entry| {
            entry
                .strip_prefix(prefix.as_bytes())
                .map(|value| Mark::Token(String::from_utf8_lossy(value).into_owned()))
        })
        .unwrap_or(Mark::Tokenless)
}

/// Every live process whose token starts with `prefix`, and whether it
/// leads its own process group.
pub(in crate::engine::exec) fn marked(prefix: &str) -> Vec<(libc::pid_t, bool)> {
    processes()
        .into_iter()
        .filter(|process| !process.zombie)
        .filter(|process| {
            matches!(mark_of(process.pid), Mark::Token(token) if token.starts_with(prefix))
        })
        .map(|process| (process.pid, process.pgid == process.pid))
        .collect()
}

/// Reap `process` if it has exited, else stop it. Only for a child of
/// flot not yet reaped, whose pid therefore names it and nothing else.
fn finish(process: &Process) {
    // SAFETY: plain system calls on a pid flot's own unreaped child holds.
    unsafe {
        if process.zombie {
            libc::waitpid(process.pid, std::ptr::null_mut(), libc::WNOHANG);
        } else {
            libc::kill(process.pid, libc::SIGKILL);
        }
    }
}

/// One look at flot's children. Returns whether anything is still to be
/// waited for.
pub(super) fn pass(
    state: &mut State,
    me: libc::pid_t,
    own_group: libc::pid_t,
    group: libc::pid_t,
) -> bool {
    let processes = processes();
    // Asked after the look, so a lifeline that started before it is known.
    let lifeline = super::super::lifeline::pid();
    look(state, &processes, lifeline, me, own_group, group)
}

/// A pass over `processes`, as read once.
fn look(
    state: &mut State,
    processes: &[Process],
    lifeline: Option<libc::pid_t>,
    me: libc::pid_t,
    own_group: libc::pid_t,
    group: libc::pid_t,
) -> bool {
    state
        .stopped
        .retain(|stopped| processes.iter().any(|process| process.pgid == *stopped));
    state.unread.retain(|pid, _| {
        processes
            .iter()
            .any(|process| process.pid == *pid && process.ppid == me && !process.zombie)
    });
    let mut busy = false;
    for process in processes {
        if Some(process.pid) == lifeline {
            continue;
        }
        let adopted = process.ppid == me;
        if process.pgid == group || state.stopped.contains(&process.pgid) {
            busy = true;
            if adopted {
                finish(process);
            }
            continue;
        }
        // flot's own children (git) share its group; a running
        // command's leader and its group are that command's to stop.
        if !adopted
            || process.pgid == own_group
            || state
                .running
                .values()
                .any(|running| running.group == process.pgid)
        {
            continue;
        }
        if process.zombie {
            // It ended on its own before anything could stop it.
            finish(process);
            continue;
        }
        if process.exiting {
            // It is ending, as one that ended: what it did is done. It is
            // reaped once it has.
            busy = true;
            continue;
        }
        let pid = process.pid as u32;
        let token = match mark_of(process.pid) {
            Mark::Token(token) => Some(token),
            Mark::Tokenless => None,
            Mark::Unread => {
                let since = *state.unread.entry(process.pid).or_insert_with(Instant::now);
                if since.elapsed() < UNREAD {
                    busy = true;
                    continue;
                }
                None
            }
        };
        state.unread.remove(&process.pid);
        let owner = token.as_deref().and_then(|token| {
            state
                .running
                .values_mut()
                .find(|running| running.token == token)
        });
        match owner {
            // Its command is still running, and will sweep it itself.
            Some(owner) if !owner.ended => continue,
            Some(owner) => {
                owner.escaped.insert(pid, true);
            }
            None if super::swept_here(token.as_deref()) => {}
            None => {
                for running in state.running.values_mut() {
                    running.escaped.entry(pid).or_insert(false);
                }
            }
        }
        busy = true;
        finish(process);
        if process.pgid == process.pid {
            // A group it leads is its own: stop all of it. The pid is
            // still held by the unreaped process, so it names that group.
            // SAFETY: a plain system call.
            unsafe {
                libc::killpg(process.pid, libc::SIGKILL);
            }
            state.stopped.insert(process.pid);
        }
    }
    busy
}

#[cfg(test)]
mod tests;
