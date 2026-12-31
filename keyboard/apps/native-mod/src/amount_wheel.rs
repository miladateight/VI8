//! The mouse wheel on a cash machine's amount (issue #12): a notch of a slow scroll is 1, and the quicker the wheel
//! turns the more: it goes to the next 5, 10, 25 or 100. The amount is set ([`crate::atm_amount`]) and one press of the
//! machine's arrow does the last step; where that cannot be, all of it is presses, and then 5 is the most.

use std::time::{Duration, Instant};

/// A notch this long after the last one is a slow scroll's.
const SLOW: Duration = Duration::from_millis(150);
/// The time a notch takes, below which it goes to the next of so many.
const LEVELS: [(Duration, i32); 3] = [
    (Duration::from_millis(25), 100),
    (Duration::from_millis(40), 25),
    (Duration::from_millis(70), 10),
];
const LEAST: i32 = 5;
/// What the machine shows is behind the presses for this long.
const BEHIND: Duration = Duration::from_millis(400);
/// By presses alone no more than this wait: the amount would go on by itself long after the wheel.
const MOST: i32 = 30;

#[derive(Default)]
pub struct Wheel {
    /// The last notch: when, and whether upwards.
    last: Option<(Instant, bool)>,
    /// What a notch takes, evened out: one quick one alone is no fast spin.
    pace: Duration,
    /// Where the notches so far lead, and when it was last pressed for.
    goal: Option<(i32, Instant)>,
    /// What is still to come, up positive.
    left: i32,
    down: bool,
}

impl Wheel {
    pub const fn new() -> Self {
        Self {
            last: None,
            pace: SLOW,
            goal: None,
            left: 0,
            down: false,
        }
    }

    /// What a notch goes to the next of. `each`: the time since the one before.
    fn step(&mut self, each: Option<Duration>, jumps: bool) -> i32 {
        let Some(each) = each.filter(|&e| e < SLOW) else {
            self.pace = SLOW;
            return 1;
        };
        self.pace = (self.pace + each) / 2;
        LEVELS
            .iter()
            .find(|l| jumps && self.pace < l.0)
            .map_or(LEAST, |l| l.1)
    }

    /// The wheel turned by `notches` (up positive) with `shown` on the machine, if that could be read. `most`: the most
    /// it can be, if it can be set.
    pub fn turn(&mut self, notches: i32, shown: Option<i32>, most: Option<i32>, now: Instant) {
        let (up, count) = (notches > 0, notches.unsigned_abs().min(10));
        let same = self.last.is_some_and(|l| l.1 == up);
        let each = self
            .last
            .filter(|_| same)
            .map(|l| now.saturating_duration_since(l.0) / count.max(1));
        if !same {
            self.left = 0;
        }
        self.last = Some((now, up));
        for _ in 0..count {
            let step = self.step(each, most.is_some());
            let goal = self.goal.filter(|g| {
                self.left != 0 || (same && now.saturating_duration_since(g.1) < BEHIND)
            });
            let from = goal.map(|g| g.0).or(shown).unwrap_or(0);
            let to = if up {
                (from.div_euclid(step) + 1) * step
            } else {
                (from - 1).div_euclid(step) * step
            };
            let to = most.map_or(to, |most| to.clamp(0, most));
            if most.is_none() && (self.left + to - from).abs() > MOST {
                return;
            }
            self.left += to - from;
            self.goal = Some((to, now));
        }
    }

    /// Each input update: the arrow to hold down in it, right positive. Up for one between two presses. `add` moves the
    /// amount itself, if it can.
    pub fn press(&mut self, now: Instant, add: impl FnOnce(i32) -> bool) -> Option<i32> {
        self.down = !self.down && self.left != 0;
        if !self.down {
            return None;
        }
        let way = self.left.signum();
        self.left -= way;
        if self.left != 0 {
            // It could not be set after all: no hundreds of presses for it.
            self.left = if add(self.left) {
                0
            } else {
                self.left.clamp(-MOST, MOST)
            };
        }
        if let Some(goal) = &mut self.goal {
            goal.1 = now;
        }
        Some(way)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that is left, by presses alone.
    fn run(wheel: &mut Wheel, now: Instant) -> i32 {
        (0..400).filter_map(|_| wheel.press(now, |_| false)).sum()
    }

    /// Notches upwards this many ms apart from 100 on: where each leads.
    fn spin(ms: u64, notches: u32) -> Vec<i32> {
        let (mut wheel, mut now, mut at) = (Wheel::new(), Instant::now(), 100);
        (0..notches)
            .map(|_| {
                wheel.turn(1, Some(at), Some(100_000), now);
                let mut set = 0;
                at += wheel
                    .press(now, |by| {
                        set = by;
                        true
                    })
                    .unwrap_or(0)
                    + set;
                assert_eq!(wheel.press(now, |_| true), None, "let go");
                now += Duration::from_millis(ms);
                at
            })
            .collect()
    }

    #[test]
    fn the_quicker_the_wheel_the_more_a_notch_is() {
        assert_eq!(spin(400, 3), [101, 102, 103]);
        assert_eq!(spin(100, 4), [101, 105, 110, 115]);
        assert_eq!(spin(55, 5), [101, 105, 110, 120, 130], "as an easy scroll");
        assert_eq!(spin(30, 7), [101, 105, 110, 120, 125, 150, 175]);
        assert_eq!(spin(12, 7), [101, 105, 110, 125, 200, 300, 400]);
    }

    #[test]
    fn it_stops_at_the_most() {
        let (mut wheel, now) = (Wheel::new(), Instant::now());
        for _ in 0..5 {
            wheel.turn(10, Some(100), Some(503), now);
        }
        let mut set = 0;
        assert_eq!(
            wheel.press(now, |by| {
                set = by;
                true
            }),
            Some(1)
        );
        assert_eq!(set + 1, 403);
    }

    #[test]
    fn an_amount_that_could_not_be_set_is_not_pressed_for_long() {
        let (mut wheel, now) = (Wheel::new(), Instant::now());
        for _ in 0..5 {
            wheel.turn(10, Some(100), Some(20_000), now);
        }
        assert!(run(&mut wheel, now) <= MOST + 1);
    }

    #[test]
    fn by_presses_alone_it_goes_by_fives_and_not_on_for_long() {
        let (mut wheel, start) = (Wheel::new(), Instant::now());
        wheel.turn(1, Some(101), None, start);
        // The machine still shows the old amount.
        wheel.turn(2, Some(101), None, start + Duration::from_millis(5));
        assert_eq!(run(&mut wheel, start), 9, "102, 105, 110");
        for _ in 0..10 {
            wheel.turn(10, Some(100), None, start);
        }
        assert!(run(&mut wheel, start) <= MOST);
    }

    #[test]
    fn turned_round_it_drops_the_rest_and_begins_with_one() {
        let (mut wheel, start) = (Wheel::new(), Instant::now());
        wheel.turn(5, Some(100), None, start);
        wheel.turn(-1, Some(103), None, start);
        assert_eq!(run(&mut wheel, start), -1);
        wheel.turn(-1, Some(103), None, start + Duration::from_millis(100));
        assert_eq!(run(&mut wheel, start), -2, "102 to 100");
    }
}
