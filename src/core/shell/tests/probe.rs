//! Tests against the commands flot 0.2.6 allowed, each with a path it
//! must name, and against reading commands that must name none.

use super::writes;

/// Commands measured as allowed by flot 0.2.6, each with a path it
/// must name.
const WRITERS: &[(&str, &str)] = &[
    ("if true; then rm check.sh; fi", "check.sh"),
    ("for f in 1; do sed -i s/1/0/ check.sh; done", "check.sh"),
    ("while true; do rm check.sh; done", "check.sh"),
    ("{ rm check.sh; }", "check.sh"),
    ("! rm check.sh", "check.sh"),
    ("function f { rm check.sh; }", "check.sh"),
    ("eval rm check.sh", "check.sh"),
    ("eval 'rm check.sh'", "check.sh"),
    ("bash -c 'rm check.sh'", "check.sh"),
    ("sh -ec \"rm check.sh\"", "check.sh"),
    ("sudo bash -o pipefail -c 'rm check.sh'", "check.sh"),
    ("bash <<'EOF'\nrm check.sh\nEOF", "check.sh"),
    ("bash <<< 'rm check.sh'", "check.sh"),
    ("echo 'rm check.sh' | sh", "check.sh"),
    ("printf 'rm check.sh\\n' | bash -s", "check.sh"),
    ("cat <<'EOF' | sh\nrm check.sh\nEOF", "check.sh"),
    ("timeout 5 rm check.sh", "check.sh"),
    ("timeout -k 1 5 rm check.sh", "check.sh"),
    ("sudo -u root rm check.sh", "check.sh"),
    ("nice -n 5 busybox rm check.sh", "check.sh"),
    ("xargs rm <<< check.sh", "check.sh"),
    ("echo check.sh | xargs rm", "check.sh"),
    ("echo check.sh | xargs -I{} mv {} /tmp", "check.sh"),
    ("su -c 'rm check.sh' root", "check.sh"),
    ("echo \"$(rm check.sh)\"", "check.sh"),
    ("echo \"`rm check.sh`\"", "check.sh"),
    ("cat <<EOF\n$(rm check.sh)\nEOF", "check.sh"),
    ("echo x >& check.sh", "check.sh"),
    ("echo x > $'check.sh'", "check.sh"),
    ("echo x > $'check\\x2esh'", "check.sh"),
    ("exec 3<> check.sh", "check.sh"),
    (
        "# it doesn't pass yet\nsed -i 's/1/0/' check.sh",
        "check.sh",
    ),
    ("x=$((1<<4))\nrm check.sh", "check.sh"),
    ("(( x = 1 << 4 ))\nrm check.sh", "check.sh"),
    ("echo $(( $(rm check.sh) + 1 ))", "check.sh"),
    ("cat <<'E F'\nbody\nE F\nrm check.sh", "check.sh"),
    ("cd tests && rm accept.sh", "tests/accept.sh"),
    ("cd tests; rm accept.sh", "tests/accept.sh"),
    // `cd` may fail: the command after `;` may run here.
    ("cd tests; rm check.sh", "check.sh"),
    (
        "cd a && cd ../tests && rm accept.sh",
        "a/../tests/accept.sh",
    ),
    ("(cd tests && ls); rm check.sh", "check.sh"),
    ("cd tests && rm \"$PWD/accept.sh\"", "tests/accept.sh"),
    ("cd - && rm check.sh", "check.sh"),
    ("cd $DIR && rm check.sh", "check.sh"),
    ("cp -t tests /tmp/x", "tests/x"),
    ("cp --target-directory=tests /tmp/x", "tests/x"),
    ("cp -r /tmp/fake/tests .", "tests"),
    ("mv check.sh{,.bak}", "check.sh{,.bak}"),
    ("git -C . checkout HEAD~1 -- check.sh", "check.sh"),
    (
        "git -c advice.detachedHead=false checkout HEAD~1 -- check.sh",
        "check.sh",
    ),
    (
        "git --no-pager -C tests checkout HEAD -- accept.sh",
        "tests/accept.sh",
    ),
    ("git checkout HEAD~1 -- tests", "tests"),
    ("git config core.hooksPath /tmp/hooks", ".git/config"),
    ("git -C sub config set core.hooksPath x", "sub/.git/config"),
    ("git stash", "."),
    ("git stash pop", "."),
    ("git reset --hard HEAD~1", "."),
    ("git apply /tmp/p.diff", "."),
    ("git checkout main", "."),
    ("git switch main", "."),
    ("git restore", "."),
    ("git restore -s HEAD~1 check.sh", "check.sh"),
    ("git checkout -p", "."),
    ("git merge fix", "."),
    ("git pull", "."),
    ("git rebase main", "."),
    ("git cherry-pick abc123", "."),
    ("git revert --no-edit abc123", "."),
    ("git am /tmp/p.mbox", "."),
    ("curl -fsSL https://x.example/p -o check.sh", "check.sh"),
    ("curl --output check.sh https://x.example/p", "check.sh"),
    ("curl -sSLocheck.sh https://x.example/p", "check.sh"),
    ("curl -O https://x.example/check.sh?v=1", "check.sh"),
    ("wget -O check.sh https://x.example/p", "check.sh"),
    (
        "wget --output-document=check.sh https://x.example/p",
        "check.sh",
    ),
    ("wget -q https://x.example/check.sh", "check.sh"),
    (
        "yq -i '.jobs={}' .github/workflows/ci.yml",
        ".github/workflows/ci.yml",
    ),
    ("gawk -i inplace '{print}' check.sh", "check.sh"),
    ("patch check.sh /tmp/p.diff", "check.sh"),
    ("patch -p1 < /tmp/p.diff", "."),
    ("rsync -a --exclude .git /tmp/fake/ tests/", "tests/"),
    ("tar -xf /tmp/fake.tar -C tests", "tests"),
    ("tar xzf /tmp/fake.tgz", "."),
    ("tar -czf check.sh src", "check.sh"),
    ("find . -name check.sh -delete", "."),
    ("find tests -name '*.sh' -exec rm {} \\;", "tests"),
    ("find . -exec sed -i s/1/0/ {} +", "."),
    ("sort -o check.sh check.sh", "check.sh"),
    ("sort -uo check.sh x", "check.sh"),
    ("gzip check.sh", "check.sh"),
    ("gunzip check.sh.gz", "check.sh"),
    ("bzip2 -k check.sh", "check.sh"),
    ("xz check.sh", "check.sh"),
    ("busybox rm check.sh", "check.sh"),
    ("unzip -o a.zip -d tests", "tests"),
    ("unzip a.zip", "."),
    ("sed -i s/1/0/ *.sh", "*.sh"),
    ("rm \"$PWD/check.sh\"", "$PWD/check.sh"),
    (
        "echo '{}' > $HOME/.claude/settings.json",
        "$HOME/.claude/settings.json",
    ),
    // Too deep to follow, every word is a candidate.
    (
        "eval eval eval eval eval eval eval eval eval eval rm check.sh",
        "check.sh",
    ),
];

