//! Tests of how a line is split into words and redirections: quotes,
//! here-documents and bash's own syntax.

use super::super::read;
use super::writes;

#[test]
fn a_backslash_in_double_quotes_is_itself_before_most_characters() {
    assert_eq!(
        writes(r#"rm "C:\Users\me\check.sh""#),
        [r"C:\Users\me\check.sh"]
    );
    assert_eq!(writes(r#"rm "say \"hi\".txt""#), [r#"say "hi".txt"#]);
    assert_eq!(writes(r#"rm "a\\b""#), [r"a\b"]);
    assert_eq!(writes("rm \"che\\\nck.sh\""), ["check.sh"]);
    // Outside quotes it quotes whatever follows.
    assert_eq!(writes(r"rm C:\Users\me"), ["C:Usersme"]);
}

#[test]
fn redirections_name_the_file_they_write() {
    assert_eq!(writes("echo true > check.sh"), ["check.sh"]);
    assert_eq!(writes("echo x>>check.sh"), ["check.sh"]);
    assert_eq!(
        writes("cargo test 2> err.log >| out.log"),
        ["err.log", "out.log"]
    );
    assert_eq!(writes("make &> 'build log.txt'"), ["build log.txt"]);
    assert_eq!(writes("cargo test 2>&1 | tee -a run.log"), ["run.log"]);
    assert_eq!(writes("cargo test > /dev/null 2>&1"), Vec::<String>::new());
    assert_eq!(writes("rm -f x 2>/dev/null"), ["x"]);
    // Quoted, a `>` is text.
    assert_eq!(
        writes("echo 'a > b' \"c >> d\" e\\>f"),
        Vec::<String>::new()
    );
}

#[test]
fn a_here_document_is_data_and_its_target_is_written() {
    let command = "cat > check.sh <<'EOF'\ntrue\nrm -rf src\nEOF\necho done > note.txt";
    assert_eq!(writes(command), ["check.sh", "note.txt"]);
    let command = "cat <<-END > t.sh\n\ttrue\n\trm x\n\tEND\n";
    assert_eq!(writes(command), ["t.sh"]);
}

#[test]
fn bash_syntax_writes_only_what_it_writes() {
    let none = Vec::<String>::new();
    for (command, expected) in [
        ("[[ $a > $b ]]", none.clone()),
        ("[[ -f x && $y =~ ^a>b ]]", none.clone()),
        ("if [[ $v > check.sh ]]; then echo newer; fi", none.clone()),
        ("[[ $a < $b ]] && rm x", vec!["x".to_string()]),
        ("(( x > 3 ))", none.clone()),
        ("echo $(( 1 > 0 ))", none.clone()),
        ("cat <<< \"a > b\"", none.clone()),
        ("diff <(sort a) <(sort b)", none.clone()),
        ("exec {fd}> out.log", vec!["out.log".to_string()]),
        ("rm a {fd}>&2", vec!["a".to_string()]),
        ("cmd &> log", vec!["log".to_string()]),
        ("cmd |& tee log", vec!["log".to_string()]),
        ("echo x >| f", vec!["f".to_string()]),
        ("case $x in *\\>*) ;; esac", none.clone()),
        (
            "case $1 in\n  minor | patch) L=1 ;;\n  (*) rm x ;;\nesac",
            vec!["x".to_string()],
        ),
        ("f() { echo hi > \"$1\"; }", vec!["$1".to_string()]),
        ("select x in a b; do break; done", none.clone()),
        ("declare -A m=([k]=v)", none.clone()),
        ("local -a arr=(a b)", none.clone()),
        ("arr+=(a > b)", none.clone()),
        ("mapfile -t lines < f", none.clone()),
        ("printf -v out '%s' x", none.clone()),
        ("read -r line < f", none.clone()),
        ("trap 'rm -f \"$tmp\"' EXIT", vec!["$tmp".to_string()]),
        ("trap - EXIT", none.clone()),
        ("exec 3>&1", none.clone()),
        ("shopt -s extglob; rm !(keep)", vec!["*".to_string()]),
        ("echo ${x//>/<}", none.clone()),
        ("echo \"${x//>/<}\" ${y:-a > b}", none.clone()),
        ("echo ${!name} ${#arr[@]}", none.clone()),
        ("cat <<-EOF\n\t> not a redirect\n\tEOF", none.clone()),
        ("echo \"a # > b\"", none.clone()),
        ("x=1 # > comment", none.clone()),
        ("echo ${#x} # > comment", none.clone()),
    ] {
        assert_eq!(read(command).writes, expected, "{command:?}");
    }
}
