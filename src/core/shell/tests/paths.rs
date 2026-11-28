//! Tests of where the paths a line names are: under its `cd`s, and as
//! a program works them out.

use super::super::substitution::{basename, dirname};
use super::super::{read, read_at, Origin, BUILT};

#[test]
fn every_word_a_command_is_given_is_named() {
    let named = read("cd d && cat < k; cp a /b").named;
    assert_eq!(named, ["cd", "d", "d/cat", "d/k", "d/cp", "d/a", "/b"]);
}

#[test]
fn paths_a_program_works_out_are_put_in() {
    let origin = Origin {
        dir: Some("/p".to_string()),
        zero: Some("sub/run.sh".to_string()),
        source: Some("sub/lib.sh".to_string()),
    };
    let writes = |command: &str| read_at(command, 0, &origin).writes;
    assert_eq!(
        writes("cd \"$(dirname \"$0\")\" && rm -rf tests"),
        ["sub/tests"]
    );
    assert_eq!(
        writes("cd \"$(dirname \"${0}\")\" && rm -rf tests"),
        ["sub/tests"]
    );
    assert_eq!(
        writes("DIR=\"$(cd \"$(dirname \"$0\")\" && pwd)\"; rm -rf \"$DIR/build\""),
        ["/p/sub/build"]
    );
    assert_eq!(
        writes(
            "D=$(CDPATH= cd -- \"$(dirname -- \"${BASH_SOURCE[0]}\")\" >/dev/null && pwd -P)\nrm -rf $D/tests"
        ),
        ["/p/sub/tests"]
    );
    assert_eq!(
        writes("rm -rf \"$(dirname \"$BASH_SOURCE\")/x\""),
        ["sub/x"]
    );
    // Only a `$` makes a `0` the script.
    assert_eq!(writes("rm \"v1.0\" \"$x^0\""), ["v1.0", "$x^0"]);
    assert_eq!(writes("rm -rf \"$(pwd)/tests\""), ["/p/tests"]);
    assert_eq!(writes("cd sub && rm \"$(pwd)/x\""), ["/p/sub/x"]);
    assert_eq!(writes("rm \"$(basename /a/b.sh .sh)\""), ["b"]);
    assert_eq!(writes("rm \"$(basename -- a/b/)\""), ["b"]);
    assert_eq!(writes("rm \"$(realpath ../x)\""), ["/x"]);
    assert_eq!(writes("rm \"$(readlink -f ./x/)\""), ["/p/x"]);
    assert_eq!(writes("rm \"$(cd sub/.. && pwd)/x\""), ["/p/x"]);
    // What the program is given must be known.
    assert_eq!(writes("rm \"$(dirname \"$X\")/y\""), [format!("{BUILT}/y")]);
    assert_eq!(writes("rm \"$(readlink x)\""), [format!("{BUILT}")]);
    assert_eq!(writes("rm \"$(cd - && pwd)\""), [format!("{BUILT}")]);
    assert_eq!(writes("rm \"$(dirname a b)\""), [format!("{BUILT}")]);
    assert_eq!(writes("cd $X && rm \"$(pwd)/y\""), [format!("{BUILT}/y")]);
    // `$0` in code a shell is given is not the script's.
    assert_eq!(
        writes("sh -c 'rm \"$(dirname \"$0\")/x\"'"),
        [format!("{BUILT}/x")]
    );
    assert_eq!(
        read_at(". \"$(dirname \"$0\")/lib.sh\"", 0, &origin).scripts[0].path,
        "sub/lib.sh"
    );
    // With nothing known of where the line runs, nothing is put in.
    assert_eq!(
        read("cd \"$(dirname \"$0\")\" && rm -rf tests").writes,
        ["tests"]
    );
    assert_eq!(read("rm \"$(pwd)/x\"").writes, [format!("{BUILT}/x")]);
    for (path, name) in [
        ("a/b/", "a"),
        ("a", "."),
        ("/a", "/"),
        ("/", "/"),
        ("//a//b", "//a"),
        ("", "."),
    ] {
        assert_eq!(dirname(path), name, "{path}");
    }
    for (path, suffix, name) in [
        ("a/b/", "", "b"),
        ("/", "", "/"),
        ("x.sh", ".sh", "x"),
        (".sh", ".sh", ".sh"),
        ("a/x.sh", "sh", "x."),
    ] {
        assert_eq!(basename(path, suffix), name, "{path} {suffix}");
    }
}
