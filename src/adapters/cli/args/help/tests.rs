use super::*;

mod shown;

/// What `args` would print as help, as plain text.
fn help(args: &[&str]) -> String {
    let error = command()
        .try_get_matches_from(args)
        .expect_err("help is shown as an error");
    assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);
    error.to_string()
}

#[test]
fn every_command_is_listed_in_one_group_of_the_help() {
    let command = command();
    let mut listed: Vec<&str> = GROUPS
        .iter()
        .flat_map(|(_, names)| names.to_vec())
        .collect();
    listed.sort_unstable();
    let mut commands: Vec<&str> = command.get_subcommands().map(Command::get_name).collect();
    commands.sort_unstable();
    assert_eq!(listed, commands);
}

#[test]
fn the_top_level_help_groups_its_commands_one_line_each_and_names_the_docs() {
    let top = help(&["flot", "--help"]);
    let commands: Vec<&str> = top
        .split("Options:")
        .next()
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("  "))
        .collect();
    assert_eq!(commands.len(), command().get_subcommands().count(), "{top}");
    for line in commands {
        assert!(line.len() <= 80, "{line}");
    }
    for (group, names) in GROUPS {
        let at = top.find(&format!("\n{group}:\n")).expect(group);
        assert!(
            top[at..].contains(&format!("\n  {:<7}  ", names[0])),
            "{top}"
        );
    }
    assert!(top.contains("\n  run      Execute the flow and record receipts\n"));
    assert!(top.contains(&format!(
        "Docs: https://github.com/tobilife/flot/blob/v{}/docs/cli.md",
        env!("CARGO_PKG_VERSION")
    )));
    // A command's own help still says all of it.
    assert!(help(&["flot", "doctor", "--help"]).contains("Exits 1 when one fails."));
}

#[test]
fn every_option_says_what_it_does() {
    let mut pending = vec![command()];
    while let Some(mut command) = pending.pop() {
        command.build();
        for arg in command.get_arguments() {
            if arg.is_positional() || arg.is_hide_set() {
                continue;
            }
            assert!(
                arg.get_help().is_some(),
                "`{} --{}` has no help",
                command.get_name(),
                arg.get_id()
            );
        }
        pending.extend(command.get_subcommands().cloned());
    }
    let run = help(&["flot", "run", "--help"]);
    assert!(run.contains("--only <STEP>"), "{run}");
    assert!(run.contains("The run is then partial"), "{run}");
}

#[test]
fn the_gate_shows_no_flow_file_and_points_to_its_policy() {
    for args in [
        &["flot", "gate", "--help"][..],
        &["flot", "gate", "verify", "--help"],
        &["flot", "gate", "report", "--help"],
    ] {
        let help = help(args);
        assert!(!help.contains("--file"), "{help}");
        assert!(help.contains("--json"), "{help}");
    }
    assert!(help(&["flot", "gate", "--help"]).contains("/docs/gate.md#the-policy"));
    assert!(help(&["flot", "run", "--help"]).contains("-f, --file <FILE>"));
    // Given anyway, it reaches the command line, which refuses it.
    for args in [
        &["flot", "gate", "-f", "flot.toml"][..],
        &["flot", "gate", "report", "r.json", "--markdown", "-f", "x"],
        &["flot", "-f", "flot.toml", "gate"],
    ] {
        let cli = Cli::from_arg_matches(&command().try_get_matches_from(args).unwrap()).unwrap();
        assert!(cli.file.is_some(), "{args:?}");
    }
}
