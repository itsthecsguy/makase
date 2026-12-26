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
//! was closed before that. The kernel drops the locks of a process that ends
//! in any way, so none is ever left behind.

// A build without the model reads nothing.
#![cfg_attr(not(feature = "llama"), allow(dead_code))]

use crate::cache;
use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

/// After this long a request reads the names itself, whoever holds the lock.
/// It may be a `makase ask` that was suspended in a terminal.
const PATIENCE: Duration = Duration::from_secs(30);

/// Held while the names are read, and let go when it is dropped.
pub struct Turn {
    reading: File,
    wanted: File,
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

    /// For the background service. `None` when somebody reads already.
    pub fn if_free(dir: &Path) -> Option<Turn> {
        let (reading, wanted) = open(dir)?;
        (!is_held(&reading)?).then_some(Turn { reading, wanted })
    }

    /// Whether a request waits for this turn to end.
    pub fn is_wanted(&self) -> bool {
        self.wanted.try_lock().map(|()| self.wanted.unlock()).is_err()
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
        let service = Turn::if_free(&dir).unwrap();
        assert!(!service.is_wanted());
        assert!(Turn::if_free(&dir).is_none(), "a second service has nothing to do");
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
    fn a_request_does_not_wait_for_ever() {
        let dir = temp_paths().home;
        let stuck = Turn::wait(&dir).unwrap();
        assert!(Turn::wait_for(&dir, Duration::from_millis(20)).is_none());
        assert!(!stuck.is_wanted());
    }
}
