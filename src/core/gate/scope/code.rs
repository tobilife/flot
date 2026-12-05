//! Rust's code without its comments and literals: what an attribute can be
//! in.

/// What the characters read so far are in.
#[derive(Clone, Copy)]
enum In {
    Code,
    /// A line comment, to the end of its line.
    Line,
    /// Block comments, this many deep: they nest.
    Block(u32),
    /// A string or byte string.
    Str,
    /// A raw string, closed by `"` and this many `#`.
    Raw(usize),
}

/// `text`, Rust, with each comment and each string, byte string, raw
/// string and character literal a space, so what is found in it is code.
/// Each character is read once, in order.
pub(super) fn code(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::with_capacity(text.len());
    let (mut state, mut skip) = (In::Code, 0);
    for (at, &c) in chars.iter().enumerate() {
        if skip > 0 {
            skip -= 1;
            continue;
        }
        let next = chars.get(at + 1).copied();
        state = match state {
            In::Code => {
                let after_word = at > 0 && word(chars[at - 1]);
                let raw = (!after_word).then(|| raw(&chars[at..])).flatten();
                let (opened, skipped) = match (c, next) {
                    ('/', Some('/')) => (In::Line, 0),
                    ('/', Some('*')) => (In::Block(1), 1),
                    ('"', _) => (In::Str, 0),
                    ('\'', _) => (In::Code, char_len(&chars[at..])),
                    _ => match raw {
                        Some((opening, hashes)) => (In::Raw(hashes), opening - 1),
                        None => {
                            out.push(c);
                            continue;
                        }
                    },
                };
                out.push(' ');
                skip = skipped;
                opened
            }
            In::Line if c == '\n' => {
                out.push('\n');
                In::Code
            }
            In::Line => In::Line,
            In::Block(depth) => match (c, next) {
                ('/', Some('*')) => {
                    skip = 1;
                    In::Block(depth + 1)
                }
                ('*', Some('/')) => {
                    skip = 1;
                    if depth == 1 {
                        In::Code
                    } else {
                        In::Block(depth - 1)
                    }
                }
                _ => In::Block(depth),
            },
            In::Str => match c {
                '\\' => {
                    skip = 1;
                    In::Str
                }
                '"' => In::Code,
                _ => In::Str,
            },
            In::Raw(hashes) => {
                let closing = chars.get(at + 1..at + 1 + hashes);
                if c == '"' && closing.is_some_and(|h| h.iter().all(|&c| c == '#')) {
                    skip = hashes;
                    In::Code
                } else {
                    In::Raw(hashes)
                }
            }
        };
    }
    out
}

/// How many characters open the raw string `rest` starts with, as
/// `r#"` or `br"`, and how many `#` close it; `None` when it starts none.
fn raw(rest: &[char]) -> Option<(usize, usize)> {
    let r = usize::from(rest[0] == 'b');
    if rest.get(r) != Some(&'r') {
        return None;
    }
    let hashes = rest[r + 1..].iter().take_while(|&&c| c == '#').count();
    (rest.get(r + 1 + hashes) == Some(&'"')).then_some((r + 2 + hashes, hashes))
}

/// How many characters follow the `'` `rest` starts with in its character
/// literal, its closing `'` among them; none for a lifetime or a label.
fn char_len(rest: &[char]) -> usize {
    match rest.get(1) {
        Some('\\') => {
            let close = rest
                .get(3..)
                .and_then(|r| r.iter().position(|&c| c == '\''));
            close.map_or(rest.len(), |close| close + 3)
        }
        Some(_) if rest.get(2) == Some(&'\'') => 2,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::code;

    #[test]
    fn comments_and_literals_are_left_out() {
        for (text, left) in [
            ("a // b\nc", "a  \nc"),
            ("a /* b /* c */ d */ e", "a   e"),
            ("a /* b */ c /* d */", "a   c  "),
            ("a /* open", "a  "),
            (r#"a "b \" c" d"#, "a   d"),
            (r#"a "open"#, "a  "),
            ("a r#\"b \" c\"# d", "a   d"),
            ("a r##\"b \"# c\"## d", "a   d"),
            ("r\"b\" c", "  c"),
            ("a r\"\" b", "a   b"),
            ("a br\"b\" c", "a   c"),
            ("a b\"b\" c", "a b  c"),
            ("a r\"open", "a  "),
            ("a r#\"b\"", "a  "),
            ("for r in x", "for r in x"),
            ("bar\"x\"", "bar "),
            ("a_r\"b\" c", "a_r  c"),
            ("'\"' a \"b\"", "  a  "),
            ("'\\'' a", "  a"),
            ("'\\u{1F600}' a", "  a"),
            ("'\\", " "),
            ("fn f<'a>(x: &'a str)", "fn f< a>(x: & a str)"),
            ("'outer: loop", " outer: loop"),
        ] {
            assert_eq!(code(text), left, "{text}");
        }
    }
}
