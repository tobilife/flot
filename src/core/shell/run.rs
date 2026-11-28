//! What one simple command changes and runs.

mod code;
mod given;
mod programs;

use crate::core::reading::{
    merge, overflowed, ran, told, Code, Command, Reading, Runner, BUILT, DEPTH, SPELLED,
};

use super::command::{command, parse, program};
use super::tables::{language, SHELLS, TEXT_ONLY};
use super::vars::Variables;
use super::writers::written;
use super::Origin;

use code::{built, code_of, script_of};
use given::{interpreted, shell_code, Given};
use programs::{find, ssh, xargs};

/// What one simple command of `words` changes and runs, `depth` strings
/// deep, given what it reads on its input and the variables the line set;
/// the command it resolves to comes first among the commands it runs.
pub(super) fn changed(
    words: &[String],
    input: Input,
    depth: usize,
    vars: &Variables,
    origin: &Origin,
) -> Reading {
    resolved(words, input, depth, vars, origin, false)
}

/// [`changed`], for a command a wrapper runs when `wrapped`.
fn resolved(
    words: &[String],
    input: Input,
    depth: usize,
    vars: &Variables,
    origin: &Origin,
    wrapped: bool,
) -> Reading {
    if depth > DEPTH {
        let mut reading = Reading {
            writes: words.to_vec(),
            ..Reading::default()
        };
        overflowed(&mut reading, &[words.to_vec()]);
        return reading;
    }
    let found = command(words);
    if let Some(replace) = found.xargs {
        return xargs(
            found.words,
            replace.as_deref(),
            input.text(),
            depth,
            vars,
            origin,
        );
    }
    // `sudo -s` with no command runs a shell, which reads its input.
    if found.words.is_empty() && found.shell {
        return run(&["sh".to_string()], input, depth, vars, origin);
    }
    let mut reading = run(found.words, input, depth, vars, origin);
    let Some(name) = found.words.first() else {
        return reading;
    };
    let unknown = unknown(name);
    if let (true, Input::Text(text)) = (unknown, input) {
        reading
            .commands
            .extend(told(code_of(name, text, depth, vars, origin)));
    }
    let resolved = Command {
        unresolved: unknown && (wrapped || found.wrapped),
        ..ran(found.words, &reading.writes)
    };
    reading.commands.insert(0, resolved);
    reading
}

/// Whether this reader does not know what the program `name` runs: it is
/// no shell, interpreter or other program whose commands it reads, and
/// none that runs only text.
fn unknown(name: &str) -> bool {
    let name = program(name);
    let lowercase = name.to_ascii_lowercase();
    !(TEXT_ONLY.contains(&name)
        || SHELLS.contains(&lowercase.as_str())
        || language(name).is_some()
        || matches!(
            name,
            "eval" | "trap" | "su" | "find" | "." | "source" | "ssh"
        )
        || matches!(
            lowercase.as_str(),
            "pwsh" | "powershell" | "pwsh.exe" | "powershell.exe" | "cmd" | "cmd.exe"
        ))
}

/// What the command `words`, its program first, changes and runs.
fn run(words: &[String], input: Input, depth: usize, vars: &Variables, origin: &Origin) -> Reading {
    let Some((name, args)) = words.split_first() else {
        return Reading::default();
    };
    // A program whose name a program that makes text spells may be any:
    // every word it is given may be a path it writes. One some other
    // program prints is as unknown as a variable that is not set.
    if program(name).contains(SPELLED) {
        return Reading {
            writes: args.to_vec(),
            ..Reading::default()
        };
    }
    if program(name).contains(BUILT) {
        return Reading::default();
    }
    // A system that does not tell case apart runs `BASH` as `bash`.
    let lowercase = program(name).to_ascii_lowercase();
    match program(name) {
        "eval" => code_of("eval", &args.join(" "), depth, vars, origin),
        // What `trap` is given runs when the shell gets a signal or exits.
        "trap" => match args.iter().find(|arg| *arg != "--") {
            Some(code) if !code.starts_with('-') => code_of("trap", code, depth, vars, origin),
            _ => Reading::default(),
        },
        "su" => {
            let parsed = parse(
                args,
                "cgGsw",
                &[
                    "command",
                    "session-command",
                    "group",
                    "supp-group",
                    "shell",
                    "whitelist-environment",
                ],
            );
            let mut codes: Vec<&str> = parsed.values(&["c", "command", "session-command"]);
            // With none, the shell it starts reads its commands from its
            // input.
            if let (true, Input::Text(text)) = (codes.is_empty(), input) {
                codes.push(text);
            }
            let mut reading = Reading::default();
            for code in codes {
                merge(
                    &mut reading,
                    code_of("su", code, depth, &Variables::default(), &Origin::default()),
                );
            }
            reading
        }
        "ssh" => ssh(args, input, depth),
        "find" => find(args, depth, vars, origin),
        "." | "source" => match args.first() {
            Some(path) => script_of(program(name), path, Runner::Shell, depth),
            None => Reading::default(),
        },
        _ if matches!(
            lowercase.as_str(),
            "pwsh" | "powershell" | "pwsh.exe" | "powershell.exe"
        ) =>
        {
            super::powershell::invoked(args, depth)
        }
        _ if matches!(lowercase.as_str(), "cmd" | "cmd.exe") => {
            super::powershell::cmd_invoked(args, depth)
        }
        // `$0` in the code a shell is given is no script's.
        shell if SHELLS.contains(&lowercase.as_str()) => match shell_code(args, input) {
            Given::Code(code) => {
                let origin = Origin {
                    dir: origin.dir.clone(),
                    ..Origin::default()
                };
                code_of(shell, &code, depth, vars, &origin)
            }
            Given::Script(path) => script_of(shell, &path, Runner::Shell, depth),
            Given::Nothing => Reading::default(),
        },
        program_name => {
            let mut reading = Reading {
                writes: written(program_name, args),
                ..Reading::default()
            };
            if let Some(language) = language(program_name) {
                let runner = Runner::Interpreter(program_name.to_string());
                merge(
                    &mut reading,
                    match interpreted(language, args, input) {
                        // Code a program that makes text spells may be
                        // any; code with what another program prints in
                        // it is judged by what it spells around that.
                        Given::Code(text) if text.contains(SPELLED) => built(program_name),
                        Given::Code(text) => Reading {
                            code: vec![Code {
                                program: program_name.to_string(),
                                text: text.replace(BUILT, " "),
                                dir: String::new(),
                            }],
                            ..Reading::default()
                        },
                        Given::Script(path) => script_of(program_name, &path, runner, depth),
                        Given::Nothing => Reading::default(),
                    },
                );
            } else if reading.writes.is_empty() && program_name.len() < name.len() {
                // A program named by its path may be a script.
                merge(
                    &mut reading,
                    script_of(program_name, name, Runner::Program, depth),
                );
            }
            reading
        }
    }
}

/// What a command reads on its input, as far as the line spells it.
#[derive(Clone, Copy)]
pub(super) enum Input<'a> {
    /// Nothing the line spells.
    Unknown,
    /// Text: a here-document, a here-string, or what `echo` pipes.
    Text(&'a str),
    /// A file redirected into it with `<`.
    File(&'a str),
}

impl<'a> Input<'a> {
    pub(super) fn text(self) -> Option<&'a str> {
        match self {
            Input::Text(text) => Some(text),
            _ => None,
        }
    }
}
