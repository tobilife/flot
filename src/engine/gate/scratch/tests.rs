//! Removing a directory of the gate's own: tried again while a stopped
//! process's files are still open.

use std::io::{Error, ErrorKind};
use std::path::Path;
use std::time::{Duration, Instant};

use super::removed;

#[test]
fn a_directory_still_held_is_removed_once_it_is_let_go() {
    let mut tries = 0;
    let gone = removed(
        Path::new("held"),
        Instant::now() + Duration::from_secs(5),
        &mut |_| {
            tries += 1;
            match tries {
                3 => Ok(()),
                _ => Err(Error::from(ErrorKind::PermissionDenied)),
            }
        },
    );
    assert!(gone);
    assert_eq!(tries, 3);
}

#[test]
fn a_directory_held_past_the_time_is_given_up_and_one_gone_is_removed() {
    let mut tries = 0;
    let gone = removed(Path::new("held"), Instant::now(), &mut |_| {
        tries += 1;
        Err(Error::from(ErrorKind::PermissionDenied))
    });
    assert!(!gone);
    assert_eq!(tries, 1);
    let mut tries = 0;
    let gone = removed(Path::new("gone"), Instant::now(), &mut |_| {
        tries += 1;
        Err(Error::from(ErrorKind::NotFound))
    });
    assert!(gone);
    assert_eq!(tries, 1);
}

#[test]
fn what_a_directory_holds_is_removed_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let made = dir.path().join("made");
    std::fs::create_dir_all(made.join("deep")).unwrap();
    std::fs::write(made.join("deep").join("file"), "x").unwrap();
    super::remove(&made);
    assert!(!made.exists());
    super::remove(&made);
}
