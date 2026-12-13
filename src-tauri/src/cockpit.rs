//! The live cockpit's numbers: every 5 s the engine's counters are read
//! into a 15-minute ring (180 samples). Only totals: no site, no address,
//! nothing per connection. The window asks for it every 5 s while the
//! Status page is shown; nothing is sent otherwise.

use crate::engine::Stats;
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

pub const INTERVAL: Duration = Duration::from_secs(5);
/// 15 minutes of samples.
pub const KEEP: usize = 180;

/// One interval: when it ended (ms since the epoch), and what happened in it.
#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub at: u64,
    /// Bytes to and from the programs, in this interval.
    pub down: u64,
    pub up: u64,
    /// Connections open at its end.
    pub active: u64,
    /// Connections started, and those that failed, in this interval.
    pub started: u64,
    pub failed: u64,
}

#[derive(Serialize, Debug)]
pub struct Cockpit {
    pub interval_s: u64,
    pub samples: Vec<Sample>,
    /// Now: open connections; since TRustDPI started: bytes, connections, failures.
    pub active: u64,
    pub down_total: u64,
    pub up_total: u64,
    pub started_total: u64,
    pub failed_total: u64,
}

fn ring() -> &'static Mutex<VecDeque<Sample>> {
    static R: OnceLock<Mutex<VecDeque<Sample>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(VecDeque::with_capacity(KEEP)))
}

/// Totals read at one moment.
#[derive(Clone, Copy, Default)]
struct Totals {
    down: u64,
    up: u64,
    started: u64,
    failed: u64,
}

fn read(s: &Stats) -> Totals {
    Totals { down: s.down.load(Relaxed), up: s.up.load(Relaxed), started: s.total.load(Relaxed), failed: s.failed.load(Relaxed) }
}

/// What happened between two readings (the counters restart from 0 when
/// TRustDPI is started again: then the new count is all of it).
fn delta(now: u64, before: u64) -> u64 {
    if now >= before {
        now - before
    } else {
        now
    }
}

fn push(ring: &mut VecDeque<Sample>, s: Sample) {
    if ring.len() == KEEP {
        ring.pop_front();
    }
    ring.push_back(s);
}

/// Start sampling `stats` (once per run).
pub fn start(stats: Arc<Stats>) {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    std::thread::Builder::new()
        .name("cockpit".into())
        .spawn(move || {
            let mut before = read(&stats);
            loop {
                std::thread::sleep(INTERVAL);
                let now = read(&stats);
                let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
                let s = Sample {
                    at,
                    down: delta(now.down, before.down),
                    up: delta(now.up, before.up),
                    active: stats.active.load(Relaxed),
                    started: delta(now.started, before.started),
                    failed: delta(now.failed, before.failed),
                };
                push(&mut ring().lock().unwrap_or_else(|e| e.into_inner()), s);
                before = now;
            }
        })
        .ok();
}

pub fn view(stats: &Stats) -> Cockpit {
    let t = read(stats);
    Cockpit {
        interval_s: INTERVAL.as_secs(),
        samples: ring().lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect(),
        active: stats.active.load(Relaxed),
        down_total: t.down,
        up_total: t.up,
        started_total: t.started,
        failed_total: t.failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deltas_and_the_ring() {
        assert_eq!(delta(150, 100), 50);
        assert_eq!(delta(20, 100), 20, "counters restarted");
        let mut r = VecDeque::new();
        for i in 0..(KEEP as u64 + 10) {
            push(&mut r, Sample { at: i, ..Default::default() });
        }
        assert_eq!(r.len(), KEEP);
        assert_eq!(r.front().unwrap().at, 10);
    }
}
