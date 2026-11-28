//! Tests of reading a shell command line for what it writes and runs,
//! with the helper they share.

use super::read;

mod commands;
mod expansion;
mod handed;
mod paths;
mod probe;
mod syntax;
mod writers;

fn writes(command: &str) -> Vec<String> {
    read(command).writes
}
