//! Where a function's body is in its text: the brace that opens the block
//! the last brace closes, past comments, strings and characters.

/// The bytes of `text` at which the brace that closes it, its last
/// character, and the brace that opens it are; `None` when it does not end
/// with a closing brace or its braces do not pair.
pub(super) fn body(text: &str) -> Option<(usize, usize)> {
    let close = text.len().checked_sub(1)?;
    if !text.ends_with('}') {
        return None;
    }
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let at = |i: usize| chars.get(i).map(|&(_, c)| c);
    let mut open = Vec::new();
    let mut i = 0;
    while let Some(c) = at(i) {
        match c {
            '/' if at(i + 1) == Some('/') => {
                while at(i).is_some_and(|c| c != '\n') {
                    i += 1;
                }
            }
            '/' if at(i + 1) == Some('*') => {
                let mut depth = 0;
                loop {
                    match (at(i)?, at(i + 1)) {
                        ('/', Some('*')) => (depth, i) = (depth + 1, i + 2),
                        ('*', Some('/')) => {
                            (depth, i) = (depth - 1, i + 2);
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => i += 1,
                    }
                }
                continue;
            }
            '"' => i = quoted(&chars, i + 1, '"')?,
            '\'' if at(i + 1) == Some('\\') => i = quoted(&chars, i + 1, '\'')?,
            '\'' if at(i + 2) == Some('\'') => i += 2,
            c if c == '_' || c.is_alphanumeric() => {
                let start = i;
                while at(i + 1).is_some_and(|c| c == '_' || c.is_alphanumeric()) {
                    i += 1;
                }
                let word: String = chars[start..=i].iter().map(|&(_, c)| c).collect();
                if matches!(word.as_str(), "r" | "br" | "cr") {
                    let mut hashes = 0;
                    while at(i + 1 + hashes) == Some('#') {
                        hashes += 1;
                    }
                    if at(i + 1 + hashes) == Some('"') {
                        i = raw(&chars, i + 2 + hashes, hashes)?;
                    }
                }
            }
            '{' => open.push(i),
            '}' => {
                let opened = open.pop()?;
                if chars[i].0 == close {
                    return open.is_empty().then_some((chars[opened].0, close));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// The index of the `end` that closes what starts at `i`, past escapes.
fn quoted(chars: &[(usize, char)], mut i: usize, end: char) -> Option<usize> {
    loop {
        match chars.get(i)?.1 {
            '\\' => i += 2,
            c if c == end => return Some(i),
            _ => i += 1,
        }
    }
}

/// The index of the last `#` that closes a raw string starting at `i`.
fn raw(chars: &[(usize, char)], mut i: usize, hashes: usize) -> Option<usize> {
    loop {
        if chars.get(i)?.1 == '"'
            && (1..=hashes).all(|n| chars.get(i + n).is_some_and(|&(_, c)| c == '#'))
        {
            return Some(i + hashes);
        }
        i += 1;
    }
}
