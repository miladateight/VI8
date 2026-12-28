//! VI8: whether a change is worth it, asked of the running game.
//!
//! Two rounds of one build differ by up to a tenth: other traffic, other
//! weather, another program. A change worth three hundredths is lost in that.
//! So the game compares it with itself: `VI8_AB=<name>[,<name>...]` turns the change of
//! that name off and on again every [`BLOCK`] frames, and the frame times of
//! each block off are set against its neighbours on. Without the variable
//! every change is simply on.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

/// Frames between two turns, and those behind a turn that still carry what
/// was begun before it.
const BLOCK: u32 = 60;
const SETTLE: u32 = 6;
/// Longer than this is a load screen, not a frame.
const PAUSE_US: u32 = 1_000_000;

/// Blocks one name gets before the next of the list has its turn.
const TURN: u32 = 24;

fn list(variable: &str) -> Vec<String> {
    let names = std::env::var(variable).unwrap_or_default();
    names.split(',').map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).collect()
}

fn asked() -> &'static [String] {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| list("VI8_AB"))
}

/// Whether this run compares a change with itself.
pub fn trying() -> bool {
    !asked().is_empty()
}

/// What a change is while it is not on trial. `VI8_ON` and `VI8_OFF` name those
/// to be otherwise than usual for a whole run: a change that puts work off looks
/// good by turns, as the work it put off falls into the turns without it.
fn settled(name: &str, usual: bool) -> bool {
    if list("VI8_OFF").iter().any(|n| n == name) {
        false
    } else {
        usual || list("VI8_ON").iter().any(|n| n == name)
    }
}

/// The name under test, by its place in the list, and whether it is on.
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static ON: AtomicBool = AtomicBool::new(true);

/// Whether the change named `name` is on now; `usual` is what it is while it
/// is not under test. `place` is a cell of the caller's, so that the name is
/// looked up once.
#[inline]
pub fn on(place: &OnceLock<(Option<usize>, bool)>, name: &str, usual: bool) -> bool {
    match *place.get_or_init(|| (asked().iter().position(|n| n == name), settled(name, usual))) {
        (Some(place), _) if ACTIVE.load(Relaxed) == place => ON.load(Relaxed),
        (_, settled) => settled,
    }
}

/// A change's place in the code. `ab!("name")`: a change that is on.
/// `ab!(try "name")`: an idea that is off but for its trial.
#[macro_export]
macro_rules! ab {
    (try $name:literal) => {
        $crate::ab!(@ $name, false)
    };
    (@ $name:literal, $usual:literal) => {{
        static PLACE: std::sync::OnceLock<(Option<usize>, bool)> = std::sync::OnceLock::new();
        $crate::ab::on(&PLACE, $name, $usual)
    }};
    ($name:literal) => {
        $crate::ab!(@ $name, true)
    };
}

#[derive(Clone, Copy, Default)]
struct Block {
    frames: u32,
    us: u64,
    /// Frames of 50 ms and more, and steps of 10 ms and more from the frame before.
    slow: u32,
    steps: u32,
}

impl Block {
    fn ms(&self) -> f64 {
        self.us as f64 / 1e3 / f64::from(self.frames)
    }
}

#[derive(Default)]
struct Trial {
    at: u32,
    last_us: u32,
    block: Block,
    /// The two blocks before this one: off or on by turns.
    before: [Option<Block>; 2],
    /// Sums over all blocks, off and on.
    sums: [Block; 2],
    /// Of the differences between a block and the mean of its two neighbours
    /// (on less off, in per cent of the frame): how many, their sum, their squares' sum.
    pairs: (u32, f64, f64),
}

impl Trial {
    /// What was before is not beside what comes now.
    fn begin(&mut self) {
        *self = Trial { sums: self.sums, pairs: self.pairs, ..Trial::default() };
    }

