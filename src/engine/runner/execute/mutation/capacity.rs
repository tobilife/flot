//! How much a mutation run may hold: the memory each of its processes may
//! hold, and how many mutants it tests at once so that many fit.

use std::path::Path;

use anyhow::{bail, Context, Result};

/// The memory each process of a mutation run may hold unless
/// `$FLOT_MUTANT_MEMORY_MB` says otherwise: a mutant that allocates without
/// end fails at it, not after filling the machine. Building and testing
/// flot holds under 1 GiB a process.
pub const MEMORY: u64 = 3 << 30;

/// The bytes each process may hold: `mib` MiB when given, else [`MEMORY`].
pub fn memory(mib: Option<&str>) -> Result<u64> {
    let Some(mib) = mib else {
        return Ok(MEMORY);
    };
    let mib: u64 = mib
        .trim()
        .parse()
        .with_context(|| format!("$FLOT_MUTANT_MEMORY_MB is `{mib}`, not a number of MiB"))?;
    if mib == 0 {
        bail!("$FLOT_MUTANT_MEMORY_MB is 0; a process needs some memory");
    }
    mib.checked_mul(1 << 20)
        .context("$FLOT_MUTANT_MEMORY_MB is past what a process can address")
}

/// The most mutants tested at once: each runs a cargo of its own, which
/// starts as many jobs as there are cores, so past it more cores only
/// overload the machine. cargo-mutants warns past it.
pub const MOST_JOBS: usize = 8;

/// How many mutants to test at once: one a core, but no more than
/// [`MOST_JOBS`] nor than fit in `available` bytes at `memory` each, and
/// one when the memory free is not known.
pub fn jobs(cores: usize, available: Option<u64>, memory: u64) -> usize {
    let fit = available.map_or(1, |available| available / memory);
    cores
        .min(MOST_JOBS)
        .min(usize::try_from(fit).unwrap_or(usize::MAX))
        .max(1)
}

/// The memory free to this process: what the system has available, less
/// than any limit of the control groups it is in leaves. Known on Linux,
/// which has `/proc` and `/sys/fs/cgroup`.
pub fn available() -> Option<u64> {
    available_in(Path::new("/proc"), Path::new("/sys/fs/cgroup"))
}

/// [`available`], with `proc` and `cgroups` where the system mounts them.
fn available_in(proc: &Path, cgroups: &Path) -> Option<u64> {
    let system = mem_available(&std::fs::read_to_string(proc.join("meminfo")).ok()?)?;
    let groups = std::fs::read_to_string(proc.join("self/cgroup")).unwrap_or_default();
    let Some(group) = groups.lines().find_map(|line| line.strip_prefix("0::")) else {
        return Some(system);
    };
    let mut dir = cgroups.join(group.trim_start_matches('/'));
    let mut free = system;
    // The group and each above it, up to the root.
    while dir.starts_with(cgroups) {
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        if let Some(current) = read("memory.current") {
            for limit in [read("memory.max"), read("memory.high")]
                .into_iter()
                .flatten()
            {
                free = free.min(headroom(&limit, &current).unwrap_or(free));
            }
        }
        if !dir.pop() {
            break;
        }
    }
    Some(free)
}

/// `MemAvailable` of `/proc/meminfo`, in bytes.
fn mem_available(meminfo: &str) -> Option<u64> {
    let line = meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))?;
    let kib: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
    kib.checked_mul(1024)
}

/// What a control group's `limit` leaves past its `current` use, in bytes;
/// `None` for a group without one.
fn headroom(limit: &str, current: &str) -> Option<u64> {
    let limit: u64 = limit.trim().parse().ok()?;
    let current: u64 = current.trim().parse().ok()?;
    Some(limit.saturating_sub(current))
}

#[cfg(test)]
mod tests;
