//! Tests of the lifeline itself: what it stops once flot is gone, and
//! what it leaves.

use std::io::{BufRead, BufReader, Cursor};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use super::super::escape::{marked, TOKEN_ENV};
use super::serve::{group_of, keep};

/// The pid of a flot no process has: above the largest pid Linux or
/// macOS gives, so no other test's token starts with it.
const FLOT: u32 = 99_999_999;

/// Another such pid, for a test whose lifeline sweeps as these run at once:
/// its sweep must not reach what another test holds under [`FLOT`].
const ANOTHER_FLOT: u32 = 99_999_998;

/// `sleep 30` leading a process group of its own, below a shell that
/// waits for it and exits as it did. The shell stays in this process's
/// group, where the sweeps of other tests look past it and what it
/// starts, as they would past flot's own children. Its pid is printed
/// once it leads its group.
struct Leader {
    shell: Child,
    pid: libc::pid_t,
}

impl Leader {
    fn start(token: Option<String>) -> Leader {
        let setsid = if cfg!(target_os = "macos") {
            "/usr/bin/perl -MPOSIX -e 'setsid(); exec @ARGV'"
        } else {
            "setsid"
        };
        // The leader alone carries the token, which the shell has not.
        let token = token.map_or(String::new(), |token| format!("{TOKEN_ENV}={token} "));
        let mut shell = Command::new("sh")
            .args([
                "-c",
                &format!("{token}{setsid} sh -c 'echo $$; exec sleep 30' & wait $!"),
            ])
            .env_remove(TOKEN_ENV)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(shell.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let pid = line.trim().parse().unwrap();
        Leader { shell, pid }
    }

    /// Whether it was stopped with SIGKILL.
    fn killed(&mut self) -> bool {
        self.shell.wait().unwrap().code() == Some(128 + libc::SIGKILL)
    }

    fn running(&mut self) -> bool {
        matches!(self.shell.try_wait(), Ok(None))
    }
}

impl Drop for Leader {
    fn drop(&mut self) {
        if self.running() {
            // SAFETY: a plain system call. The shell still waits for the
            // leader, so its pid names it.
            unsafe {
                libc::kill(self.pid, libc::SIGKILL);
            }
            let _ = self.shell.wait();
        }
    }
}

#[test]
fn a_group_still_held_when_flot_is_gone_is_stopped() {
    let mut held = Leader::start(None);
    let mut released = Leader::start(None);
    keep(
        Cursor::new(format!(
            "+{}\n+{}\n-{}\n",
            held.pid, released.pid, released.pid
        )),
        ANOTHER_FLOT,
    );
    assert!(held.killed());
    assert!(released.running(), "a released group was stopped");
}

#[test]
fn a_flot_that_ends_on_purpose_leaves_its_tokens_alone() {
    let ours = format!("{FLOT}-");
    let mut tokened = Leader::start(Some(format!("{FLOT}-3")));
    let mut other = Leader::start(Some(format!("{FLOT}0-3")));
    // The environment reads empty until `execve` has set it up.
    let deadline = Instant::now() + Duration::from_secs(5);
    while !marked(&ours).contains(&(tokened.pid, true)) {
        assert!(Instant::now() < deadline, "its token was never read");
        std::thread::sleep(Duration::from_millis(5));
    }

    keep(Cursor::new(".\n"), FLOT);
    assert!(tokened.running(), "flot ended on purpose, yet was swept");

    // Gone without a word, flot leaves a process that carries its token:
    // that is stopped, and one of another flot is not.
    keep(Cursor::new(""), FLOT);
    assert!(tokened.killed());
    assert!(other.running(), "another flot's process was stopped");
}

#[test]
fn a_group_is_named_by_a_pid_above_one_alone() {
    assert_eq!(group_of(b"4242"), Some(4242));
    for text in [
        &b""[..],
        b"0",
        b"1",
        b"-5",
        b"+5",
        b" 12",
        b"12a",
        b"99999999999",
    ] {
        assert_eq!(group_of(text), None, "{}", String::from_utf8_lossy(text));
    }
}
