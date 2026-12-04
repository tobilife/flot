//! What the gate tells its caller as it goes: each step as it starts, how
//! many mutants are tested at most every few seconds, and, once nothing was
//! told for a minute, the step it is at, so a gate that runs long is told
//! from one that hangs.

use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use crate::engine::gate::{Step, Told};

/// The least time between two counts of mutants tested, but for the last.
const COUNTS: Duration = Duration::from_secs(5);

/// The longest the gate is quiet: past it, it tells the step it is at.
const QUIET: Duration = Duration::from_secs(60);

/// Tells the caller's listener, when there is one, each step the gate
/// comes to, from any of its threads, one at a time.
pub(super) struct Teller<'a> {
    tell: Option<&'a Told<'a>>,
    started: Instant,
    counts: Duration,
    quiet: Duration,
    /// The step the gate is at, and when a step was last told.
    last: Mutex<(Option<Step>, Instant)>,
}

/// Of a count of mutants tested, its engine, and whether it is the last.
fn count(step: &Step) -> Option<(std::mem::Discriminant<Step>, bool)> {
    match step {
        Step::Schemata { done, of, .. } | Step::CargoMutants { done, of } => {
            Some((std::mem::discriminant(step), done >= of))
        }
        _ => None,
    }
}

impl<'a> Teller<'a> {
    /// Telling `tell` of a gate that started at `started`.
    pub(super) fn new(tell: Option<&'a Told<'a>>, started: Instant) -> Self {
        Teller {
            tell,
            started,
            counts: COUNTS,
            quiet: QUIET,
            last: Mutex::new((None, started)),
        }
    }

    /// Tell `step`: a count of mutants tested only when it is the last, or
    /// the count told before it is not of its engine or long enough ago.
    pub(super) fn tell(&self, step: &Step) {
        let Some(tell) = self.tell else {
            return;
        };
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Instant::now();
        let soon = match (count(step), last.0.as_ref().and_then(count)) {
            (Some((engine, false)), Some((was, _))) => {
                engine == was && now.duration_since(last.1) < self.counts
            }
            _ => false,
        };
        last.0 = Some(step.clone());
        if !soon {
            last.1 = now;
            tell(step);
        }
    }

    /// Tell the step the gate is at, when nothing was told for long.
    fn beat(&self) {
        let Some(tell) = self.tell else {
            return;
        };
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Instant::now();
        if let (Some(step), true) = (last.0.clone(), now.duration_since(last.1) >= self.quiet) {
            last.1 = now;
            tell(&Step::Still {
                step: Box::new(step),
                secs: now.duration_since(self.started).as_secs(),
            });
        }
    }

    /// What `work` comes to, the step it is at told while it is quiet.
    pub(super) fn beating<T>(&self, work: impl FnOnce() -> T) -> T {
        if self.tell.is_none() {
            return work();
        }
        let (finished, wait) = mpsc::channel::<()>();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) =
                    wait.recv_timeout(Duration::from_millis(100))
                {
                    self.beat();
                }
            });
            let done = work();
            drop(finished);
            done
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_told_every_so_often_and_a_quiet_gate_tells_where_it_is() {
        let heard = Mutex::new(Vec::new());
        let listen = |step: &Step| heard.lock().unwrap().push(step.to_string());
        let mut teller = Teller::new(Some(&listen), Instant::now());
        (teller.counts, teller.quiet) = (Duration::from_millis(300), Duration::from_millis(500));
        let count = |done| Step::Schemata {
            done,
            of: 4,
            caught: done,
        };
        teller.beating(|| {
            teller.tell(&Step::Unmutated);
            // The first count of an engine, then none until the time has
            // passed, but for the last.
            teller.tell(&count(1));
            teller.tell(&count(2));
            std::thread::sleep(Duration::from_millis(350));
            teller.tell(&count(3));
            teller.tell(&count(4));
            teller.tell(&Step::CargoMutants { done: 0, of: 1 });
            teller.tell(&Step::CargoMutants { done: 1, of: 1 });
            std::thread::sleep(Duration::from_millis(900));
        });
        let heard = heard.into_inner().unwrap();
        assert_eq!(
            heard[..6],
            [
                "baseline  the tests run unmutated on the schemata",
                "mutants  1/4 on the schemata, 1 caught",
                "mutants  3/4 on the schemata, 3 caught",
                "mutants  4/4 on the schemata, 4 caught",
                "cargo-mutants  1 mutant, the tests unmutated first",
                "cargo-mutants  1/1",
            ]
        );
        // Quiet, it told the step it was at, and how long the gate had run.
        assert!(heard.len() >= 7, "{heard:?}");
        assert!(
            heard[6..]
                .iter()
                .all(|line| line.starts_with("cargo-mutants  1/1, ") && line.ends_with(" s in")),
            "{heard:?}"
        );
        // No listener, nothing runs to tell it.
        assert_eq!(Teller::new(None, Instant::now()).beating(|| 7), 7);
    }
}
