//! Tests of finding escaped processes on Linux: the token a process was
//! started with, and what a pass waits for.

use std::collections::{BTreeMap, BTreeSet};
use std::process::{Child, Command};

use super::super::Running;
use super::*;

/// Processes a test started, each with its parent, stopped when the test
/// ends however it ends: one a failing test left running would be an
/// orphan of whatever ran the tests, as a flot running them in a step,
/// which would charge it to that step. One no longer below its parent has
/// ended, and its pid may be another's.
struct Started(Vec<(libc::pid_t, libc::pid_t)>);

impl Drop for Started {
    fn drop(&mut self) {
        let processes = processes();
        for &(pid, parent) in &self.0 {
            let held = processes
                .iter()
                .any(|process| process.pid == pid && process.ppid == parent && !process.zombie);
            if held {
                // SAFETY: a plain system call on a live child of `parent`,
                // which has not reaped it.
                unsafe {
                    libc::kill(pid, libc::SIGKILL);
                }
            }
        }
    }
}

fn comm(pid: libc::pid_t) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default()
}

#[test]
fn an_empty_environment_is_unread_not_tokenless() {
    let sleep = || {
        let mut command = Command::new("/bin/sleep");
        command.arg("5").env_clear();
        command
    };
    let mut marked = sleep().env(TOKEN_ENV, "1-2").spawn().unwrap();
    let mut other = sleep().env("A", "1").spawn().unwrap();
    let mut empty = sleep().spawn().unwrap();
    let me = std::process::id() as libc::pid_t;
    let _started = Started(
        [&marked, &other, &empty]
            .map(|child| (child.id() as libc::pid_t, me))
            .to_vec(),
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    // Until `execve` has replaced its memory, a child started by vfork
    // reads as having this process's environment, and spawn can return
    // before then. Once it has its new name, it is past that.
    for child in [&marked, &other, &empty] {
        while comm(child.id() as libc::pid_t).trim() != "sleep" {
            assert!(Instant::now() < deadline, "sleep never started");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    let mark = |child: &Child| loop {
        let mark = mark_of(child.id() as libc::pid_t);
        if mark != Mark::Unread || Instant::now() >= deadline {
            break mark;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(mark(&marked), Mark::Token("1-2".into()));
    assert_eq!(mark(&other), Mark::Tokenless);
    assert_eq!(mark_of(empty.id() as libc::pid_t), Mark::Unread);
    for child in [&mut marked, &mut other, &mut empty] {
        let _ = child.kill();
        let _ = child.wait();
    }
}

#[test]
fn an_orphan_whose_environment_reads_empty_is_looked_at_again_first() {
    // A shell stands in for flot, so that no other test's process is
    // its child; what it starts drops its environment. Both stay in
    // this process's group, where the sweeps of other tests look past
    // them, and this pass is told of no group of flot's own.
    let mut parent = Command::new("/bin/sh")
        .args(["-c", "env -i /bin/sleep 5 & wait"])
        .spawn()
        .unwrap();
    let me = parent.id() as libc::pid_t;
    let deadline = Instant::now() + Duration::from_secs(5);
    let pid = loop {
        let found = processes()
            .into_iter()
            .find(|process| process.ppid == me && comm(process.pid).trim() == "sleep");
        if let Some(process) = found {
            break process.pid;
        }
        assert!(Instant::now() < deadline, "sleep never started");
        std::thread::sleep(Duration::from_millis(5));
    };
    let _started = Started(vec![(pid, me), (me, std::process::id() as libc::pid_t)]);
    let own_group = 0;
    let mut state = State {
        running: BTreeMap::new(),
        stopped: BTreeSet::new(),
        unread: BTreeMap::new(),
    };
    state.running.insert(
        0,
        Running {
            group: 0,
            token: "1-0".into(),
            ended: true,
            escaped: BTreeMap::new(),
        },
    );
    assert!(pass(&mut state, me, own_group, 0), "it is waited for");
    assert!(state.running[&0].escaped.is_empty(), "charged at once");
    assert!(state.unread.contains_key(&pid));
    assert_eq!(comm(pid).trim(), "sleep", "stopped at once");
    // Still empty once the wait is over: it has no environment.
    state.unread.insert(pid, Instant::now() - UNREAD);
    pass(&mut state, me, own_group, 0);
    let charged: Vec<(u32, bool, &str)> = state.running[&0]
        .escaped
        .iter()
        .map(|(&pid, (traced, name))| (pid, *traced, name.as_str()))
        .collect();
    assert_eq!(charged, [(pid as u32, false, "sleep")]);
    assert!(!state.unread.contains_key(&pid));
    assert!(parent.wait().is_ok());
}

#[test]
fn an_orphan_of_a_command_this_flot_swept_is_stopped_and_charged_to_no_other() {
    // As above, a shell stands in for flot. What it starts carries the
    // token of a command of this process no longer running.
    let token = format!("{}-{}", std::process::id(), u64::MAX);
    let mut parent = Command::new("/bin/sh")
        .args(["-c", "/bin/sleep 5 & wait"])
        .env(TOKEN_ENV, &token)
        .spawn()
        .unwrap();
    let me = parent.id() as libc::pid_t;
    let deadline = Instant::now() + Duration::from_secs(5);
    let pid = loop {
        let found = processes()
            .into_iter()
            .find(|process| process.ppid == me && comm(process.pid).trim() == "sleep");
        if let Some(process) = found {
            break process.pid;
        }
        assert!(Instant::now() < deadline, "sleep never started");
        std::thread::sleep(Duration::from_millis(5));
    };
    let _started = Started(vec![(pid, me), (me, std::process::id() as libc::pid_t)]);
    let mut state = State {
        running: BTreeMap::new(),
        stopped: BTreeSet::new(),
        unread: BTreeMap::new(),
    };
    let other = Running {
        group: 0,
        token: "1-0".into(),
        ended: false,
        escaped: BTreeMap::new(),
    };
    state.running.insert(0, other);
    while mark_of(pid) == Mark::Unread {
        assert!(Instant::now() < deadline, "its environment was never read");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(pass(&mut state, me, 0, 0), "it is stopped");
    assert!(state.running[&0].escaped.is_empty(), "charged to another");
    assert!(parent.wait().is_ok());
}

/// A git the tests run starts no maintenance, which would detach and be
/// adopted by this process, then charged to every command running here
/// (#122, #141): `.cargo/config.toml` has each repository a test makes,
/// bare or not, turn it off in its own configuration, which the
/// receive-pack of a push to it reads too, past the user's and the
/// system's that the tests' gits shut out.
#[test]
fn the_tests_gits_start_no_maintenance() {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(dir.path())
            .env("GIT_CONFIG_GLOBAL", dir.path().join("no-global-gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap()
    };
    assert!(git(&["init", "-q", "work"]).status.success());
    assert!(git(&["init", "-q", "--bare", "remote"]).status.success());
    for repository in ["work", "remote"] {
        let auto = git(&["-C", repository, "config", "--local", "maintenance.auto"]);
        let auto = String::from_utf8_lossy(&auto.stdout);
        assert_eq!(auto, "false\n", "{repository}");
    }
}

/// One past the start of its exit is taken as one that has exited.
#[test]
fn a_process_past_the_start_of_its_exit_is_taken_as_exited() {
    let stat = |state: &str, flags: u32| format!("7 (a b) c) {state} 1 9 9 0 -1 {flags} 0 0 0");
    let running = read_stat(7, &stat("R", 0x0040_0000)).unwrap();
    assert!(!running.zombie);
    assert_eq!((running.pid, running.ppid, running.pgid), (7, 1, 9));
    assert!(read_stat(7, &stat("R", 0x0040_0004)).unwrap().zombie);
    assert!(read_stat(7, &stat("Z", 0x0040_0000)).unwrap().zombie);
    assert!(read_stat(7, "7 (a) R 1 9").is_none());
}