    /// Counts a frame of `us`; whether the change is on for the next one.
    fn frame(&mut self, us: u32, on: bool) -> bool {
        if us >= PAUSE_US {
            // A pause parts what lay on its two sides.
            self.begin();
            self.last_us = us;
            return on;
        }
        self.at += 1;
        if self.at > SETTLE {
            self.block.frames += 1;
            self.block.us += u64::from(us);
            self.block.slow += u32::from(us >= 50_000);
            self.block.steps += u32::from(us.abs_diff(self.last_us) >= 10_000);
        }
        self.last_us = us;
        if self.at < BLOCK {
            return on;
        }
        let now = std::mem::take(&mut self.block);
        self.at = 0;
        let sum = &mut self.sums[usize::from(on)];
        sum.frames += now.frames;
        sum.us += now.us;
        sum.slow += now.slow;
        sum.steps += now.steps;
        // `middle` lies between two of the other kind: a drift through the
        // scene falls on both sides of it alike.
        if let [Some(first), Some(middle)] = self.before {
            let around = (first.ms() + now.ms()) / 2.0;
            let mut more = (middle.ms() - around) / around * 100.0;
            if on {
                more = -more;
            }
            self.pairs.0 += 1;
            self.pairs.1 += more;
            self.pairs.2 += more * more;
        }
        self.before = [self.before[1], Some(now)];
        !on
    }

    /// The mean difference in per cent of a frame's time, on less off, and its standard error.
    fn result(&self) -> Option<(f64, f64)> {
        let (n, sum, squares) = self.pairs;
        if n < 4 {
            return None;
        }
        let n = f64::from(n);
        let mean = sum / n;
        // (Neighbouring pairs share a block: 1.5 for that.)
        Some((mean, ((squares / n - mean * mean).max(0.0) / n * 1.5).sqrt()))
    }
}

/// Counts a presented frame that took `us` since the one before.
pub fn frame(us: u32) {
    let names = asked();
    if names.is_empty() {
        return;
    }
    static TRIALS: Mutex<(Vec<Trial>, u32)> = Mutex::new((Vec::new(), 0));
    let mut trials = TRIALS.lock().unwrap_or_else(|e| e.into_inner());
    let (trials, blocks) = &mut *trials;
    trials.resize_with(names.len(), Trial::default);
    let active = ACTIVE.load(Relaxed) % names.len();
    let trial = &mut trials[active];
    let was = ON.load(Relaxed);
    let on = trial.frame(us, was);
    ON.store(on, Relaxed);
    if on == was {
        return;
    }
    *blocks += 1;
    if *blocks < TURN {
        return;
    }
    // The next name begins anew: its last blocks lie minutes back.
    *blocks = 0;
    if let Some((change, error)) = trial.result() {
        let per_1000 = |n: u32, of: &Block| f64::from(n) * 1e3 / f64::from(of.frames.max(1));
        let [off, on] = &trial.sums;
        tracing::info!(
            "VI8 trial of {}: on is {change:+.2} % of a frame's time (error {error:.2}) over {} pairs; ms off {:.2} on {:.2}; \
             frames over 50 ms in 1000 off {:.1} on {:.1}; steps over 10 ms off {:.1} on {:.1}",
            names[active], trial.pairs.0, off.ms(), on.ms(), per_1000(off.slow, off), per_1000(on.slow, on),
            per_1000(off.steps, off), per_1000(on.steps, on),
        );
    }
    let next = (active + 1) % names.len();
    trials[next].begin();
    ACTIVE.store(next, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_gain_shows_through_a_large_drift() {
        let mut trial = Trial::default();
        let mut on = true;
        for i in 0..40 * BLOCK {
            // From 30 to 45 ms through the scene, noise of 6 ms, 2 % less while on.
            let scene = 30_000.0 + 15_000.0 * f64::from(i) / f64::from(40 * BLOCK);
            let noise = f64::from(i.wrapping_mul(2_654_435_761) >> 16) / 65_536.0 * 6_000.0;
            let us = (scene + noise) * if on { 0.98 } else { 1.0 };
            on = trial.frame(us as u32, on);
        }
        let (change, error) = trial.result().unwrap();
        assert!((change + 2.0).abs() < 0.8, "{change} +- {error}");
        assert!(error < 0.6, "{error}");
        assert_eq!(trial.pairs.0, 38);
    }

    #[test]
    fn a_pause_joins_no_blocks_across_it() {
        let mut trial = Trial::default();
        for _ in 0..BLOCK * 3 / 2 {
            trial.frame(30_000, true);
        }
        trial.frame(PAUSE_US, true);
        assert!(trial.before[1].is_none() && trial.at == 0 && trial.sums[1].frames > 0);
    }

    #[test]
    fn untested_changes_are_on() {
        assert!(crate::ab!("anything"));
        assert!(!crate::ab!(try "anything"));
    }
}
