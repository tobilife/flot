//! Tests of finding escaped processes on Linux: the token a process was
//! started with, and what a pass waits for.

use std::collections::{BTreeMap, BTreeSet};
use std::process::{Child, Command};

use super::super::Running;
use super::*;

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
    let deadline = Instant::now() + Duration::from_secs(5);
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
    let charged: Vec<(u32, bool)> = state.running[&0]
        .escaped
        .iter()
        .map(|(&pid, &traced)| (pid, traced))
        .collect();
    assert_eq!(charged, [(pid as u32, false)]);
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

#[test]
fn the_flags_tell_a_process_past_the_start_of_its_exit() {
    let stat = |flags: u32| format!("7 (a b) c) R 1 7 7 0 -1 {flags} 0 0 0");
    let running = read_stat(7, &stat(0x0040_0000)).unwrap();
    assert!(!running.exiting && !running.zombie);
    assert_eq!((running.ppid, running.pgid), (1, 7));
    assert!(read_stat(7, &stat(0x0040_0004)).unwrap().exiting);
}

/// A large process ending below flot stays a while with its environment
/// gone (some 50 ms for 3 GB measured), and is no escapee for it: it was
/// charged to every command running, as one that dropped its environment.
#[test]
fn an_adopted_process_ending_is_waited_for_not_charged() {
    // No process has this pid, which is above any Linux gives.
    let pid = 99_999_999;
    let me = std::process::id() as libc::pid_t;
    let ending = Process {
        pid,
        ppid: me,
        pgid: 99_999_998,
        zombie: false,
        exiting: true,
    };
    let mut state = State {
        running: BTreeMap::new(),
        stopped: BTreeSet::new(),
        unread: BTreeMap::from([(pid, Instant::now() - UNREAD)]),
    };
    state.running.insert(
        0,
        Running {
            group: 0,
            token: "1-0".into(),
            ended: false,
            escaped: BTreeMap::new(),
        },
    );
    assert!(
        look(&mut state, &[ending], None, me, 1, 0),
        "it is waited for"
    );
    assert!(state.running[&0].escaped.is_empty(), "charged to none");
}

/// With nothing below it, a pass has nothing to wait for.
#[test]
fn a_pass_with_nothing_below_waits_for_nothing() {
    let mut state = State {
        running: BTreeMap::new(),
        stopped: BTreeSet::new(),
        unread: BTreeMap::new(),
    };
    // No process has this parent or group.
    assert!(!pass(&mut state, 99_999_999, -1, -1));
    assert!(!look(&mut state, &[], None, 99_999_999, -1, -1));
}
