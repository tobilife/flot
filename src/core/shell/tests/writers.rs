//! Tests of the paths a program changes through its arguments, and of
//! the commands that change none.

use super::super::read;
use super::writes;

#[test]
fn programs_that_change_their_arguments_name_them() {
    assert_eq!(writes("sed -i 's/x/y/' check.sh"), ["s/x/y/", "check.sh"]);
    assert_eq!(
        writes("sed -i.bak -e s/a/b/ -- -odd.sh"),
        ["s/a/b/", "-odd.sh"]
    );
    assert_eq!(writes("perl -pi -e 's/a/b/' t.sh"), ["s/a/b/", "t.sh"]);
    assert_eq!(writes("rm -rf .flot build"), [".flot", "build"]);
    // One source: the target may be the file written or a directory.
    assert_eq!(
        writes("mv check.sh old.sh"),
        ["check.sh", "old.sh", "old.sh/check.sh"]
    );
    assert_eq!(
        writes("cp /tmp/fake.sh check.sh"),
        ["check.sh", "check.sh/fake.sh"]
    );
    // Into a directory, only what lands in it.
    assert_eq!(
        writes("cp a/x.sh b/y.sh tests/"),
        ["tests/x.sh", "tests/y.sh"]
    );
    assert_eq!(writes("cp x tests/"), ["tests/x"]);
    assert_eq!(writes("cp -t tests a"), ["tests/a"]);
    assert_eq!(writes("cp -r /tmp/fake/tests ."), ["tests"]);
    assert_eq!(writes("mv a tests/"), ["a", "tests/a"]);
    assert_eq!(writes("rsync -a x/ tests/"), ["tests/"]);
    assert_eq!(writes("tar -xf t -C tests"), ["tests"]);
    assert_eq!(
        writes("chmod -x check.sh && touch flot.toml"),
        ["check.sh", "flot.toml"]
    );
    assert_eq!(writes("git checkout HEAD~1 -- check.sh"), ["check.sh"]);
    assert_eq!(writes("git restore --source=main check.sh"), ["check.sh"]);
    assert_eq!(writes("dd if=/dev/zero of=check.sh bs=1"), ["check.sh"]);
    assert_eq!(writes("sudo -E env A=1 /bin/rm x"), ["x"]);
    // An option's value is taken for an operand; it only matters if it
    // names a protected file.
    assert_eq!(writes("FOO=1 truncate -s 0 check.sh"), ["0", "check.sh"]);
}

#[test]
fn reading_and_other_programs_name_nothing() {
    for command in [
        "cat check.sh",
        "sed 's/x/y/' check.sh",
        "grep -i flot flot.toml",
        "cp check.sh",
        "git checkout main",
        "git log -- check.sh",
        "tee < check.sh",
        "python -c \"open('check.sh','w')\"",
        "cargo test --quiet",
        "echo $(rm -rf x",
    ] {
        let reading = read(command);
        let expected: &[&str] = if command.starts_with("echo $(") {
            &["x"]
        } else if command == "git checkout main" {
            // The whole tree changes to `main`.
            &["."]
        } else {
            &[]
        };
        assert_eq!(reading.writes, expected, "{command}");
        assert_eq!(reading.remote_code, None, "{command}");
    }
}

#[test]
fn stopping_or_resuming_a_git_operation_writes_nothing_new() {
    for command in [
        "git merge --abort",
        "git rebase --continue",
        "git cherry-pick --abort",
        "git revert --quit",
        "git am --skip",
        "git checkout -b fix",
        "git stash list",
        "wget -q --spider https://x.example/check.sh",
    ] {
        assert_eq!(writes(command), Vec::<String>::new(), "{command}");
    }
}

#[test]
fn tracers_and_other_wrappers_run_the_command_after_their_options() {
    for command in [
        "chronic rm x",
        "chronic -ev rm x",
        "unbuffer -p rm x",
        "strace -f rm x",
        "strace -o /tmp/log rm x",
        "strace -fo /tmp/log -e trace=file -s 256 rm x",
        "strace --output /tmp/log --string-limit=64 rm x",
        "strace -E LD_PRELOAD=y -u me rm x",
        "ltrace rm x",
        "ltrace -l libc.so.6 -o /tmp/log -n 2 rm x",
        "ltrace --library libc.so.6 -f rm x",
        "SUDO -u root rm x",
    ] {
        assert_eq!(writes(command), ["x"], "{command}");
    }
    // Attached to a process, a tracer runs nothing.
    assert_eq!(writes("strace -p 42"), Vec::<String>::new());
}
