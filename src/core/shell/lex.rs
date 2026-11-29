//! Splitting a command into tokens the way `sh` does.

mod nested;
mod quoted;
mod redirect;
mod tokens;

use super::tables::KEYWORDS;

use nested::substitutions;
pub(super) use tokens::tokens;

/// A word as the line spells it, its quotes taken away, with the commands
/// substituted in it: what each prints goes at its byte offset in `text`,
/// worked out where the word is used, with the variables set by then.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Word {
    pub(super) text: String,
    pub(super) printed: Vec<(usize, String)>,
}

impl Word {
    /// What the command `inner` prints goes here.
    fn print(&mut self, inner: &[char]) {
        self.printed.push((self.text.len(), inner.iter().collect()));
    }

    /// `${..}` as written, a variable this reader puts in or leaves
    /// unknown; the commands substituted in it still run.
    fn expansion(&mut self, expansion: &[char], out: &mut Vec<Token>) {
        out.extend(
            substitutions(&expansion[2..expansion.len() - 1], 0)
                .into_iter()
                .map(Token::Nested),
        );
        self.text.extend(expansion);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Token {
    Word(Word),
    /// `|`: the next command reads this one's output.
    Pipe,
    /// `&&`: the next command runs only if this one succeeded.
    And,
    /// `;`, `||`, `&` or a newline.
    Break,
    /// `(`: a subshell, whose `cd` and variables stay inside it.
    Open,
    /// `)`.
    Close,
    /// `>`, `>>`, `>|`, `2>`, `&>`, `>&`, `<>`: the next word is written.
    WriteTo,
    /// `<`: the next word is the command's input, only read.
    ReadFrom,
    /// `<<<`: the next word is the command's input.
    HereString,
    /// A here-document's body: the command's input.
    Input(String),
    /// A command substituted in a word, an arithmetic expression or a
    /// here-document body, to be read on its own.
    Nested(String),
    /// `<(`: a nested command whose output the command around it reads,
    /// as a file the shell names.
    Feeds,
    /// `;;`, `;&` or `;;&`: the end of a branch of a `case`, where its
    /// next patterns start; elsewhere, as `;`.
    CaseEnd,
}

/// Whether a word ends where a command can start: after an operator or a
/// reserved word such as `if`, where `[[` opens a test.
fn starts_command(out: &[Token]) -> bool {
    match out
        .iter()
        .rev()
        .find(|token| !matches!(token, Token::Nested(_)))
    {
        None => true,
        Some(Token::Word(word)) => {
            word.printed.is_empty() && KEYWORDS.contains(&word.text.as_str())
        }
        Some(token) => matches!(
            token,
            Token::Pipe | Token::And | Token::Break | Token::Open | Token::Close | Token::CaseEnd
        ),
    }
}

pub(super) fn is_word(token: &Token) -> bool {
    matches!(token, Token::Word(_))
}

#[cfg(test)]
mod tests;
