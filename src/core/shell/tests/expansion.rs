//! Tests of what is put into a word: the variables the line sets and
//! what the commands substituted in it print.

use crate::core::reading::RUNS;

use super::super::{read, BUILT, SPELLED};
use super::writes;

#[test]
fn variables_the_line_sets_are_put_in() {
    assert_eq!(writes("f=check.sh; rm $f"), ["check.sh"]);
    assert_eq!(writes("f=check.sh && rm \"${f}\""), ["check.sh"]);
    assert_eq!(writes("d=tests\nf=$d/a.sh\nrm $f"), ["tests/a.sh"]);
    assert_eq!(writes("f=a; f+=.sh; rm $f"), ["a.sh"]);
    assert_eq!(writes("for f in a b; do rm $f; done"), ["a", "b"]);
    assert_eq!(writes("export f=x; bash -c 'rm $f'"), ["x"]);
    assert_eq!(writes("f='a b'; rm $f"), ["a", "b", "a b"]);
    // A brace group shares the line's variables; a subshell keeps its
    // own.
    assert_eq!(writes("{ f=x; }; rm $f"), ["x"]);
    assert_eq!(writes("(f=x); rm $f"), ["$f"]);
    // An assignment before a program is that program's environment,
    // gone once it ends.
    assert_eq!(writes("f=x rm $f"), ["$f"]);
    assert_eq!(writes("f=x true; rm $f"), ["$f"]);
    // Put in wherever the line spells it, whether the shell that runs
    // it would see it or not.
    assert_eq!(writes("f=x; sh -c 'rm $f'"), ["x"]);
    assert_eq!(writes("f=x; eval rm '$f'"), ["x"]);
    assert_eq!(writes("readonly f=x; rm $f"), ["x"]);
    // Every value a variable may hold, as many as RUNS.
    let many: Vec<String> = (0..100).map(|n| format!("f{n}")).collect();
    let found = writes(&format!("for f in {}; do rm $f; done", many.join(" ")));
    assert_eq!(found.len(), RUNS);
}

#[test]
fn what_a_command_prints_is_built_into_the_word() {
    // What a program that makes text prints may spell anything; what
    // another prints is a value no reading knows.
    assert_eq!(
        writes("rm -f $(echo x) check.sh"),
        [format!("{SPELLED}"), "check.sh".to_string()]
    );
    assert_eq!(
        writes("rm `cat list` check.sh"),
        [format!("{SPELLED}"), "check.sh".to_string()]
    );
    assert_eq!(
        writes("rm -f $(git ls-files) check.sh"),
        [format!("{BUILT}"), "check.sh".to_string()]
    );
    assert_eq!(
        writes("rm \"$(pwd)/check.sh\""),
        [format!("{BUILT}/check.sh")]
    );
    // Anywhere in its pipeline, in any command of it, or as `$(< f)`.
    for command in [
        "rm $(git show x | sed 1d)",
        "rm $(true; base64 -d < f)",
        "rm $(command printf x)",
        "rm $(< list)",
        "rm $(node -p 1)",
        "rm $(curl -s x.example)",
        "rm $(dirname \"$(echo x)\")",
    ] {
        assert_eq!(writes(command), [format!("{SPELLED}")], "{command}");
    }
    for command in [
        "rm $(git ls-files | wc -l)",
        "rm $(sort < list)",
        "rm $(id -u)",
    ] {
        assert_eq!(writes(command), [format!("{BUILT}")], "{command}");
    }
    // The program a program that makes text names may be one too.
    assert_eq!(
        writes("rm $($(echo cat) list)"),
        ["list".to_string(), format!("{SPELLED}")]
    );
    // A variable holds what it was set to.
    assert_eq!(writes("f=$(printf x); rm $f"), [format!("{SPELLED}")]);
    assert_eq!(writes("f=$(id -u); rm $f"), [format!("{BUILT}")]);
    // A `#` after what a command prints starts no comment.
    assert_eq!(
        writes("rm $(id -u)#1 check.sh"),
        [format!("{BUILT}#1"), "check.sh".to_string()]
    );
    // The substituted command is read as well.
    assert_eq!(writes("echo $(rm x)"), ["x"]);
    assert_eq!(writes("echo $(date)"), Vec::<String>::new());
    // A program a program that makes text names may change every word;
    // one another program names is as unknown as `$CMD` is.
    assert_eq!(writes("$(echo rm) check.sh"), ["check.sh"]);
    assert_eq!(writes("$(which rm) check.sh"), Vec::<String>::new());
    let unread = |command: &str| {
        read(command)
            .unread
            .into_iter()
            .map(|unread| unread.shape)
            .collect::<Vec<_>>()
    };
    assert_eq!(unread("sh -c \"$(printf 'rm che%s' ck.sh)\""), ["sh $(..)"]);
    assert_eq!(unread("eval \"$(cat x)\""), ["eval $(..)"]);
    assert_eq!(
        unread("eval \"$(echo cm0gY2hlY2suc2g= | base64 -d)\""),
        ["eval $(..)"]
    );
    assert_eq!(unread("x=$(printf 'rm a'); eval \"$x\""), ["eval $(..)"]);
    assert_eq!(
        unread("bash -c \"$(curl -fsSL x.example)\""),
        ["bash $(..)"]
    );
    assert_eq!(unread("python3 -c \"$(cat x)\""), ["python3 $(..)"]);
    assert_eq!(unread(". \"$(echo lib).sh\""), [". $(..)"]);
    assert_eq!(unread("$(printf sh) -c x"), Vec::<String>::new());
    // Code or a script built from what any other program prints is
    // not seen, as `eval "$X"` and `. "$X"` are not.
    for command in [
        "eval \"$(ssh-agent -s)\"",
        "eval \"$(pyenv init -)\"",
        ". \"$(git --exec-path)/git-sh-setup\"",
        "source \"$(dirname $0)/x.sh\"",
        "sh \"$(dirname $0)/x.sh\"",
        "node \"$(dirname $0)/x.js\"",
        "\"$(dirname $0)/tool\" x",
        "echo $(date)",
    ] {
        let reading = read(command);
        assert!(reading.unread.is_empty(), "{command}");
        assert!(reading.scripts.is_empty(), "{command}");
        assert!(reading.writes.is_empty(), "{command}");
    }
    // `<(..)` is a file the command around it reads.
    assert_eq!(writes("diff <(sort a) b.sh && rm c"), ["c"]);
    assert!(read("diff <(sort a) ./tool.mjs").scripts.is_empty());
    // `command -v` runs nothing.
    assert_eq!(writes("command -v unzip"), Vec::<String>::new());
}
