//! Which lines of a class run as it is initialized, as `javap -p -l` shows
//! them: those of its static initializer, `static {}`, and of the lambdas
//! it makes, `lambda$static$N`. PIT's filter `FSTATI` leaves their code
//! out.

/// The runs of lines, first and last, of the static initializers and the
/// lambdas they make, of each class `javap -p -l` printed as `text`.
pub fn initialized(text: &str) -> Vec<(u32, u32)> {
    let mut runs = Vec::new();
    let mut lines: Option<Vec<u32>> = None;
    for line in text.lines() {
        let trimmed = line.trim();
        // A member is declared two spaces in, ending with `;`.
        if line.starts_with("  ") && !line.starts_with("   ") && trimmed.ends_with(';') {
            close(lines.take(), &mut runs);
            let initializes = trimmed == "static {};" || trimmed.contains(" lambda$static$");
            lines = initializes.then(Vec::new);
        } else if line == "}" {
            close(lines.take(), &mut runs);
        } else if let Some(lines) = lines.as_mut() {
            let number: Option<u32> = trimmed
                .strip_prefix("line ")
                .and_then(|rest| rest.split_once(':'))
                .and_then(|(number, _)| number.parse().ok());
            lines.extend(number);
        }
    }
    close(lines, &mut runs);
    runs
}

/// The run of `lines`, of a member that initializes, added to `runs`.
fn close(lines: Option<Vec<u32>>, runs: &mut Vec<(u32, u32)>) {
    let lines = lines.unwrap_or_default();
    if let (Some(&first), Some(&last)) = (lines.iter().min(), lines.iter().max()) {
        runs.push((first, last));
    }
}

#[cfg(test)]
mod tests {
    use super::initialized;

    const JAVAP: &str = "Compiled from \"Rules.java\"
public interface a.Rules {
  public static final a.Rules ADULT;

  public abstract boolean test(int);

  private static boolean lambda$static$1(int);
    LineNumberTable:
      line 10: 0
      line 12: 9
    LocalVariableTable:
      Start  Length  Slot  Name   Signature
          0      18     0   age   I

  public static boolean plain(int);
    LineNumberTable:
      line 20: 0

  private boolean lambda$new$0(int);
    LineNumberTable:
      line 30: 0

  static {};
    LineNumberTable:
      line 7: 0
      line 9: 8
}
Compiled from \"Limits.java\"
public final class a.Limits {
  static {};
    LineNumberTable:
      line 40: 0
}
";

    #[test]
    fn the_lines_of_static_initializers_and_their_lambdas_are_told() {
        assert_eq!(initialized(JAVAP), [(10, 12), (7, 9), (40, 40)]);
        assert_eq!(
            initialized("  static {};\n    LineNumberTable:\n      line 3: 0"),
            [(3, 3)]
        );
        assert!(initialized("  static {};\n}\n").is_empty());
        assert!(initialized("").is_empty());
    }
}
