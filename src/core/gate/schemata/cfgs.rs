//! Which `cfg`s hold each place of a Rust file, read from its text: the
//! predicate of each `#[cfg]` holds over what the attribute is on, that of
//! each `#![cfg]` over what it is in, and that of `if cfg!(..)` over its
//! block, its negation over its `else`. The compiler leaves code out, or
//! never runs it, where one is false. Where the text does not tell, what
//! an attribute is on ends early, so a place is held by fewer, not more.

use super::lex::{tokens, Kind, Token};

/// The `cfg`s of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Cfgs {
    /// Each predicate, and the bytes from which and up to which it holds.
    held: Vec<(usize, usize, String)>,
    /// Whether one holds the whole file: a `#![cfg]` outside any item.
    pub(super) whole: bool,
}

impl Cfgs {
    /// The predicates that hold at the byte `at`, outermost first, each
    /// once.
    pub(super) fn at(&self, at: usize) -> Vec<String> {
        let mut held: Vec<&(usize, usize, String)> = self
            .held
            .iter()
            .filter(|&&(from, to, _)| from <= at && at < to)
            .collect();
        held.sort_by_key(|&&(from, _, _)| from);
        let mut out: Vec<String> = Vec::new();
        for (_, _, predicate) in held {
            if !out.contains(predicate) {
                out.push(predicate.clone());
            }
        }
        out
    }
}

/// The `cfg`s of the Rust file `text`; `None` when its tokens do not pair.
pub(super) fn cfgs(text: &str) -> Option<Cfgs> {
    let tokens = tokens(text)?;
    let read = Read {
        text,
        tokens: &tokens,
    };
    let mut cfgs = Cfgs {
        held: Vec::new(),
        whole: false,
    };
    let mut within: Vec<usize> = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        while within.last().is_some_and(|&open| read.close(open) < i) {
            within.pop();
        }
        if let Some((predicate, after, inner)) = read.attribute(i) {
            let to = match (inner, within.last()) {
                (true, Some(&open)) => tokens[read.close(open)].start,
                (true, None) => {
                    cfgs.whole = true;
                    text.len()
                }
                (false, _) => read.element(read.past_attributes(after)),
            };
            cfgs.held.push((token.start, to, predicate));
        } else if let Some((predicate, block)) = read.cfg_if(i) {
            let close = read.close(block);
            cfgs.held
                .push((tokens[block].start, tokens[close].end, predicate.clone()));
            if read.word(close + 1, "else") {
                let to = read.chain(close + 1);
                cfgs.held
                    .push((tokens[close + 1].start, to, format!("not({predicate})")));
            }
        }
        if matches!(token.kind, Kind::Open(..)) {
            within.push(i);
        }
    }
    Some(cfgs)
}

/// The words that begin an item or a `let`, which end at a `;` or at a
/// block, not at a `,` that may be between `<` and `>`.
const ITEMS: [&str; 16] = [
    "fn",
    "impl",
    "struct",
    "enum",
    "trait",
    "mod",
    "union",
    "type",
    "extern",
    "macro_rules",
    "use",
    "const",
    "static",
    "unsafe",
    "async",
    "let",
];

/// A file's text and tokens, read.
struct Read<'a> {
    text: &'a str,
    tokens: &'a [Token],
}

