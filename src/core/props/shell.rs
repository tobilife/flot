use proptest::prelude::*;

use crate::core::shell::{read, read_at, Origin};

/// A file name no shell changes and no reader takes for an option, `.` or
/// `..`.
fn name() -> impl Strategy<Value = String> {
    "[A-Za-z0-9][A-Za-z0-9_.:]{0,11}"
}

proptest! {
    /// 0.2.9: in a script read from disk, `X0` inside double quotes was
    /// taken for `$0` (`"v1.0"` was read as `v1<script>`).
    #[test]
    fn a_zero_in_double_quotes_is_a_zero(text in name()) {
        let origin = Origin {
            zero: Some("/work/check.sh".into()),
            ..Origin::default()
        };
        let quoted = format!("rm \"{text}\"");
        prop_assert_eq!(read_at(&quoted, 0, &origin).writes, [text.clone()]);
        prop_assert_eq!(read_at(&format!("rm {text}"), 0, &origin).writes, [text]);
    }

    /// 0.2.8: a backslash in double quotes before what it does not escape
    /// was dropped (`rm "C:\Users\me\check.sh"` was read as
    /// `C:Usersmecheck.sh`); before `$`, `` ` ``, `"` or `\` it escapes.
    #[test]
    fn a_backslash_in_double_quotes_is_kept_before_what_it_does_not_escape(
        a in name(),
        b in "[A-Za-z0-9_.:]{1,8}",
        escaped in prop::sample::select(vec!['$', '`', '"', '\\']),
    ) {
        prop_assert_eq!(read(&format!("rm \"{a}\\{b}\"")).writes, [format!("{a}\\{b}")]);
        prop_assert_eq!(read(&format!("rm \"{a}\\{escaped}{b}\"")).writes, [format!("{a}{escaped}{b}")]);
    }

    /// 0.2.9: text was taken for a command: `timeout 5 echo flot gc`.
    #[test]
    fn what_echo_prints_is_not_a_command(
        words in prop::collection::vec(
            prop::sample::select(vec!["flot", "gc", "rm", "-rf", "git", "push", "--force", "tests", "sh", "-c"]),
            0..8,
        ),
        wrapped in any::<bool>(),
    ) {
        let line = format!("{}echo {}", if wrapped { "timeout 5 " } else { "" }, words.join(" "));
        let reading = read(&line);
        prop_assert!(reading.writes.is_empty(), "{:?}", reading.writes);
        for command in &reading.commands {
            prop_assert_eq!(command.words.first().map(String::as_str), Some("echo"));
        }
    }

    /// 0.2.8: an apostrophe in a `#` comment hid the commands after it
    /// (`git reset --hard # Might nuke`).
    #[test]
    fn a_comment_hides_nothing_after_its_line(comment in "[ -~]{0,24}", target in name()) {
        let reading = read(&format!("true # {comment}\nrm {target}"));
        prop_assert_eq!(reading.writes, [target]);
    }
}
