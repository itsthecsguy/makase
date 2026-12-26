//! How many threads the model runs on.
//!
//! llama.cpp splits every step of a reply between its threads, and each of
//! them waits for the others by spinning. On an idle machine that is the
//! fastest way. On a machine where every CPU has work already, a thread that
//! is waiting takes the CPU from the one it waits for. With 8 threads beside
//! a large compile, a request that takes 50 ms took 17 seconds and more. One
//! thread waits for nobody, and answers in 0.1 s there.
//!
//! So each request looks at how much is running first, and takes no more
//! threads than there are CPUs left. The shim has a second rule for a load
//! that starts later, such as another Makase in the same instant: a step that
//! takes far too long because something else has the CPUs is stopped and done
//! again on one thread, and so is the rest of the reply.

use std::collections::BTreeSet;
use std::time::Duration;

/// More threads than this gain nothing with a model this small.
const MOST: usize = 8;

/// The number for one request, and whether the shim may lower it on the way.
/// A number the user set is kept.
pub fn now() -> (i32, bool) {
    if let Some(n) = std::env::var("MAKASE_THREADS").ok().and_then(|v| v.parse::<i32>().ok()) {
        return (n.clamp(1, 64), false);
    }
    // The CPUs this process may use, which a container or `taskset` can make
    // fewer than the machine has.
    let cpus = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
    (pick(cores(), cpus, others_running()) as i32, true)
}

/// `cores` are physical ones. Hyperthreads slow llama.cpp down, but they are
/// CPUs that other programs can be on.
fn pick(cores: usize, cpus: usize, others: usize) -> usize {
    cores.min(cpus).min(MOST).min(cpus.saturating_sub(others)).max(1)
}

/// For the shim: whether other programs took CPU time from a step on `threads`
/// threads that has run for `wall` microseconds and used `cpu` of them.
///
/// A thread that waits for another spins, so on a machine with nothing else to
/// do every thread of a step is busy from start to end, however slow it is. One
/// program that never pauses takes half a CPU or more from them. The line is a
/// little below that.
#[no_mangle]
extern "C" fn makase_is_crowded(wall: i64, cpu: i64, threads: i32) -> bool {
    let lost = wall * i64::from(threads) - cpu;
    lost * 10 > wall * 4
}

fn cores() -> usize {
    let mut cores = BTreeSet::new();
    if let Ok(dir) = std::fs::read_dir("/sys/devices/system/cpu") {
        for entry in dir.flatten() {
            if let Ok(siblings) = std::fs::read_to_string(entry.path().join("topology/thread_siblings_list")) {
                cores.insert(siblings.trim().to_string());
            }
        }
    }
    if cores.is_empty() {
        std::thread::available_parallelism().map(|n| n.get() / 2).unwrap_or(2)
    } else {
        cores.len()
    }
}

/// How many other threads want a CPU right now. The kernel's averages are
/// over a minute and more, and a compile that began a second ago is not in
/// them, so this takes three looks a moment apart and the middle one of them.
/// Where there is no such file, as on macOS, it is 0.
fn others_running() -> usize {
    let mut looks = [0; 3];
    for (i, look) in looks.iter_mut().enumerate() {
        if i > 0 {
            std::thread::sleep(Duration::from_micros(300));
        }
        let Some(running) = std::fs::read_to_string("/proc/loadavg").ok().and_then(|text| running(&text)) else {
            return 0;
        };
        // The thread that reads the file is running too.
        *look = running.saturating_sub(1);
    }
    looks.sort_unstable();
    looks[1]
}

/// The threads that are running or waiting for a CPU: the 29 in
/// `21.40 9.12 3.55 29/1514 80211`.
fn running(loadavg: &str) -> Option<usize> {
    loadavg.split_whitespace().nth(3)?.split_once('/')?.0.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_idle_machine_gets_its_cores() {
        assert_eq!(pick(8, 16, 0), 8);
        assert_eq!(pick(4, 8, 0), 4);
        assert_eq!(pick(2, 4, 0), 2);
        assert_eq!(pick(14, 14, 0), 8);
        assert_eq!(pick(1, 1, 0), 1);
        // A few programs doing a little are no reason to slow down.
        assert_eq!(pick(8, 16, 3), 8);
        assert_eq!(pick(4, 8, 2), 4);
    }

    #[test]
    fn a_busy_machine_gets_what_is_left() {
        assert_eq!(pick(8, 16, 10), 6);
        assert_eq!(pick(4, 4, 1), 3);
        assert_eq!(pick(4, 8, 7), 1);
        for others in [8, 16, 29, 4000] {
            assert_eq!(pick(4, 8, others), 1);
        }
        for cores in 0..20 {
            for cpus in 0..40 {
                for others in 0..50 {
                    let n = pick(cores, cpus, others);
                    assert!((1..=MOST).contains(&n));
                    assert!(n == 1 || n + others <= cpus, "{cores} {cpus} {others}: {n}");
                }
            }
        }
    }

    #[test]
    fn a_process_held_to_a_few_cpus_uses_no_more() {
        assert_eq!(pick(8, 2, 0), 2);
        assert_eq!(pick(8, 1, 0), 1);
    }

    #[test]
    fn a_slow_step_is_not_a_crowded_one() {
        // Every thread had its CPU, whether the step took 0.1 s or 10.
        for wall in [100_000, 10_000_000] {
            for threads in 2..=8 {
                assert!(!makase_is_crowded(wall, wall * i64::from(threads), threads));
                // The clocks are read a moment apart, and a desktop does a little.
                assert!(!makase_is_crowded(wall, wall * i64::from(threads) + 50, threads));
                assert!(!makase_is_crowded(wall, wall * i64::from(threads) - wall / 4, threads));
                // One busy program shares a CPU with one of the threads.
                assert!(makase_is_crowded(wall, wall * i64::from(threads) - wall / 2, threads));
                // Another Makase took half of all of them.
                assert!(makase_is_crowded(wall, wall * i64::from(threads) / 2, threads));
            }
        }
    }

    #[test]
    fn the_kernels_count_is_read() {
        assert_eq!(running("21.40 9.12 3.55 29/1514 80211\n"), Some(29));
        assert_eq!(running("0.00 0.01 0.05 1/312 4711"), Some(1));
        for odd in ["", "1 2 3", "1 2 3 x/5 6", "1 2 3 5 6"] {
            assert_eq!(running(odd), None);
        }
    }

    #[test]
    fn looking_is_quick() {
        let started = std::time::Instant::now();
        let (n, may_drop) = now();
        assert!((1..=64).contains(&n));
        assert!(may_drop || std::env::var_os("MAKASE_THREADS").is_some());
        assert!(started.elapsed() < Duration::from_millis(500));
    }
}