impl Read<'_> {
    fn kind(&self, i: usize) -> Option<Kind> {
        self.tokens.get(i).map(|token| token.kind)
    }

    fn word(&self, i: usize, word: &str) -> bool {
        self.kind(i) == Some(Kind::Word)
            && &self.text[self.tokens[i].start..self.tokens[i].end] == word
    }

    fn punct(&self, i: usize, c: char) -> bool {
        self.kind(i) == Some(Kind::Punct(c))
    }

    /// The index of the token that closes the one at `i`, which opens.
    fn close(&self, i: usize) -> usize {
        match self.kind(i) {
            Some(Kind::Open(_, close)) => close,
            _ => i,
        }
    }

    fn opens(&self, i: usize, c: char) -> bool {
        matches!(self.kind(i), Some(Kind::Open(open, _)) if open == c)
    }

    /// What is between the parentheses opening at `i`, as written.
    fn inside(&self, i: usize) -> String {
        let close = self.close(i);
        self.text[self.tokens[i].end..self.tokens[close].start]
            .trim()
            .to_string()
    }

    /// The predicate of the `#[cfg(..)]` or `#![cfg(..)]` at `i`, the
    /// index past it, and whether it is inner.
    fn attribute(&self, i: usize) -> Option<(String, usize, bool)> {
        if !self.punct(i, '#') {
            return None;
        }
        let inner = self.punct(i + 1, '!');
        let bracket = if inner { i + 2 } else { i + 1 };
        let parens = bracket + 2;
        let whole = self.opens(bracket, '[')
            && self.word(bracket + 1, "cfg")
            && self.opens(parens, '(')
            && self.close(parens) + 1 == self.close(bracket);
        whole.then(|| (self.inside(parens), self.close(bracket) + 1, inner))
    }

    /// The index of the first token at or past `i` that is no outer
    /// attribute.
    fn past_attributes(&self, mut i: usize) -> usize {
        while self.punct(i, '#') && self.opens(i + 1, '[') {
            i = self.close(i + 1) + 1;
        }
        i
    }

    /// Where what starts at the token `i` ends, in bytes: an item at its
    /// `;` or its block, anything else at a `,` or `;` too; a block ends
    /// it unless what follows goes on with it; and what it is in ends it.
    fn element(&self, start: usize) -> usize {
        let mut first = start;
        if self.word(first, "pub") {
            first += 1;
            if self.opens(first, '(') {
                first = self.close(first) + 1;
            }
        }
        let item = ITEMS.iter().any(|word| self.word(first, word));
        let mut i = start;
        loop {
            let Some(token) = self.tokens.get(i) else {
                return self.text.len();
            };
            match token.kind {
                Kind::Open('{', close) if !self.goes_on(close + 1) => {
                    return self.tokens[close].end
                }
                Kind::Open(_, close) => i = close + 1,
                Kind::Close => return token.start,
                Kind::Punct(';') => return token.end,
                Kind::Punct(',') if !item => return token.end,
                _ => i += 1,
            }
        }
    }

    /// Whether the token at `i`, after a block, goes on with what the
    /// block is in: `else`, `=>`, `.`, `?` or `as`.
    fn goes_on(&self, i: usize) -> bool {
        let arrow = self.punct(i, '=')
            && self.punct(i + 1, '>')
            && self.tokens[i].end == self.tokens[i + 1].start;
        arrow
            || self.word(i, "else")
            || self.word(i, "as")
            || self.punct(i, '.')
            || self.punct(i, '?')
    }

    /// The predicate of `if cfg!(..) {` or `if !cfg!(..) {` at `i`, and
    /// the index of the brace that opens its block.
    fn cfg_if(&self, i: usize) -> Option<(String, usize)> {
        if !self.word(i, "if") {
            return None;
        }
        let not = self.punct(i + 1, '!');
        let at = if not { i + 2 } else { i + 1 };
        if !(self.word(at, "cfg") && self.punct(at + 1, '!') && self.opens(at + 2, '(')) {
            return None;
        }
        let block = self.close(at + 2) + 1;
        if !self.opens(block, '{') {
            return None;
        }
        let predicate = self.inside(at + 2);
        Some(match not {
            true => (format!("not({predicate})"), block),
            false => (predicate, block),
        })
    }

    /// Where the chain of `else`s from the one at `i` ends, in bytes: past
    /// the block of the last; at the `else` itself when it is no chain.
    fn chain(&self, mut i: usize) -> usize {
        loop {
            let mut block = i + 1;
            if self.word(block, "if") {
                block += 1;
                while !self.opens(block, '{') {
                    match self.kind(block) {
                        Some(Kind::Open(_, close)) => block = close + 1,
                        Some(Kind::Close) | None => return self.tokens[i].end,
                        Some(_) => block += 1,
                    }
                }
            }
            if !self.opens(block, '{') {
                return self.tokens[i].end;
            }
            let close = self.close(block);
            if !self.word(close + 1, "else") {
                return self.tokens[close].end;
            }
            i = close + 1;
        }
    }
}

#[cfg(test)]
mod tests;
