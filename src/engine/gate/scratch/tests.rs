//! Removing a directory of the gate's own: tried again while a stopped
//! process's files are still open.

use std::io::{Error, ErrorKind};
use std::path::Path;

use super::removed;

mod checkout;

/// What removing came to, how many times it was tried and how many times
/// it waited, when removing fails `failing` times with `kind` first.
fn tried(tries: usize, failing: usize, kind: ErrorKind) -> (bool, usize, usize) {
    let (mut removes, mut waits) = (0, 0);
    let gone = removed(
        Path::new("held"),
        tries,
        &mut |_| {
            removes += 1;
            match removes > failing {
                true => Ok(()),
                false => Err(Error::from(kind)),
            }
        },
        &mut || waits += 1,
    );
    (gone, removes, waits)
}

#[test]
fn a_directory_still_held_is_removed_once_it_is_let_go() {
    let held = ErrorKind::PermissionDenied;
    assert_eq!(tried(5, 2, held), (true, 3, 2));
    assert_eq!(tried(5, 0, held), (true, 1, 0));
}

#[test]
fn a_directory_held_past_the_tries_is_given_up_and_one_gone_is_removed() {
    let held = ErrorKind::PermissionDenied;
    assert_eq!(tried(3, 9, held), (false, 3, 2));
    assert_eq!(tried(1, 9, held), (false, 1, 0));
    assert_eq!(tried(3, 9, ErrorKind::NotFound), (true, 1, 0));
}

#[test]
fn what_a_directory_holds_is_removed_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let made = dir.path().join("made");
    std::fs::create_dir_all(made.join("deep")).unwrap();
    std::fs::write(made.join("deep").join("file"), "x").unwrap();
    super::remove(&made);
    assert!(!made.exists());
}
