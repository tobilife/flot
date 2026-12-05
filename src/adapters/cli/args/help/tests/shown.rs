//! Every `flot …` command the docs and the skills show names commands and
//! options the command line has: an agent runs what a skill tells it to,
//! and a renamed command or option otherwise goes on being shown.

use clap::Command;

use super::command;

/// The files users and agents read commands from. The changelog and the
/// design records keep what was, so they are not among them.
fn shown() -> Vec<(String, String)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = vec![root.join("README.md"), root.join("CONTRIBUTING.md")];
    for dir in ["docs", "docs/readme"] {
        for entry in std::fs::read_dir(root.join(dir)).unwrap() {
            paths.push(entry.unwrap().path());
        }
    }
    for entry in std::fs::read_dir(root.join("plugins/claude-code/skills")).unwrap() {
        paths.push(entry.unwrap().path().join("SKILL.md"));
    }
    paths.retain(|path| path.extension().is_some_and(|extension| extension == "md"));
    paths.sort();
    let mut commands = Vec::new();
    for path in paths {
        let name = path.strip_prefix(root).unwrap().display().to_string();
        commands.extend(
            commands_in(&std::fs::read_to_string(&path).unwrap())
                .into_iter()
                .map(|(line, shown)| (format!("{name}:{line}"), shown)),
        );
    }
    commands
}

/// The `flot …` commands of `text` with the line each is on: a line of a
/// shell block, continued lines joined, and each `` `flot …` `` elsewhere.
fn commands_in(text: &str) -> Vec<(usize, String)> {
    let (mut commands, mut block, mut continued) = (Vec::new(), None::<String>, String::new());
    for (at, line) in text.lines().enumerate() {
        if let Some(language) = line.strip_prefix("```") {
            block = block.is_none().then(|| language.trim().to_string());
            continue;
        }
        match block.as_deref() {
            Some("" | "sh" | "bash" | "console" | "shell") => {
                let line = format!("{continued}{}", line.trim());
                continued = match line.strip_suffix('\\') {
                    Some(start) => format!("{} ", start.trim_end()),
                    None => String::new(),
                };
                let line = line.strip_prefix("$ ").unwrap_or(&line);
                if continued.is_empty() && line.starts_with("flot ") {
                    commands.push((at + 1, line.to_string()));
                }
            }
            Some(_) => {}
            None => commands.extend(
                line.split('`')
                    .skip(1)
                    .step_by(2)
                    .filter(|code| code.starts_with("flot "))
                    .map(|code| (at + 1, code.to_string())),
            ),
        }
    }
    commands
}

/// The words of one command, up to a pipe, `&&`, `;`, a redirection or a
/// comment, quotes removed. A synopsis's `[`, `]`, `(`, `)`, `\|`, `…` and
/// `<placeholder>` are not words.
fn words(command: &str) -> Vec<String> {
    let (mut words, mut word, mut quote) = (Vec::new(), None::<String>, None);
    for c in command.chars() {
        match (quote, c) {
            (Some(open), _) if c == open => quote = None,
            (Some(_), _) => word.get_or_insert_with(String::new).push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_with(String::new);
            }
            (None, ' ' | '\t') => words.extend(word.take()),
            (None, '>' | '#') if word.is_none() => break,
            (None, '|' | ';' | '&') if word.as_deref() != Some("\\") => break,
            (None, '[' | ']' | '(' | ')') => {}
            (None, _) => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    words.retain(|word| {
        !matches!(word.as_str(), "\\" | "\\|" | "…" | "...")
            && !(word.starts_with('<') && word.ends_with('>'))
    });
    words
}

/// Why `words` (after `flot`) names a command or option there is not.
fn unknown(root: &Command, words: &[String]) -> Option<String> {
    let (mut at, mut value) = (root, false);
    for word in words {
        if std::mem::take(&mut value) {
            continue;
        }
        let option = if let Some(long) = word.strip_prefix("--") {
            let (long, given) = long
                .split_once('=')
                .map_or((long, false), |(long, _)| (long, true));
            let found = at.get_arguments().find(|arg| arg.get_long() == Some(long));
            value = !given;
            Some(found.ok_or(format!("--{long}")))
        } else if let Some(short) = word.strip_prefix('-').and_then(|rest| rest.chars().next()) {
            let found = at
                .get_arguments()
                .find(|arg| arg.get_short() == Some(short));
            value = word.len() == 2;
            Some(found.ok_or(format!("-{short}")))
        } else {
            None
        };
        if let Some(found) = option {
            match found {
                Ok(arg) => value &= arg.get_action().takes_values(),
                Err(named) => return Some(format!("`flot {}` has no {named}", at.get_name())),
            }
        } else if let Some(sub) = at.find_subcommand(word) {
            at = sub;
        } else if at.has_subcommands() && at.get_positionals().next().is_none() {
            return Some(format!("`flot {}` has no command {word}", at.get_name()));
        }
    }
    None
}

#[test]
fn every_command_the_docs_and_skills_show_is_one_flot_has() {
    let mut root = command();
    root.build();
    // Named in prose, but not commands: the gate's own engine.
    let shown: Vec<_> = shown()
        .into_iter()
        .filter(|(_, shown)| shown != "flot schemata")
        .collect();
    // Found at all: 284 when the README became the gate's alone.
    assert!(shown.len() > 250, "{}", shown.len());
    let wrong: Vec<String> = shown
        .iter()
        .filter_map(|(at, shown)| {
            let words = words(shown);
            unknown(&root, &words[1..]).map(|why| format!("{at}: {shown}: {why}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_command_that_is_not_there_is_named() {
    let mut root = command();
    root.build();
    let unknown = |shown: &str| unknown(&root, &words(shown)[1..]);
    assert_eq!(unknown("flot gate --json | jq .verdict"), None);
    assert_eq!(unknown("flot gate --base main --out /tmp/x # c"), None);
    assert_eq!(unknown("flot gate --base=main"), None);
    assert_eq!(
        unknown("flot gate report R (--markdown \\| --annotations)"),
        None
    );
    assert_eq!(unknown("flot log STEP [RUN] [--proof \\| --stderr]"), None);
    assert_eq!(
        unknown("flot gate allow RECEIPT \"FILE:LINE: M\" --reason TEXT"),
        None
    );
    assert_eq!(
        unknown("flot gate --jsn"),
        Some("`flot gate` has no --jsn".into())
    );
    assert_eq!(
        unknown("flot gate alow RECEIPT"),
        Some("`flot gate` has no command alow".into())
    );
    assert_eq!(
        unknown("flot rn"),
        Some("`flot flot` has no command rn".into())
    );
    assert_eq!(
        commands_in("a `flot run -j 2` b\n```sh\n$ flot gate \\\n  --json\n```\n"),
        [(1, "flot run -j 2".into()), (4, "flot gate --json".into())]
    );
}
