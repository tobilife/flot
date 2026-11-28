//! Reserved words, wrappers, shells, interpreters and compressors.

mod languages;

pub(super) use languages::{language, Language};

/// Reserved words a command can follow: `if rm x`, `then rm x`, `! rm x`,
/// `{ rm x; }`.
pub(super) const KEYWORDS: &[&str] = &[
    "if", "then", "elif", "else", "do", "while", "until", "!", "{", "coproc",
];
/// Programs that run the rest of their arguments as a command: the letters
/// and long names of their options that take a value, and how many
/// operands come before the command (`timeout 5 rm x`).
pub(super) const WRAPPERS: &[(&str, &str, &[&str], usize)] = &[
    (
        "sudo",
        "ugpChDrtTUR",
        &[
            "user",
            "group",
            "prompt",
            "close-from",
            "chdir",
            "role",
            "type",
            "command-timeout",
            "other-user",
            "chroot",
            "host",
        ],
        0,
    ),
    ("doas", "uC", &[], 0),
    ("env", "uCS", &["unset", "chdir", "split-string"], 0),
    ("command", "", &[], 0),
    ("nohup", "", &[], 0),
    ("time", "fo", &["format", "output"], 0),
    ("nice", "n", &["adjustment"], 0),
    ("exec", "a", &[], 0),
    ("timeout", "ks", &["kill-after", "signal"], 1),
    ("stdbuf", "ioe", &["input", "output", "error"], 0),
    ("ionice", "cnp", &["class", "classdata", "pid"], 0),
    ("setsid", "", &[], 0),
    ("busybox", "", &[], 0),
    ("watch", "n", &["interval"], 0),
    // moreutils' `chronic [-ev]` and expect's `unbuffer [-p]`.
    ("chronic", "", &[], 0),
    ("unbuffer", "", &[], 0),
    (
        "strace",
        "abeEIoOpPsSuUX",
        &[
            "columns",
            "detach-on",
            "env",
            "attach",
            "user",
            "argv0",
            "interruptible",
            "syscall-limit",
            "trace",
            "trace-fds",
            "signal",
            "status",
            "trace-path",
            "abbrev",
            "verbose",
            "raw",
            "read",
            "write",
            "kvm",
            "namespace",
            "stack-trace-frame-limit",
            "output",
            "color",
            "string-limit",
            "const-print-style",
            "summary-syscall-overhead",
            "summary-sort-by",
            "summary-columns",
            "inject",
            "fault",
        ],
        0,
    ),
    (
        "ltrace",
        "aAdDeFlnopsuwx",
        &[
            "align",
            "max-depth",
            "debug",
            "config",
            "library",
            "indent",
            "output",
            "where",
        ],
        0,
    ),
    (
        "xargs",
        "ILnPsdEa",
        &[
            "arg-file",
            "delimiter",
            "max-args",
            "max-procs",
            "max-chars",
            "max-lines",
            "process-slot-var",
        ],
        0,
    ),
];
pub(super) const FETCHERS: &[&str] = &["curl", "wget"];
/// Programs that never run the words they are given or the text they read
/// as commands: `timeout 5 echo flot gc` and `cat <<EOF` run no `flot`.
/// What any other program reads on its input may be commands it runs, as
/// a shell's are, and a program a wrapper runs may be a wrapper too.
pub(super) const TEXT_ONLY: &[&str] = &[
    "echo",
    "printf",
    "cat",
    "tee",
    "read",
    "mapfile",
    "readarray",
    "true",
    "false",
    ":",
    "test",
    "[",
    "git",
    "grep",
    "egrep",
    "fgrep",
    "wc",
    "head",
    "tail",
    "sort",
    "uniq",
    "cut",
    "tr",
    "base64",
    "jq",
    "diff",
    "envsubst",
];
/// Shells, which run the string after `-c` or the commands on their input.
pub(super) const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash", "ksh", "mksh", "ash", "fish"];

/// Whether a program runs the code it is given: a shell or an interpreter
/// this reader knows.
pub(super) fn runs_code(name: &str) -> bool {
    SHELLS.contains(&name) || language(name).is_some()
}

pub(super) const COMPRESSORS: &[&str] = &[
    "gzip",
    "gunzip",
    "bzip2",
    "bunzip2",
    "xz",
    "unxz",
    "lzma",
    "unlzma",
    "zstd",
    "unzstd",
    "compress",
    "uncompress",
    "lz4",
    "unlz4",
    "pigz",
    "unpigz",
    "brotli",
];
