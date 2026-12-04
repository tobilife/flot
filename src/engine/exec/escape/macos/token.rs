//! The token in the environment a process was started with, read with
//! sysctl, and the processes found by it.

use super::super::TOKEN_ENV;
use super::processes;

/// Every live process whose token starts with `prefix`, and whether it
/// leads its own process group.
pub(in crate::engine::exec) fn marked(prefix: &str) -> Vec<(libc::pid_t, bool)> {
    let mut area = Vec::new();
    processes()
        .into_iter()
        .filter(|process| !process.zombie)
        .filter(|process| {
            token_of(process.pid, &mut area).is_some_and(|token| token.starts_with(prefix))
        })
        .map(|process| (process.pid, process.pgid == process.pid))
        .collect()
}

/// The largest block of arguments and environment a process can have.
fn argument_space() -> Option<usize> {
    let mut name = [libc::CTL_KERN, libc::KERN_ARGMAX];
    let mut space: libc::c_int = 0;
    let mut size = std::mem::size_of::<libc::c_int>();
    // SAFETY: the kernel writes at most `size` bytes into `space`.
    let rc = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            2,
            (&raw mut space).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc == 0 {
        usize::try_from(space).ok()
    } else {
        None
    }
}

/// The token in the environment `pid` was started with, if it kept one.
/// KERN_PROCARGS2 gives the process's argument count, then the path it
/// was started from, padded with NULs, then each argument and each
/// environment entry, NUL terminated; the kernel gives it only for a
/// process of flot's own user. `area` is sized once to hold the largest
/// such block, and reused from one process to the next.
pub(super) fn token_of(pid: libc::pid_t, area: &mut Vec<u8>) -> Option<String> {
    if area.is_empty() {
        area.resize(argument_space()?, 0);
    }
    let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size = area.len();
    // SAFETY: the kernel writes at most `size` bytes into `area`, and
    // sets `size` to how many it wrote.
    let rc = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            3,
            area.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return None;
    }
    let (count, strings) = area.get(..size)?.split_first_chunk::<4>()?;
    let count = usize::try_from(i32::from_ne_bytes(*count)).ok()?;
    let mut strings = strings.split(|byte| *byte == 0);
    strings.next()?;
    let prefix = format!("{TOKEN_ENV}=");
    strings
        .skip_while(|string| string.is_empty())
        .skip(count)
        .take_while(|string| !string.is_empty())
        .find_map(|entry| {
            entry
                .strip_prefix(prefix.as_bytes())
                .map(|value| String::from_utf8_lossy(value).into_owned())
        })
}
