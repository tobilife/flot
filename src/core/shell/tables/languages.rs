//! The interpreters whose code this reader hands back, and how each one's
//! options give that code.

/// An interpreter whose code this reader hands back for what it names,
/// and how its options give that code.
pub(in crate::core::shell) struct Language {
    /// Its names; each also with a version after it, as `python3.12`.
    names: &'static [&'static str],
    /// Options whose value is code, as `-c` or `--eval`.
    pub(in crate::core::shell) code: &'static [&'static str],
    /// Options whose value is the script, as php's `-f`.
    pub(in crate::core::shell) script: &'static [&'static str],
    /// Other options that take a value.
    pub(in crate::core::shell) valued: &'static [&'static str],
    /// Letters that take the rest of their word, however short, as perl's
    /// `-i.bak`.
    pub(in crate::core::shell) attached: &'static str,
    /// Whether a letter's value may be the rest of its word, as `-cCODE`;
    /// otherwise it is the next word.
    pub(in crate::core::shell) glued: bool,
    /// Options past which every word is the program's own, as python's `-c`
    /// and `-m`.
    pub(in crate::core::shell) ends: &'static [&'static str],
    /// Whether its first operand may be `eval`, whose next is code, or
    /// `run`, whose next is the script.
    pub(in crate::core::shell) subcommands: bool,
}

const LANGUAGES: &[Language] = &[
    Language {
        names: &["python", "pypy"],
        code: &["c"],
        script: &[],
        valued: &["W", "X", "check-hash-based-pycs"],
        attached: "",
        glued: true,
        ends: &["c", "m"],
        subcommands: false,
    },
    Language {
        names: &["node", "nodejs"],
        code: &["e", "p", "eval", "print"],
        script: &[],
        valued: &[
            "r",
            "require",
            "import",
            "loader",
            "experimental-loader",
            "C",
            "conditions",
            "input-type",
            "env-file",
            "title",
        ],
        attached: "",
        glued: false,
        ends: &[],
        subcommands: false,
    },
    Language {
        names: &["deno"],
        code: &["eval"],
        script: &[],
        valued: &["c", "config", "import-map", "lock", "cert", "env-file"],
        attached: "",
        glued: false,
        ends: &[],
        subcommands: true,
    },
    Language {
        names: &["bun"],
        code: &["e", "p", "eval", "print"],
        script: &[],
        valued: &["r", "preload", "cwd", "env-file", "config"],
        attached: "",
        glued: false,
        ends: &[],
        subcommands: true,
    },
    Language {
        names: &["perl"],
        code: &["e", "E"],
        script: &[],
        valued: &[],
        attached: "iIMmxdDC",
        glued: true,
        ends: &[],
        subcommands: false,
    },
    Language {
        names: &["ruby"],
        code: &["e"],
        script: &[],
        valued: &["r", "I", "C", "E", "F", "encoding"],
        attached: "ixWKT",
        glued: true,
        ends: &[],
        subcommands: false,
    },
    Language {
        names: &["php"],
        code: &["r", "B", "R", "E"],
        script: &["f"],
        valued: &["c", "d", "t", "S", "z"],
        attached: "",
        glued: true,
        ends: &[],
        subcommands: false,
    },
    Language {
        names: &["Rscript"],
        code: &["e"],
        script: &[],
        valued: &[],
        attached: "",
        glued: false,
        ends: &[],
        subcommands: false,
    },
    Language {
        names: &["lua", "luajit"],
        code: &["e"],
        script: &[],
        valued: &["l"],
        attached: "",
        glued: true,
        ends: &[],
        subcommands: false,
    },
    Language {
        names: &["osascript"],
        code: &["e"],
        script: &[],
        valued: &["l", "s"],
        attached: "",
        glued: false,
        ends: &[],
        subcommands: false,
    },
];

/// The interpreter a program is, by its name, if this reader knows it.
pub(in crate::core::shell) fn language(name: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|language| {
        language.names.iter().any(|known| {
            name.strip_prefix(known)
                .is_some_and(|version| version.chars().all(|c| c.is_ascii_digit() || c == '.'))
        })
    })
}
