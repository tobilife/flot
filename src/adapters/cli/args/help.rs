//! How the command line is read and shown as a whole: the top-level help
//! with its commands in groups, where the docs are, and `-f` kept off
//! `flot gate`, which reads no flow.

use std::path::PathBuf;

use clap::{Arg, Command, CommandFactory, FromArgMatches};

use super::Cli;

/// The docs of the release being built.
macro_rules! docs {
    ($page:literal) => {
        concat!(
            env!("CARGO_PKG_REPOSITORY"),
            "/blob/v",
            env!("CARGO_PKG_VERSION"),
            "/docs/",
            $page
        )
    };
}

/// What the top-level help ends with.
pub(super) const AFTER_HELP: &str = concat!(
    "Each command says more with `flot COMMAND --help`.\nDocs: ",
    docs!("cli.md")
);

/// What `flot gate --help` ends with.
pub(super) const GATE_AFTER_HELP: &str =
    concat!("The policy's keys: ", docs!("gate.md#the-policy"));

/// The commands the top-level help lists, in groups, in this order.
pub(super) const GROUPS: &[(&str, &[&str])] = &[
    ("Getting started", &["init", "plan", "run", "doctor"]),
    (
        "Reading runs",
        &[
            "show", "explain", "verify", "log", "diff", "runs", "search", "flaky", "receipt", "cat",
        ],
    ),
    (
        "Sharing runs",
        &["sign", "bundle", "import", "push", "pull", "key", "trust"],
    ),
    ("Agents", &["guard", "mcp"]),
    ("Judging a change, with no flow", &["gate"]),
    ("Keeping the store", &["gc"]),
];

/// The command line, read as [`command`] defines it.
pub(in super::super) fn parse() -> Result<Cli, clap::Error> {
    let mut matches = command().try_get_matches()?;
    Cli::from_arg_matches_mut(&mut matches).map_err(|error| error.format(&mut command()))
}

/// The command line's grammar, with the top level's commands in groups.
/// `flot gate` and its subcommands take `-f` without showing it, so that
/// it is refused there rather than offered.
pub(super) fn command() -> Command {
    let command = Cli::command();
    let template = template(&command);
    command
        .help_template(template)
        .mut_subcommand("gate", |gate| {
            gate.arg(
                Arg::new("file")
                    .long("file")
                    .short('f')
                    .global(true)
                    .hide(true)
                    .value_parser(clap::value_parser!(PathBuf)),
            )
        })
}

/// The top-level help as clap lays it out, but with the commands in
/// [`GROUPS`], each with the first line of what it does.
fn template(command: &Command) -> String {
    let styles = command.get_styles();
    let (header, literal) = (styles.get_header(), styles.get_literal());
    let names = GROUPS.iter().flat_map(|(_, names)| names.iter());
    let width = names.map(|name| name.len()).max().unwrap_or(0);
    let mut listed = String::new();
    for (group, names) in GROUPS {
        listed.push_str(&format!("{header}{group}:{header:#}\n"));
        for name in *names {
            let about = command
                .find_subcommand(name)
                .and_then(Command::get_about)
                .map(ToString::to_string)
                .unwrap_or_default();
            listed.push_str(&format!("  {literal}{name:<width$}{literal:#}  {about}\n"));
        }
        listed.push('\n');
    }
    format!(
        "{{before-help}}{{about-with-newline}}\n{{usage-heading}} {{usage}}\n\n{listed}{header}Options:{header:#}\n{{options}}{{after-help}}"
    )
}

#[cfg(test)]
mod shown;
#[cfg(test)]
mod tests;
