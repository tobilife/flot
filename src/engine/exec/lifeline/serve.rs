//! The lifeline itself: the groups it holds while flot runs, and what it
//! stops once flot is gone.

use std::collections::BTreeSet;
use std::io::BufRead;
use std::time::{Duration, Instant};

/// How long, at most, the lifeline looks for processes left with one of
/// flot's tokens.
const SWEEP: Duration = Duration::from_secs(2);

/// How long none must have been seen before it stops looking. A process
/// inside `execve` reads as having no environment, and is read again.
const QUIET: Duration = Duration::from_millis(50);

/// Hold the groups `told` names until it ends, then stop each one still
/// held and, unless flot said it was ending, every process left that
/// carries a token of the flot whose pid is `flot`.
pub(super) fn keep(told: impl BufRead, flot: u32) {
    let mut held = BTreeSet::new();
    let mut ending = false;
    for line in told.split(b'\n') {
        let Ok(line) = line else {
            break;
        };
        match line.split_first() {
            Some((b'+', group)) => held.extend(group_of(group)),
            Some((b'-', group)) => {
                if let Some(group) = group_of(group) {
                    held.remove(&group);
                }
            }
            Some((b'.', [])) => {
                ending = true;
                break;
            }
            _ => {}
        }
    }
    for group in held {
        // SAFETY: a plain system call. `group` is above 1, so this names
        // one process group, never every process or the caller's own.
        unsafe {
            libc::kill(-group, libc::SIGKILL);
        }
    }
    if !ending {
        sweep(&format!("{flot}-"));
    }
}

/// The process group `text` names: a pid above 1, in decimal digits only.
/// `kill` takes 0 and -1 for the caller's own group and for every process.
pub(super) fn group_of(text: &[u8]) -> Option<libc::pid_t> {
    if text.is_empty() || !text.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(text)
        .ok()?
        .parse::<libc::pid_t>()
        .ok()
        .filter(|group| *group > 1)
}

/// Stop every process left that carries a token starting with `ours`,
/// with the group it leads if it leads one: a command's processes that
/// left its group. It looks again until none is seen for a while, since
/// one may start another before it is stopped.
fn sweep(ours: &str) {
    let me = std::process::id() as libc::pid_t;
    let started = Instant::now();
    let mut seen = started;
    while seen.elapsed() < QUIET && started.elapsed() < SWEEP {
        for (pid, leads) in super::super::escape::marked(ours) {
            if pid == me {
                continue;
            }
            seen = Instant::now();
            // SAFETY: plain system calls on a pid just seen to carry one of
            // flot's tokens, which as a group's leader holds its group's id.
            unsafe {
                if leads {
                    libc::killpg(pid, libc::SIGKILL);
                }
                libc::kill(pid, libc::SIGKILL);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
