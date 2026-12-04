//! What stops the commands flot runs should flot itself be killed outright.
//!
//! Each command leads a process group of its own, so a signal to flot's
//! group (a terminal's Ctrl-C, `timeout -s KILL`) reaches flot alone.
//! SIGINT, SIGTERM and SIGHUP let flot stop its commands and record the
//! run; SIGKILL, or the OOM killer, ends flot at once, and every command it
//! ran would keep running with nothing left to stop it, a mutant's endless
//! test among them. `PR_SET_PDEATHSIG` would not do: it fires when the
//! thread that started a child exits, not the process, and reaches only
//! that child, not the group it leads.
//!
//! So the first command flot starts also starts a lifeline: flot's own
//! binary again, with [`LIFELINE_ENV`] naming flot's pid, in a process
//! group of its own, ignoring SIGINT, SIGTERM and SIGHUP. Its stdin is one
//! end of a socket pair whose other end only flot holds, so its input ends
//! once flot is gone, however flot went. A socket and not a pipe: writing
//! to one whose reader is gone raises no SIGPIPE, which flot leaves fatal
//! for its own output. flot tells it `+<group>` for each command it starts,
//! `-<group>` once that group is stopped, and `.` as it exits. Should its
//! input end without `.`, the lifeline stops each group it still holds,
//! then every process left that carries one of flot's command tokens,
//! which finds those a command's own tools moved into groups of their own
//! (cargo-mutants runs each `cargo test` so), and exits. Should it not
//! start, or stop listening, commands run without one.

mod serve;

use std::os::unix::net::UnixStream;
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Set in a lifeline's environment to the pid of the flot it watches.
pub const LIFELINE_ENV: &str = "FLOT_LIFELINE";

/// How long flot waits, as it exits, for its lifeline to go.
const PARTING: Duration = Duration::from_secs(1);

enum State {
    /// Only flot's binary can start itself again as a lifeline: a test
    /// harness started again would run its tests. It has not said it can.
    Unavailable,
    /// None started yet.
    Ready,
    Started(Lifeline),
    /// It could not start, it stopped listening, or flot is exiting:
    /// commands run without one.
    Off,
}

struct Lifeline {
    child: Child,
    socket: UnixStream,
}

static STATE: Mutex<State> = Mutex::new(State::Unavailable);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|poison| poison.into_inner())
}

/// Called by flot's binary before anything else. Started as a lifeline,
/// this process serves as one until flot is gone, and returns the code to
/// exit with; otherwise it is flot, and the commands it runs may start one.
pub fn serve_if_asked() -> Option<ExitCode> {
    let Some(flot) = std::env::var(LIFELINE_ENV)
        .ok()
        .and_then(|pid| pid.parse::<u32>().ok())
    else {
        *state() = State::Ready;
        return None;
    };
    for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        // SAFETY: ignoring a signal passes no memory.
        unsafe {
            libc::signal(signal, libc::SIG_IGN);
        }
    }
    serve::keep(std::io::stdin().lock(), flot);
    Some(ExitCode::SUCCESS)
}

/// Called by flot's binary as it exits: tell the lifeline flot ends on
/// purpose, and wait a moment for it to go. Gone before flot is, it is
/// never taken for a process left behind by a step that ran this flot.
pub fn close() {
    let State::Started(mut lifeline) = std::mem::replace(&mut *state(), State::Off) else {
        return;
    };
    if send(&lifeline.socket, b".\n").is_err() {
        let _ = lifeline.child.kill();
    }
    let deadline = Instant::now() + PARTING;
    while matches!(lifeline.child.try_wait(), Ok(None)) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A command's process group, held by the lifeline until this is dropped.
/// Drop it once the group is stopped and before its leader is reaped:
/// until then the leader's pid pins the group's id, which could otherwise
/// come to name a group the lifeline must not stop.
pub(super) struct Held(Option<u32>);

/// Have the lifeline hold `group`, which a command just started leads,
/// starting the lifeline first if none runs. Should flot be killed between
/// starting the command and this, the group keeps running: a window of
/// microseconds, or of the moment the lifeline takes to start.
pub(super) fn hold(group: u32) -> Held {
    Held(tell('+', group).then_some(group))
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(group) = self.0 {
            tell('-', group);
        }
    }
}

/// The lifeline's pid while one runs. It is flot's child in a process
/// group of its own, and no process a command left behind, which on Linux
/// flot would otherwise take it for.
#[cfg(target_os = "linux")]
pub(super) fn pid() -> Option<libc::pid_t> {
    match &*state() {
        State::Started(lifeline) => libc::pid_t::try_from(lifeline.child.id()).ok(),
        _ => None,
    }
}

/// Tell the lifeline `sign` and `group`. Returns whether it was told.
fn tell(sign: char, group: u32) -> bool {
    let mut state = state();
    if matches!(*state, State::Ready) {
        *state = start().map_or(State::Off, State::Started);
    }
    let State::Started(lifeline) = &mut *state else {
        return false;
    };
    if send(&lifeline.socket, format!("{sign}{group}\n").as_bytes()).is_ok() {
        return true;
    }
    // It no longer listens, and what it holds may be out of date: stop it
    // before its input ends, so it cannot act on that, and go on without.
    let _ = lifeline.child.kill();
    let _ = lifeline.child.wait();
    *state = State::Off;
    false
}

/// Start the lifeline: this binary again, in a process group of its own,
/// reading one end of a socket pair. std opens both ends close-on-exec,
/// so no command flot starts inherits flot's end.
fn start() -> Option<Lifeline> {
    use std::os::unix::process::CommandExt;
    let (socket, theirs) = UnixStream::pair().ok()?;
    #[cfg(target_os = "macos")]
    no_sigpipe(&socket).ok()?;
    let child = Command::new(std::env::current_exe().ok()?)
        .env(LIFELINE_ENV, std::process::id().to_string())
        .stdin(Stdio::from(std::os::fd::OwnedFd::from(theirs)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()?;
    Some(Lifeline { child, socket })
}

/// Write `line` whole. Should the lifeline be gone this fails, and raises
/// no SIGPIPE: std writes to a socket with `MSG_NOSIGNAL` on Linux, and on
/// macOS [`no_sigpipe`] has the socket say so.
fn send(mut socket: &UnixStream, line: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    socket.write_all(line)
}

/// Have writes to `socket` whose reader is gone fail without SIGPIPE:
/// macOS has no `MSG_NOSIGNAL`.
#[cfg(target_os = "macos")]
fn no_sigpipe(socket: &UnixStream) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let on: libc::c_int = 1;
    // SAFETY: the kernel reads one c_int from `on`.
    let rc = unsafe {
        libc::setsockopt(
            socket.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_NOSIGPIPE,
            (&raw const on).cast(),
            std::mem::size_of::<libc::c_int>() as libc::socklen_t,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests;
