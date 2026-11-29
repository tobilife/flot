use super::*;

const GIB: u64 = 1 << 30;

#[test]
fn as_many_mutants_are_tested_at_once_as_fit_in_the_memory_free() {
    // 16 GB with 20 cores: 5 at 3 GiB, 15 GiB of 16.
    assert_eq!(jobs(20, Some(16 * GIB), MEMORY), 5);
    // The cores bound it too, and one runs whatever is free.
    assert_eq!(jobs(4, Some(16 * GIB), MEMORY), 4);
    assert_eq!(jobs(4, Some(GIB), MEMORY), 1);
    assert_eq!(jobs(4, None, MEMORY), 1);
    assert_eq!(jobs(0, Some(16 * GIB), MEMORY), 1);
    // However many cores and however much memory, no more than eight.
    assert_eq!(jobs(64, Some(u64::MAX), 1), MOST_JOBS);
    assert_eq!(jobs(20, Some(27 * GIB), MEMORY), 8);
    assert_eq!(jobs(8, Some(64 * GIB), MEMORY), 8);
    assert_eq!(jobs(7, Some(64 * GIB), MEMORY), 7);
}

#[test]
fn the_mutants_tested_at_once_never_hold_more_than_is_free() {
    for cores in 1..=32 {
        for free in [
            3 * GIB,
            6 * GIB - 1,
            6 * GIB,
            8 * GIB,
            15 * GIB,
            16 * GIB,
            64 * GIB,
        ] {
            for memory in [GIB, 2 * GIB, MEMORY, 4 * GIB] {
                let jobs = jobs(cores, Some(free), memory);
                // One runs even where one does not fit.
                assert!(
                    jobs as u64 * memory <= free.max(memory),
                    "{cores} cores, {free} free, {memory} each: {jobs}"
                );
                assert!(jobs <= cores.min(MOST_JOBS));
                assert!(jobs == cores.min(MOST_JOBS) || (jobs as u64 + 1) * memory > free);
            }
        }
    }
}

#[test]
fn a_process_holds_3_gib_unless_told_how_many_mib() {
    assert_eq!(memory(None).unwrap(), 3 * GIB);
    assert_eq!(memory(Some(" 512 ")).unwrap(), 512 << 20);
    for refused in ["0", "lots", "-1", "", "18446744073709551615"] {
        assert!(memory(Some(refused)).is_err(), "{refused}");
    }
}

#[test]
fn the_memory_free_is_what_the_system_has_less_what_a_group_leaves() {
    let meminfo = "MemTotal:       32000000 kB\nMemFree:  1000 kB\nMemAvailable:   16000000 kB\n";
    assert_eq!(mem_available(meminfo), Some(16_000_000 * 1024));
    assert_eq!(mem_available("MemTotal: 1 kB\n"), None);
    assert_eq!(mem_available("MemAvailable: many\n"), None);
    assert_eq!(headroom("8589934592\n", "1073741824\n"), Some(7 * GIB));
    assert_eq!(headroom("max\n", "1073741824\n"), None);
    assert_eq!(headroom("1024", "4096"), Some(0));
}

/// A system mounted under one directory: `meminfo`, the control group the
/// process is in, and each group's files.
fn system(meminfo: &str, group: &str, groups: &[(&str, &str, &str)]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("proc/meminfo", meminfo);
    write("proc/self/cgroup", group);
    for (dir, file, text) in groups {
        write(&format!("cgroup/{dir}/{file}"), text);
    }
    root
}

#[test]
fn the_memory_free_is_the_least_any_group_above_leaves() {
    let meminfo = "MemTotal: 33554432 kB\nMemAvailable: 16777216 kB\n";
    let free = |group: &str, groups: &[(&str, &str, &str)]| {
        let root = system(meminfo, group, groups);
        available_in(&root.path().join("proc"), &root.path().join("cgroup"))
    };
    // No group: what the system has.
    assert_eq!(free("", &[]), Some(16 * GIB));
    assert_eq!(free("12:pids:/user.slice\n", &[]), Some(16 * GIB));
    let gate = "0::/user.slice/gate.service\n";
    // A unit held to 8 GiB using 1 of them leaves 7; `max` holds nothing.
    let unit = |high: &'static str| {
        [
            ("user.slice/gate.service", "memory.current", "1073741824\n"),
            ("user.slice/gate.service", "memory.high", high),
            ("user.slice/gate.service", "memory.max", "max\n"),
        ]
    };
    assert_eq!(free(gate, &unit("8589934592\n")), Some(7 * GIB));
    assert_eq!(free(gate, &unit("max\n")), Some(16 * GIB));
    // A slice above it that leaves less, and the root's own files.
    let mut held = unit("8589934592\n").to_vec();
    held.extend([
        ("user.slice", "memory.current", "3221225472\n"),
        ("user.slice", "memory.max", "5368709120\n"),
        ("", "memory.current", "1\n"),
        ("", "memory.max", "2147483649\n"),
    ]);
    assert_eq!(free(gate, &held), Some(2 * GIB));
    held.pop();
    assert_eq!(free(gate, &held), Some(2 * GIB));
    // A group without memory.current holds nothing.
    assert_eq!(
        free(gate, &[("user.slice/gate.service", "memory.high", "1\n")]),
        Some(16 * GIB)
    );
    // Without meminfo nothing is known, as off Linux.
    let root = system(meminfo, gate, &[]);
    assert_eq!(
        available_in(&root.path().join("none"), &root.path().join("cgroup")),
        None
    );
}

#[cfg(target_os = "linux")]
#[test]
fn the_memory_free_here_is_read_from_proc_and_sys() {
    // What is free changes while other tests run; what there is does not.
    let meminfo = std::fs::read_to_string("/proc/meminfo").unwrap();
    let total: u64 = meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))
        .and_then(|kib| kib.trim().strip_suffix("kB")?.trim().parse().ok())
        .unwrap();
    let free = available().unwrap();
    assert!(free > 1 && free <= total * 1024, "{free} of {total} KiB");
}
