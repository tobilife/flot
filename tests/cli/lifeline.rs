//! A flot killed outright: what it ran does not outlive it.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::support::{flot_bin, Project};

/// Whether `pid` names a process that has not exited. One that exited and
/// waits to be reaped counts as gone: a flot running these tests as a
/// step adopts orphans, and reaps them only after a command.
fn running(pid: &str) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", pid])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&output.stdout);
    let stat = stat.trim();
    !stat.is_empty() && !stat.starts_with('Z')
}

#[test]
fn a_step_does_not_outlive_a_flot_killed_outright() {
    // The first step starts flot's lifeline, and leaves it running: on
    // Linux flot's look for processes that left their group passes over
    // it. The second leaves behind a process that ignores SIGTERM, and
    // names it once it runs.
    let project = Project::new(
        r#"
[flow]
name = "killed"

[[step]]
id = "first"
run = "true"

[[step]]
id = "long"
needs = ["first"]
run = """
(trap '' TERM; exec sleep 300) &
echo $! > sleep.tmp
mv sleep.tmp sleep.pid
wait
"""
"#,
    );
    let mut flot = Command::new(flot_bin())
        .arg("run")
        .current_dir(project.path())
        .env("FLOT_SIGNING_KEY", project.key_path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let file = project.path().join("sleep.pid");
    let deadline = Instant::now() + Duration::from_secs(60);
    while !file.exists() {
        assert!(Instant::now() < deadline, "the step never started");
        std::thread::sleep(Duration::from_millis(10));
    }
    let pid = std::fs::read_to_string(&file).unwrap().trim().to_owned();
    // flot tells its lifeline of the step as soon as it starts it, well
    // before the step has started a process and renamed a file.
    std::thread::sleep(Duration::from_millis(100));
    flot.kill().unwrap();
    flot.wait().unwrap();

    let deadline = Instant::now() + Duration::from_secs(3);
    while running(&pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let outlived = running(&pid);
    if outlived {
        let _ = Command::new("kill").args(["-KILL", &pid]).status();
    }
    assert!(!outlived, "the step's sleep outlived flot");
}

/// A lifeline that is gone does not take flot with it: flot runs on
/// without one. The lifeline names flot's pid in its environment.
#[cfg(target_os = "linux")]
#[test]
fn flot_runs_on_once_its_lifeline_is_gone() {
    let project = Project::new(
        r#"
[flow]
name = "lost"

[[step]]
id = "first"
run = "true"

[[step]]
id = "cut"
needs = ["first"]
run = """
for environ in /proc/[0-9]*/environ; do
  if tr '\\0' '\\n' 2>/dev/null < "$environ" | grep -qx "FLOT_LIFELINE=$PPID"; then
    pid=${environ#/proc/}
    kill -KILL "${pid%/environ}"
    touch cut
  fi
done
"""

[[step]]
id = "after"
needs = ["cut"]
run = "touch after"
"#,
    );
    project.flot(&["run"]).ok();
    assert!(project.path().join("cut").exists(), "no lifeline was found");
    assert!(project.path().join("after").exists());
}
