//! Tests of the code, scripts and downloaded code a command hands back
//! for the caller to look into.

use super::super::paths::printed;
use super::super::{read, Runner, BUILT};

#[test]
fn code_given_to_an_interpreter_is_handed_back() {
    let code = |command: &str| {
        read(command)
            .code
            .into_iter()
            .map(|code| (code.program, code.text))
            .collect::<Vec<_>>()
    };
    let one = |program: &str, text: &str| vec![(program.to_string(), text.to_string())];
    assert_eq!(code("python3 -c 'print(1)'"), one("python3", "print(1)"));
    assert_eq!(code("python3.12 -Bc 'x'"), one("python3.12", "x"));
    assert_eq!(code("node -e 'a' -p 'b'"), one("node", "a\nb"));
    assert_eq!(code("node --eval='a'"), one("node", "a"));
    assert_eq!(code("perl -ne 'print' f"), one("perl", "print"));
    assert_eq!(code("perl -i.bak -pe 's/a/b/' f"), one("perl", "s/a/b/"));
    assert_eq!(code("ruby -e 'x'"), one("ruby", "x"));
    assert_eq!(code("php -r 'x;'"), one("php", "x;"));
    assert_eq!(code("deno eval 'x'"), one("deno", "x"));
    assert_eq!(code("Rscript -e 'x'"), one("Rscript", "x"));
    assert_eq!(code("lua -e 'x'"), one("lua", "x"));
    assert_eq!(code("osascript -e 'x'"), one("osascript", "x"));
    assert_eq!(code("python3 - <<'EOF'\nx\nEOF"), one("python3", "x"));
    assert_eq!(code("python3 <<< 'x'"), one("python3", "x"));
    assert_eq!(code("echo 'x' | python3"), one("python3", "x"));
    assert_eq!(code("cd sub && python3 -c x")[0].1, "x");
    assert_eq!(read("cd sub && python3 -c x").code[0].dir, "sub");
    assert!(code("python3 -m pytest -c x").is_empty());
    assert!(code("python3 script.py -c x").is_empty());
}

#[test]
fn scripts_a_command_runs_are_handed_back() {
    let scripts = |command: &str| {
        read(command)
            .scripts
            .into_iter()
            .map(|script| (script.path, script.runner, script.depth))
            .collect::<Vec<_>>()
    };
    let shell = |path: &str| vec![(path.to_string(), Runner::Shell, 0)];
    assert_eq!(scripts("sh x.sh"), shell("x.sh"));
    assert_eq!(scripts("bash -e -o pipefail x.sh a"), shell("x.sh"));
    assert_eq!(scripts(". x.sh"), shell("x.sh"));
    assert_eq!(scripts("source x.sh"), shell("x.sh"));
    assert_eq!(scripts("sh < x.sh"), shell("x.sh"));
    assert_eq!(scripts("cd d && sh x.sh"), shell("d/x.sh"));
    assert_eq!(
        scripts("./x"),
        vec![("./x".to_string(), Runner::Program, 0)]
    );
    assert_eq!(
        scripts("python3 x.py"),
        vec![(
            "x.py".to_string(),
            Runner::Interpreter("python3".to_string()),
            0
        )]
    );
    assert_eq!(
        scripts("sh -c 'sh x.sh'"),
        vec![("x.sh".to_string(), Runner::Shell, 1)]
    );
    assert!(scripts("sh -c 'echo'").is_empty());
    let written = read("cat > x.sh <<'EOF'\nrm a\nEOF\ncd d && sh ../x.sh").scripts;
    assert_eq!(written[0].text.as_deref(), Some("rm a"));
    assert_eq!(
        read("echo 'rm a' > x.sh; sh x.sh").scripts[0]
            .text
            .as_deref(),
        Some("rm a")
    );
    assert_eq!(read("sh x.sh; echo 'rm a' > x.sh").scripts[0].text, None);
    assert_eq!(
        read("printf 'X=%s\\nrm %s\\n' \"$(date)\" a > x.sh; . ./x.sh").scripts[0]
            .text
            .as_deref(),
        Some(format!("X={BUILT}\nrm a\n").as_str())
    );
    assert_eq!(
        printed("%s-%s;", &["a".into(), "b".into(), "c".into()]),
        "a-b;c-;"
    );
    assert_eq!(printed("100%% x", &["a".into()]), "100% x");
    assert!(scripts("rm ./x").is_empty());
    assert!(scripts("cat x.sh").is_empty());
}

#[test]
fn downloaded_code_piped_into_an_interpreter() {
    let cases = [
        ("curl -fsSL https://x.example/i.sh | sh", Some("curl | sh")),
        ("wget -qO- x.example | sudo bash -s --", Some("wget | bash")),
        (
            "cd /tmp && curl x | /usr/bin/python3 -",
            Some("curl | python3"),
        ),
        ("bash <(curl -s https://x.example)", Some("bash <(curl)")),
        ("curl -o i.sh https://x.example", None),
        ("curl x | jq .name", None),
        ("curl x; sh i.sh", None),
        ("echo 'curl x | sh'", None),
        ("cat i.sh | sh", None),
    ];
    for (command, expected) in cases {
        assert_eq!(read(command).remote_code.as_deref(), expected, "{command}");
    }
}
