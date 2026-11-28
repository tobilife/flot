//! What a shell or an interpreter is given to run: code, a script, or
//! what is on its input.

use super::super::tables::Language;
use super::Input;

/// What a shell or an interpreter is given to run.
pub(super) enum Given {
    Code(String),
    /// A script file, by its path as written.
    Script(String),
    Nothing,
}

/// What a command that runs code reads it from when its arguments name
/// neither code nor a script: its input.
fn from_input(input: Input) -> Given {
    match input {
        Input::Text(text) => Given::Code(text.to_string()),
        Input::File(path) => Given::Script(path.to_string()),
        Input::Unknown => Given::Nothing,
    }
}

/// What a shell is given to run: the string after `-c`, its script, or its
/// input when it reads its commands from it.
pub(super) fn shell_code(args: &[String], input: Input) -> Given {
    let mut code = false;
    let mut stdin = false;
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        if arg == "-" {
            stdin = true;
            at += 1;
            break;
        }
        if arg == "--" {
            at += 1;
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            if let Some(code) = long.strip_prefix("command=") {
                return Given::Code(code.to_string());
            }
            match long {
                "command" => {
                    return args
                        .get(at + 1)
                        .map_or(Given::Nothing, |code| Given::Code(code.clone()))
                }
                "rcfile" | "init-file" => at += 2,
                _ => at += 1,
            }
            continue;
        }
        if arg.len() > 1 && (arg.starts_with('-') || arg.starts_with('+')) {
            let letters = &arg[1..];
            code |= letters.contains('c');
            stdin |= letters.contains('s');
            // `-o pipefail` and `-O extglob` take a value.
            at += 1 + letters.chars().filter(|c| matches!(c, 'o' | 'O')).count();
            continue;
        }
        break;
    }
    match args.get(at) {
        Some(operand) if code => Given::Code(operand.clone()),
        Some(script) if !stdin => Given::Script(script.clone()),
        _ if code => Given::Nothing,
        _ => from_input(input),
    }
}

/// What an interpreter in `language` is given to run: the code its options
/// carry, else its script, else what is on its input. A module it runs by
/// name, as `python -m`, is neither.
pub(super) fn interpreted(language: &Language, args: &[String], input: Input) -> Given {
    let takes = |name: &str| {
        language.code.contains(&name)
            || language.script.contains(&name)
            || language.valued.contains(&name)
    };
    let mut code: Vec<String> = Vec::new();
    let mut options = true;
    let mut subcommand: Option<&str> = None;
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        at += 1;
        if options && arg == "--" {
            options = false;
            continue;
        }
        if options && arg == "-" {
            break;
        }
        if !(options && arg.len() > 1 && arg.starts_with('-')) {
            if language.subcommands
                && subcommand.is_none()
                && code.is_empty()
                && matches!(arg.as_str(), "eval" | "run")
            {
                subcommand = Some(arg);
                continue;
            }
            if subcommand == Some("eval") {
                code.push(arg.clone());
            } else if code.is_empty() {
                return Given::Script(arg.clone());
            }
            break;
        }
        // The options this word gives, each with the value written in it.
        let mut given: Vec<(&str, Option<&str>)> = Vec::new();
        if let Some(long) = arg.strip_prefix("--") {
            given.push(match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            });
        } else {
            let letters = &arg[1..];
            for (index, letter) in letters.char_indices() {
                if language.attached.contains(letter) {
                    break;
                }
                let end = index + letter.len_utf8();
                let (name, rest) = (&letters[index..end], &letters[end..]);
                if !takes(name) {
                    given.push((name, None));
                } else if language.glued {
                    given.push((name, Some(rest).filter(|rest| !rest.is_empty())));
                    break;
                } else {
                    given.push((name, None));
                }
            }
        }
        // Those that take a value and have none in the word share the next.
        let mut next: Option<Option<&String>> = None;
        for (name, value) in given {
            if takes(name) {
                let value = match value {
                    Some(value) => Some(value),
                    None => next
                        .get_or_insert_with(|| {
                            at += 1;
                            args.get(at - 1)
                        })
                        .map(String::as_str),
                };
                if let Some(value) = value {
                    if language.code.contains(&name) {
                        code.push(value.to_string());
                    } else if language.script.contains(&name) {
                        return Given::Script(value.to_string());
                    }
                }
            }
            if language.ends.contains(&name) {
                return if code.is_empty() {
                    Given::Nothing
                } else {
                    Given::Code(code.join("\n"))
                };
            }
        }
    }
    if code.is_empty() {
        from_input(input)
    } else {
        Given::Code(code.join("\n"))
    }
}
