//! The language a file is written in, told by its extension, so a change
//! to code the gate has no mutation tester for is named, not let through.

use serde::{Deserialize, Serialize};

/// A language whose source the gate knows by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Rust,
    JavaScript,
    Python,
    Go,
    Java,
    Kotlin,
    CSharp,
    Scala,
    Php,
    Ruby,
    Swift,
    C,
    Cpp,
    Dart,
    Elixir,
}

/// Each language's source extensions. A `.h` is C's: C++ headers are
/// mostly `.hpp` or `.hh`.
const EXTENSIONS: [(Language, &[&str]); 15] = [
    (Language::Rust, &["rs"]),
    (
        Language::JavaScript,
        &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"],
    ),
    (Language::Python, &["py"]),
    (Language::Go, &["go"]),
    (Language::Java, &["java"]),
    (Language::Kotlin, &["kt", "kts"]),
    (Language::CSharp, &["cs"]),
    (Language::Scala, &["scala"]),
    (Language::Php, &["php"]),
    (Language::Ruby, &["rb"]),
    (Language::Swift, &["swift"]),
    (Language::C, &["c", "h"]),
    (Language::Cpp, &["cc", "cpp", "cxx", "hpp", "hh"]),
    (Language::Dart, &["dart"]),
    (Language::Elixir, &["ex", "exs"]),
];

impl Language {
    /// The language of the file at `path`, by its extension; none for a
    /// file that is not source, such as docs, or one with no extension.
    pub fn of(path: &str) -> Option<Language> {
        let name = path.rsplit('/').next().unwrap_or(path);
        let (stem, extension) = name.rsplit_once('.')?;
        if stem.is_empty() {
            return None;
        }
        EXTENSIONS
            .iter()
            .find(|(_, extensions)| extensions.contains(&extension))
            .map(|(language, _)| *language)
    }

    /// Its name, as a person says it.
    pub fn name(self) -> &'static str {
        match self {
            Language::Rust => "Rust",
            Language::JavaScript => "JavaScript and TypeScript",
            Language::Python => "Python",
            Language::Go => "Go",
            Language::Java => "Java",
            Language::Kotlin => "Kotlin",
            Language::CSharp => "C#",
            Language::Scala => "Scala",
            Language::Php => "PHP",
            Language::Ruby => "Ruby",
            Language::Swift => "Swift",
            Language::C => "C",
            Language::Cpp => "C++",
            Language::Dart => "Dart",
            Language::Elixir => "Elixir",
        }
    }
}
