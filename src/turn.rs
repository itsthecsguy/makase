//! One process at a time reads the names into the model.
//!
//! The model reads every installed theme and font before it can answer, which
//! takes seconds when there are hundreds. The background service does that
//! ahead of time, and a text box opened in the meantime needs the same. Two
//! that read at once take twice as long and more. So whoever reads holds a
//! lock, and has saved what it read by the time it lets go. The next one goes
//! on from there.
//!
//! A request does not wait for the service, which may run on fewer threads. It
//! says that it wants the lock, by holding a second one, and the service stops,
//! saves and lets go. It goes on when the request is through, in case the box
//! was closed before that. A service that comes second waits in the same way.
//! The kernel drops the locks of a process that ends in any way, so none is
//! ever left behind. Where there are no locks, each one reads for itself.

// A build without the model reads nothing.
#![cfg_attr(not(feature = "llama"), allow(dead_code))]

use crate::cache;
use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

/// After this long a request reads the names itself, whoever holds the lock.
/// It may be a `makase ask` that was suspended in a terminal.
const PATIENCE: Duration = Duration::from_secs(10);

/// Held while the names are read, and let go when it is dropped.
pub struct Turn {
    reading: File,
    wanted: File,
}

/// What the background service finds when it comes to read.
pub enum Found {
    /// Nobody reads. Without a turn there are no locks on this disk.
    Free(Option<Turn>),
    /// Somebody read, and is through or gone by now.
    Waited,
}

impl Turn {
    /// For a request. `None` when it has to do without.
    pub fn wait(dir: &Path) -> Option<Turn> {
        Turn::wait_for(dir, PATIENCE)
    }

    fn wait_for(dir: &Path, patience: Duration) -> Option<Turn> {
        let (reading, wanted) = open(dir)?;
        if is_held(&reading)? {
            // Shared, so that several requests can want it.
            wanted.lock_shared().ok()?;
            let started = Instant::now();
            let mut held = true;
            while held && started.elapsed() < patience {
                std::thread::sleep(Duration::from_millis(5));
                held = is_held(&reading)?;
            }
            wanted.unlock().ok()?;
            if held {
                return None;
            }
        }
        Some(Turn { reading, wanted })
    }

    /// For the background service, which has time to wait.
    pub fn ahead(dir: &Path) -> Found {
        let Some((reading, wanted)) = open(dir) else { return Found::Free(None) };
        match is_held(&reading) {
            Some(false) => Found::Free(Some(Turn { reading, wanted })),
            // The box may be closed before it has read everything.
            Some(true) if reading.lock().is_ok() && (Turn { reading, wanted }).give_way().is_ok() => Found::Waited,
            _ => Found::Free(None),
        }
    }

    /// Whether a request waits for this turn to end.
    pub fn is_wanted(&self) -> bool {
        let held = is_held(&self.wanted);
        if held == Some(false) {
            let _ = self.wanted.unlock();
        }
        held == Some(true)
    }

    /// Lets the requests that wait go first, and returns when they are through
    /// or gone.
    pub fn give_way(self) -> std::io::Result<()> {
        self.reading.unlock()?;
        // Free once a request has the other lock, and that one when it has read.
        self.wanted.lock()?;
        self.wanted.unlock()?;
        self.reading.lock()
    }
}

impl Drop for Turn {
    /// Closing the file is not enough while a program that this process is just
    /// starting still has it.
    fn drop(&mut self) {
        let _ = self.reading.unlock();
    }
}

/// Takes the lock, or tells that somebody has it. `None` on a disk that knows
/// no locks.
fn is_held(lock: &File) -> Option<bool> {
    match lock.try_lock() {
        Ok(()) => Some(false),
        Err(TryLockError::WouldBlock) => Some(true),
        Err(TryLockError::Error(_)) => None,
    }
}

fn open(dir: &Path) -> Option<(File, File)> {
    let file = |name: &str| cache::open_lock(&dir.join(name)).ok();
    Some((file("reading.lock")?, file("wanted.lock")?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::fake::temp_paths;

    #[test]
    fn a_request_gets_the_turn_of_the_service() {
        let dir = temp_paths().home;
        let Found::Free(Some(service)) = Turn::ahead(&dir) else {
            panic!("nobody else is there")
        };
        assert!(!service.is_wanted());
        std::thread::scope(|scope| {
            let requests = [0, 1].map(|_| scope.spawn(|| Turn::wait(&dir).is_some()));
            while !service.is_wanted() {
                std::thread::sleep(Duration::from_millis(1));
            }
            service.give_way().unwrap();
            for request in requests {
                assert!(request.join().unwrap());
            }
        });
        let free = Turn::wait(&dir).unwrap();
        assert!(!free.is_wanted(), "nobody waits any more");
    }

    #[test]
    fn the_service_waits_for_a_request_that_was_first() {
        let dir = temp_paths().home;
        let request = Turn::wait(&dir).unwrap();
        std::thread::scope(|scope| {
            let service = scope.spawn(|| Turn::ahead(&dir));
            std::thread::sleep(Duration::from_millis(50));
            assert!(!service.is_finished(), "the request may leave some for the service to read");
            drop(request);
            assert!(matches!(service.join().unwrap(), Found::Waited));
        });
        assert!(matches!(Turn::ahead(&dir), Found::Free(Some(_))), "and it holds nothing after that");
    }

    #[test]
    fn without_locks_the_service_reads_all_the_same() {
        let dir = temp_paths().home;
        assert!(matches!(Turn::ahead(&dir.join("nowhere")), Found::Free(None)));
        assert!(Turn::wait(&dir.join("nowhere")).is_none());
        std::fs::create_dir(dir.join("wanted.lock")).unwrap();
        assert!(matches!(Turn::ahead(&dir), Found::Free(None)));
        assert!(Turn::wait(&dir).is_none());
    }

    #[test]
    fn a_request_does_not_wait_for_ever() {
        let dir = temp_paths().home;
        let stuck = Turn::wait(&dir).unwrap();
        assert!(Turn::wait_for(&dir, Duration::from_millis(20)).is_none());
        assert!(!stuck.is_wanted());
    }
}