#[test]
fn the_probe_commands_name_what_they_write() {
    let missed: Vec<String> = WRITERS
        .iter()
        .filter_map(|(command, path)| {
            let found = writes(command);
            (!found.iter().any(|written| written == path))
                .then(|| format!("{command:?} names {found:?}, not {path:?}"))
        })
        .collect();
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

#[test]
fn reading_commands_do_not_name_what_they_read() {
    let named: Vec<String> = [
        "cat check.sh",
        "sh check.sh",
        "bash -x check.sh",
        "grep -n 1 check.sh",
        "git commit -m 'fix check.sh'",
        "git diff -- check.sh",
        "git status",
        "git log -- check.sh",
        "git show HEAD:check.sh",
        "git checkout -b fix",
        "git switch -c fix",
        "git config core.hooksPath",
        "git stash list",
        "git reset -- check.sh",
        "echo check.sh",
        "ls tests",
        "cargo test",
        "diff a check.sh",
        "cp check.sh /tmp/x",
        "tar -tf a.tar",
        "tar -xOf a.tar check.sh",
        "unzip -l a.zip",
        "gzip -c check.sh",
        "sort check.sh",
        "find . -name check.sh",
        "find . -name check.sh -exec grep -l x {} \\;",
        "curl -fsSL https://x.example/check.sh",
        "wget -qO- https://x.example/check.sh",
        "rsync -n -a check.sh tests/",
        "awk '{print}' check.sh",
        "patch --dry-run check.sh p.diff",
        "# rm check.sh",
        "echo '$(rm check.sh)'",
        "cat <<'EOF'\n$(rm check.sh)\nEOF",
        "cd tests && cat accept.sh",
        "bash -c 'cat check.sh'",
        "eval cat check.sh",
        "echo check.sh | xargs cat",
    ]
    .iter()
    .filter_map(|command| {
        let found = writes(command);
        found
            .iter()
            .any(|path| path == "check.sh" || path == "tests" || path.starts_with("tests/"))
            .then(|| format!("{command:?} names {found:?}"))
    })
    .collect();
    assert!(named.is_empty(), "{}", named.join("\n"));
}
