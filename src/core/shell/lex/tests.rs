//! Tests of the tokens a line is split into: redirections and
//! here-documents, quotes and escapes, substitutions and operators.

use super::super::Origin;
use super::*;

mod quotes;
mod redirections;

fn lexed(line: &str) -> Vec<Token> {
    tokens(line, &Origin::default())
}

fn word(text: &str) -> Token {
    Token::Word(Word {
        text: text.to_string(),
        printed: Vec::new(),
    })
}

/// A word with what commands substituted in it print, at their offsets.
fn printing(text: &str, printed: &[(usize, &str)]) -> Token {
    Token::Word(Word {
        text: text.to_string(),
        printed: printed
            .iter()
            .map(|(at, inner)| (*at, inner.to_string()))
            .collect(),
    })
}

fn nested(command: &str) -> Token {
    Token::Nested(command.to_string())
}
