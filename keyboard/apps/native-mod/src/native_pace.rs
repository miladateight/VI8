//! How far the keys go on foot, by the mouse wheel: the title reads how far the stick is pushed (the walk) and how far a
//! trigger is down (cutting a container open), and a key is all or nothing.
//!
//! Two levels, each in percent. The wheel by itself is the walk's; with a trigger's button held where no weapon can be
//! aimed it is that trigger's, and that one is whole again once a weapon can be.

use std::time::{Duration, Instant};

use larp_hle::throttle::{Gaps, Stage};

use crate::native_throttle::{Scroll, notched};

/// What the triggers' level never goes below: at 0 the buttons would seem dead. The walk's goes to 0.
const LEAST_PRESS: u8 = 1;
/// Where the walk and the jog end on a bar that goes up to a sprint ([`crate::native_run`]), and on one up to a jog.
const TO_SPRINT: [u8; 2] = [40, 70];
const TO_JOG: [u8; 2] = [50, 100];
/// At the end of what the title allows, or of every part ([`Pace::gaps`]), [`Pace::gap`] notches go nowhere before it is
/// faster, so nobody gets there by accident: some shops mind a runner, and a run tires. They start over when the wheel
/// rests this long.
const REST: Duration = Duration::from_millis(500);

/// Where the character is, as far as its pace goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The bar is the walk's alone: switched off.
    Plain,
    Open,
    /// The title allows no more: in a building or hand in hand a walk, in a mission that or a jog.
    Held(Stage),
}

impl Place {
    /// By the most a script gave the character, as the title counts it (1: a walk, 2: a jog, 3: a sprint).
    pub fn at_most(speed: f32) -> Self {
        match speed {
            s if s < 1.5 => Place::Held(Stage::Walk),
            s if s < 2.5 => Place::Held(Stage::Jog),
            _ => Place::Open,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// How far the movement keys push the stick.
    pub walk: u8,
    /// How far down the triggers' buttons go.
    pub press: u8,
    /// The wheel moved the triggers' last: that one is on the bar.
    pub pressing: bool,
    /// Where notches go nowhere, and how many, by the settings.
    pub gaps: Gaps,
    pub gap: u8,
    /// Where the title allows less, the sprint key goes no faster than the bar either, by the settings.
    pub key_limited: bool,
    /// How fast the wheel goes, and whether past what the title allows, by the settings.
    up_to: Stage,
    anywhere: bool,
    /// Past the walk's end, as the title counts a speed (above 1, to 3). 0: not running.
    run: f32,
    /// What it was in the open, for when the character is back there.
    kept: f32,
    place: Place,
    /// By itself the title jogs with the stick all the way: its own setting for how the character moves.
    jogs: bool,
    /// The notches at such an end, and when the last was.
    pushed: Option<(u8, Instant)>,
    scroll: Scroll,
}

impl Pace {
    pub const fn new() -> Self {
        Pace { walk: 100, press: 100, pressing: false, gaps: Gaps::Green, gap: 3, key_limited: false, up_to: Stage::Walk, anywhere: false, run: 0.0, kept: 0.0, place: Place::Plain, jogs: false, pushed: None, scroll: Scroll::new() }
    }

    /// The fastest the wheel goes where the character is.
    fn most(&self) -> Stage {
        match self.place {
            Place::Plain => Stage::Walk,
            Place::Held(most) if !self.anywhere => most.min(self.up_to),
            _ => self.up_to,
        }
    }

    /// The bar has parts. Else all of it is the walk.
    fn parted(&self) -> bool {
        self.most() > Stage::Walk
    }

    /// Where the walk and the jog end on it.
    fn ends(&self) -> [u8; 2] {
        if self.most() == Stage::Jog { TO_JOG } else { TO_SPRINT }
    }

    /// One notch of the wheel. `trigger`: with a trigger's button held.
    pub fn notch(&mut self, upwards: bool, trigger: bool, now: Instant) {
        let quick = self.scroll.quick(upwards, now) && self.pressing == trigger;
        self.pressing = trigger;
        if self.parted() && !trigger {
            return self.notch_parts(upwards, quick, now);
        }
        let (level, least) = if trigger { (&mut self.press, LEAST_PRESS) } else { (&mut self.walk, 0) };
        let was = std::mem::replace(level, notched(*level, upwards, quick).max(least));
        if !trigger && self.walk != was {
            self.kept = 0.0;
        }
    }

    /// The three parts on one scale.
    fn notch_parts(&mut self, upwards: bool, quick: bool, now: Instant) {
        let (level, ends) = (self.shown(), self.ends());
        let [walks, jogs] = ends;
        let mut to = notched(level, upwards, quick);
        let stop = ends.into_iter().zip(self.stops()).find(|&(end, stops)| stops && end >= level).map(|s| s.0);
        if upwards && stop == Some(level) {
            let pushed = self.pushed.filter(|&(_, last)| now.saturating_duration_since(last) < REST).map_or(1, |p| p.0.saturating_add(1));
            self.pushed = Some((pushed, now));
            if pushed <= self.gap {
                return;
            }
        } else if let Some(stop) = stop {
            to = to.min(stop);
        }
        (self.pushed, self.kept) = (None, 0.0);
        if level >= walks && to > walks {
            self.run = 1.0 + f32::from(to - walks) / f32::from(jogs - walks);
        } else {
            self.run = 0.0;
            self.walk = (f32::from(to.min(walks)) * 100.0 / f32::from(walks)).round() as u8;
        }
    }

    /// Each frame, with the settings. Into a building it is what is allowed there, and out again what it was, unless the
    /// wheel has said otherwise since. Past that it stays while no less is allowed.
    pub fn place(&mut self, place: Place, up_to: Stage, anywhere: bool) {
        (self.up_to, self.anywhere) = (up_to, anywhere);
        if self.place != place {
            if self.place == Place::Open {
                self.kept = self.run;
            }
            self.run = match (self.place, place) {
                (_, Place::Open) if self.kept > 0.0 => self.kept,
                (_, Place::Open) => self.run,
                (Place::Held(was), Place::Held(most)) if was <= most => self.run,
                (_, Place::Held(Stage::Jog)) => self.run.min(2.0),
                _ => 0.0,
            };
            (self.place, self.pushed) = (place, None);
        }
        self.run = match self.most() {
            Stage::Walk => 0.0,
            Stage::Jog => self.run.min(2.0),
            Stage::Sprint => self.run,
        };
    }

    /// How the title moves the character by itself in the open. The level follows while it is that one.
    pub fn by_itself(&mut self, jogs: bool) {
        let own = |jogs| if jogs { 2.0 } else { 0.0 };
        if self.jogs != jogs {
            let run = if self.place == Place::Open { &mut self.run } else { &mut self.kept };
            if *run == own(self.jogs) && self.walk == 100 {
                *run = own(jogs);
            }
            self.jogs = jogs;
        }
    }

    /// The title holds the character to nothing, and the wheel goes past the walk.
    pub fn in_open(&self) -> bool {
        self.place == Place::Open && self.parted()
    }

    /// The sprint key held is a sprint by us, with the pace a walk.
    pub fn by_key(&self) -> bool {
        self.in_open() || (self.anywhere && !self.key_limited && matches!(self.place, Place::Held(_)))
    }

    /// How far the movement keys push the stick, 0 to 1.
    pub fn stick(&self) -> f32 {
        let walk = f32::from(self.walk) / 100.0;
        match () {
            _ if self.run > 0.0 => 1.0,
            // All the way is a jog there: half of it is the walk.
            _ if self.jogs && self.parted() => walk / 2.0,
            _ => walk,
        }
    }

    /// How fast the character is held at, as the title counts it (1: a walk, 2: a jog, 3: a sprint). `None`: the title's own.
    pub fn runs(&self) -> Option<f32> {
        let own = self.jogs && self.run == 2.0 && self.place == Place::Open;
        (self.run > 1.0 && !own).then(|| self.speed())
    }

    /// The sprint key's, with the wheel past the walk. Limited it is the most the title allows, or the bar's where that
    /// is past it.
    pub fn sprint(&self) -> f32 {
        let limited = !self.anywhere || self.key_limited;
        match self.place {
            Place::Held(Stage::Walk) if limited => self.speed().max(1.0),
            Place::Held(Stage::Jog) if limited => self.speed().max(2.0),
            _ => crate::native_run::SPRINT,
        }
    }

    /// The speed the bar stands for, the title's own or not.
    pub fn speed(&self) -> f32 {
        if self.run > 0.0 { self.run } else { f32::from(self.walk) / 100.0 }
    }

    /// Whether the wheel stops at the end of the walk, and of the jog.
    pub fn stops(&self) -> [bool; 2] {
        let bar = self.parted() && !self.pressing;
        self.ends().map(|end| bar && end < 100 && match self.gaps {
            Gaps::Off => false,
            Gaps::Green => end == self.allowed(),
            Gaps::All => true,
        })
    }

    /// How much of the push at the end the level is at is done, in percent.
    pub fn push(&self, now: Instant) -> u8 {
        let pushed = self.pushed.filter(|&(_, last)| now.saturating_duration_since(last) < REST).map_or(0, |p| p.0);
        (u32::from(pushed) * 100 / u32::from(self.gap.max(1))).min(100) as u8
    }

    /// The most the title allows by itself, on the bar.
    pub fn allowed(&self) -> u8 {
        match self.place {
            Place::Held(Stage::Walk) if self.parted() && !self.pressing => self.ends()[0],
            Place::Held(Stage::Jog) if self.parted() && !self.pressing => self.ends()[1],
            _ => 100,
        }
    }

    /// Where the walk and the jog end on the bar.
    pub fn marks(&self) -> Option<[u8; 2]> {
        (self.parted() && !self.pressing).then(|| self.ends())
    }

    /// The minigame is over.
    pub fn let_go(&mut self) {
        (self.press, self.pressing) = (100, false);
    }

    /// The level on the bar.
    pub fn shown(&self) -> u8 {
        self.shows(self)
    }

    /// Where the level of `other` is on this one's bar: the two may go up to different speeds.
    pub fn shows(&self, other: &Pace) -> u8 {
        match other {
            _ if other.pressing => other.press,
            _ if other.run > 0.0 && !self.parted() => 100,
            _ if other.run > 0.0 => {
                let [walks, jogs] = self.ends().map(f32::from);
                (walks + (other.run - 1.0) * (jogs - walks)).round().min(100.0) as u8
            }
            _ if self.parted() => (f32::from(other.walk) * f32::from(self.ends()[0]) / 100.0).round() as u8,
            _ => other.walk,
        }
    }
}

/// Cruise scrolled off: the rest of that scroll is not the pace's, until the wheel has rested this long.
const SPENT: Duration = Duration::from_millis(500);
/// The walk was off this long: something else has the character (a scene, a seat), and it does not go on by itself after.
const GONE: Duration = Duration::from_millis(500);
/// Cruise from a pace of nothing begins with this, as a vehicle's from rest does.
const LEAST_CRUISE: u8 = 5;

/// The pace, and beside it cruise: the character goes forwards by itself, at a level of its own as a vehicle's is
/// ([`crate::native_throttle`]). The wheel moves that one while it is on, and the pace is what it was after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    pub pace: Pace,
    pub cruise: Option<Pace>,
    /// The last notch that was nobody's ([`SPENT`]).
    spent: Option<Instant>,
    /// Since when the walk is off ([`GONE`]).
    gone: Option<Instant>,
}

impl Walk {
    pub const fn new() -> Self {
        Walk { pace: Pace::new(), cruise: None, spent: None, gone: None }
    }

    /// On a bicycle ([`crate::native_pedal`]): all three speeds, beginning with how the title pedals by itself.
    pub const fn riding() -> Self {
        let pace = Pace { up_to: Stage::Sprint, place: Place::Open, run: 2.0, ..Pace::new() };
        Walk { pace, ..Self::new() }
    }

    /// On a bicycle each frame, by its settings. Nothing there is faster than the title allows.
    pub fn rides(&mut self, up_to: [Stage; 2], gaps: bool, gap: u8) {
        self.both(|p| (p.gaps, p.gap) = (if gaps { Gaps::All } else { Gaps::Off }, gap));
        self.place(Place::Open, up_to, false);
    }

    /// What both follow each frame.
    pub fn both(&mut self, change: impl Fn(&mut Pace)) {
        change(&mut self.pace);
        self.cruise.as_mut().into_iter().for_each(change);
    }

    /// [`Pace::place`] for both, each with the fastest it goes.
    pub fn place(&mut self, place: Place, [pace, cruise]: [Stage; 2], anywhere: bool) {
        self.pace.place(place, pace, anywhere);
        if let Some(c) = &mut self.cruise {
            c.place(place, cruise, anywhere);
        }
    }

    /// The one the character goes by. `forwards`: the key is held too, which goes up to the pace.
    pub fn now(&self, forwards: bool) -> Pace {
        match self.cruise {
            Some(cruise) if !(forwards && self.pace.speed() > cruise.speed()) => cruise,
            _ => self.pace,
        }
    }

    /// Cruise begins with the pace there is. `sprint`: its key is held. `up_to`: the fastest it goes.
    pub fn start(&mut self, sprint: bool, up_to: Stage) {
        let mut cruise = Pace { pressing: false, press: 100, pushed: None, ..self.pace };
        cruise.place(cruise.place, up_to, cruise.anywhere);
        if sprint && cruise.parted() && cruise.by_key() {
            cruise.run = if cruise.most() == Stage::Jog { 2.0 } else { crate::native_run::SPRINT };
        }
        if cruise.shown() == 0 {
            cruise.walk = (u32::from(LEAST_CRUISE) * 100 / if cruise.parted() { u32::from(cruise.ends()[0]) } else { 100 }) as u8;
        }
        (self.cruise, self.spent, self.gone) = (Some(cruise), None, None);
    }

    /// One notch: a trigger's, cruise's while it is on, else the pace's. Below 0 cruise is off.
    pub fn notch(&mut self, upwards: bool, trigger: bool, now: Instant) {
        if trigger {
            return self.pace.notch(upwards, true, now);
        }
        if self.spent.is_some_and(|t| now.saturating_duration_since(t) < SPENT) {
            self.spent = Some(now);
            return;
        }
        self.spent = None;
        match &mut self.cruise {
            Some(cruise) if cruise.shown() == 0 && !upwards => (self.cruise, self.spent) = (None, Some(now)),
            Some(cruise) => cruise.notch(upwards, false, now),
            None => self.pace.notch(upwards, false, now),
        }
    }

    /// Each frame: whether cruise ended. `ends`: a key for it is held. `walks`: the character can. `waits`: it cannot for
    /// a moment (an aim, a menu), and goes on after.
    pub fn step(&mut self, ends: bool, walks: bool, waits: bool, now: Instant) -> bool {
        self.gone = (!walks && !waits).then(|| self.gone.unwrap_or(now));
        let gone = self.gone.is_some_and(|t| now.saturating_duration_since(t) >= GONE);
        (ends || gone) && self.cruise.take().is_some()
    }
}

/// The sprint key in the open. The title jogs after one press and sprints after a second, until the character stands: with
/// the bar at a walk a tap is left as that, past it a tap is a sprint for as long. Held it is a sprint at once, and let go
/// again it is the bar's speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SprintKey {
    since: Option<Instant>,
    back: bool,
    /// It was tapped, and the character has not stood since.
    tapped: bool,
    stood: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sprints {
    /// As the title has it.
    Own,
    Now,
    /// After a tap: faster than the bar until the character stands.
    Tapped,
    /// It did: the title would go on.
    Back,
}

/// Longer than this is no tap.
const TAP: Duration = Duration::from_millis(250);
/// From one movement key to another there may be none held for a moment.
const STANDS: Duration = Duration::from_millis(200);

impl SprintKey {
    pub const fn new() -> Self {
        SprintKey { since: None, back: false, tapped: false, stood: None }
    }

    /// Each frame. `moves`: a movement key is held.
    pub fn step(&mut self, moves: bool, down: bool, now: Instant) -> Sprints {
        let was = self.since;
        self.since = down.then(|| was.unwrap_or(now));
        let long = |since: Instant| now.saturating_duration_since(since) >= TAP;
        let tap = !down && was.is_some_and(|since| !long(since));
        if !moves || tap {
            self.back = false;
        }
        self.stood = (!moves).then(|| self.stood.unwrap_or(now));
        self.tapped = (self.tapped || (tap && moves)) && self.stood.is_none_or(|t| now.saturating_duration_since(t) < STANDS);
        if moves && self.since.is_some_and(long) {
            (self.back, self.tapped) = (true, false);
            return Sprints::Now;
        }
        match () {
            _ if self.tapped && moves => Sprints::Tapped,
            _ if self.back => Sprints::Back,
            _ => Sprints::Own,
        }
    }

    /// The wheel has set a speed, or cruise ended: a tap from before no longer counts.
    pub fn follow_bar(&mut self) {
        if std::mem::take(&mut self.tapped) {
            self.back = true;
        }
    }
}

/// The movement keys' stick at `level` (0 to 1): as far out in every direction, two keys at once are not faster.
pub fn stick([x, y]: [f32; 2], level: f32) -> [f32; 2] {
    let out = x.hypot(y);
    if level >= 1.0 || out == 0.0 {
        return [x, y];
    }
    let k = level * out.min(1.0) / out;
    [x * k, y * k]
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUSHES: u8 = 3;
    const WALKS: u8 = TO_SPRINT[0];
    const JOGS: u8 = TO_SPRINT[1];
    const INSIDE: Place = Place::Held(Stage::Walk);

    #[test]
    fn a_bicycles_wheel_goes_as_far_as_its_settings_say() {
        let up = |w: &mut Walk, n: u8| (0..n).for_each(|i| w.notch(true, false, Instant::now() + Duration::from_secs(u64::from(i))));
        let ride = |most: Stage| {
            let mut w = Walk::riding();
            w.rides([most, Stage::Sprint], false, 3);
            w
        };
        // It begins at the pedal key's own pace, or at the most there is.
        assert_eq!([Stage::Walk, Stage::Jog, Stage::Sprint].map(|s| (ride(s).pace.speed(), ride(s).pace.shown())), [(1.0, 100), (2.0, 100), (2.0, JOGS)]);
        let mut w = ride(Stage::Jog);
        up(&mut w, 9);
        assert_eq!(w.pace.speed(), 2.0, "no sprint by the wheel");
        w.start(false, Stage::Sprint);
        up(&mut w, 9);
        assert!(w.cruise.unwrap().speed() > 2.0 && w.pace.speed() == 2.0, "cruise goes by its own");
        let mut w = ride(Stage::Sprint);
        up(&mut w, 1);
        assert!(w.pace.speed() > 2.0, "no stop");
        let mut w = Walk::riding();
        w.rides([Stage::Sprint; 2], true, 3);
        assert_eq!(w.pace.stops(), [true, true]);
        // Quick enough that the push is one.
        let now = Instant::now();
        (0..3).for_each(|_| w.notch(true, false, now));
        assert_eq!(w.pace.speed(), 2.0, "held back by three notches");
        w.notch(true, false, now);
        assert!(w.pace.speed() > 2.0);
    }

    /// Up to a sprint, and past what is allowed.
    fn put(p: &mut Pace, place: Place) {
        p.place(place, Stage::Sprint, true);
    }

    #[test]
    fn a_ride_begins_with_the_titles_own_pedalling_and_has_a_sprint_above_it() {
        let (mut ride, now) = (Walk::riding(), Instant::now());
        ride.both(|p| p.gaps = Gaps::Off);
        assert_eq!((ride.pace.shown(), ride.pace.speed(), ride.pace.marks()), (70, 2.0, Some([40, 70])));
        ride.notch(true, false, now);
        assert!(ride.pace.speed() > 2.0);
        (0..20).for_each(|_| ride.notch(true, false, now));
        assert_eq!((ride.pace.shown(), ride.pace.speed()), (100, 3.0));
        ride.start(false, Stage::Sprint);
        assert_eq!(ride.cruise.map(|c| c.shown()), Some(100));
        assert!(ride.step(true, true, false, now), "the brake ends it");
        assert_eq!(ride.pace.shown(), 100);
    }

    #[test]
    fn the_wheel_moves_one_level_and_leaves_the_other() {
        let (mut p, now) = (Pace::new(), Instant::now());
        (0..11).for_each(|_| p.notch(false, false, now));
        assert_eq!((p.walk, p.press, p.shown()), (50, 100, 50));
        (0..5).for_each(|_| p.notch(false, true, now));
        assert_eq!((p.walk, p.press, p.shown()), (50, 80, 80));
        (0..40).for_each(|_| p.notch(false, true, now));
        assert_eq!(p.press, LEAST_PRESS, "never dead");
        p.let_go();
        assert_eq!((p.walk, p.press, p.shown()), (50, 100, 50));
        (0..40).for_each(|_| p.notch(false, false, now));
        assert_eq!(p.walk, 0);
        (0..40).for_each(|_| p.notch(true, false, now));
        assert_eq!(p.walk, 100);
    }

    #[test]
    fn the_run_begins_after_a_push_and_ends_at_the_door() {
        let (mut p, start) = (Pace::new(), Instant::now());
        let ms = |n: u64| start + Duration::from_millis(n);
        put(&mut p, INSIDE);
        assert_eq!((p.shown(), p.marks(), p.runs()), (WALKS, Some([WALKS, JOGS]), None), "walks as it did");
        for n in 0..PUSHES {
            p.notch(true, false, ms(u64::from(n) * 50));
        }
        assert_eq!((p.shown(), p.runs()), (WALKS, None), "nothing yet");
        assert_eq!((p.push(ms(u64::from(PUSHES) * 50)), p.push(ms(1900))), (100, 0), "all of it, and gone after a rest");
        // A rest: all of them again.
        for n in 0..PUSHES {
            p.notch(true, false, ms(2000 + u64::from(n) * 300));
        }
        assert_eq!(p.runs(), None);
        p.notch(true, false, ms(2000 + u64::from(PUSHES) * 300));
        assert_eq!((p.shown(), p.push(ms(2000 + u64::from(PUSHES) * 300))), (WALKS + 1, 0));
        (0..40).for_each(|_| p.notch(true, false, ms(9000)));
        assert_eq!((p.shown(), p.runs(), p.walk), (100, Some(3.0), 100));
        (0..13).for_each(|_| p.notch(false, false, ms(9100)));
        assert_eq!((p.shown(), p.runs()), (WALKS, None), "and back, with nothing in the way");
        p.notch(false, false, ms(9100));
        assert_eq!((p.shown(), p.walk), (35, 88));
        put(&mut p, Place::Plain);
        assert_eq!((p.shown(), p.marks()), (88, None));
        put(&mut p, INSIDE);
        assert_eq!(p.shown(), 35);
        (0..30).for_each(|_| p.notch(true, false, ms(20000)));
        assert!(p.runs().is_some());
        put(&mut p, Place::Plain);
        assert_eq!((p.shown(), p.runs()), (100, None), "switched off: a whole walk");
    }

    #[test]
    fn in_the_open_the_three_parts_follow_each_other() {
        let (mut p, start) = (Pace::new(), Instant::now());
        put(&mut p, Place::Open);
        assert_eq!((p.shown(), p.runs(), p.stick()), (WALKS, None, 1.0), "as the title has it");
        p.notch(true, false, start);
        assert_eq!((p.shown(), p.push(start)), (WALKS + 1, 0), "nothing to push through");
        (0..40).for_each(|_| p.notch(true, false, start));
        assert_eq!((p.shown(), p.runs()), (100, Some(3.0)));
        put(&mut p, INSIDE);
        assert_eq!((p.shown(), p.runs()), (WALKS, None), "through a door: a walk");
        put(&mut p, Place::Open);
        assert_eq!((p.shown(), p.runs()), (100, Some(3.0)), "and out again");
        put(&mut p, INSIDE);
        p.notch(false, false, start + REST);
        put(&mut p, Place::Open);
        assert_eq!((p.shown(), p.runs()), (WALKS - 1, None), "slowed down inside");
    }

    #[test]
    fn cruise_goes_by_its_own_level_and_leaves_the_pace() {
        let (mut w, start) = (Walk::new(), Instant::now());
        w.both(|p| put(p, Place::Open));
        (0..5).for_each(|_| w.notch(false, false, start));
        let pace = w.pace.shown();
        w.start(false, Stage::Sprint);
        assert_eq!(w.now(false).shown(), pace, "as fast as it went");
        (0..30).for_each(|_| w.notch(true, false, start));
        assert_eq!((w.now(false).shown(), w.pace.shown()), (100, pace));
        assert_eq!(w.now(true).shown(), 100, "the key never slows it");
        (0..40).for_each(|_| w.notch(false, false, start));
        assert_eq!((w.cruise, w.pace.shown()), (None, pace), "scrolled off, and the rest is nobody's");
        w.notch(false, false, start + SPENT);
        assert_eq!(w.pace.shown(), pace - 1);
        // Slower than the pace: the key goes up to that.
        w.start(false, Stage::Sprint);
        (0..3).for_each(|_| w.notch(false, false, start + SPENT * 2));
        assert!(w.now(false).shown() < pace - 1 && w.now(true).shown() == pace - 1);
    }

    #[test]
    fn cruise_from_nothing_moves_and_from_a_sprint_sprints() {
        for place in [Place::Plain, Place::Open, INSIDE] {
            let mut w = Walk { pace: Pace { walk: 0, ..Pace::new() }, ..Walk::new() };
            w.both(|p| put(p, place));
            w.start(false, Stage::Sprint);
            assert_eq!(w.now(false).shown(), LEAST_CRUISE, "{place:?}");
        }
        let mut w = Walk::new();
        w.both(|p| put(p, Place::Open));
        w.start(true, Stage::Sprint);
        assert_eq!(w.now(false).runs(), Some(3.0));
        w.both(|p| put(p, INSIDE));
        assert_eq!(w.now(false).runs(), None, "through a door: a walk");
        w.both(|p| put(p, Place::Open));
        assert_eq!(w.now(false).runs(), Some(3.0), "and out again");
    }

    #[test]
    fn cruise_goes_as_fast_as_its_own_setting() {
        let (mut w, now) = (Walk::new(), Instant::now());
        let up_to = [Stage::Jog, Stage::Sprint];
        w.place(Place::Open, up_to, false);
        (0..30).for_each(|_| w.notch(true, false, now));
        assert_eq!((w.pace.shown(), w.pace.runs()), (100, Some(2.0)));
        w.start(false, up_to[1]);
        let cruise = w.now(false);
        assert_eq!((cruise.shown(), cruise.runs(), cruise.marks()), (JOGS, Some(2.0), Some(TO_SPRINT)), "as fast as it went");
        assert_eq!(cruise.shows(&w.pace), JOGS, "both on one bar");
        (0..30).for_each(|_| w.notch(true, false, now));
        w.place(Place::Open, up_to, false);
        assert_eq!((w.now(false).runs(), w.pace.runs()), (Some(3.0), Some(2.0)));
        // And slower than the pace.
        w.start(false, Stage::Walk);
        let cruise = w.now(false);
        assert_eq!((cruise.shown(), cruise.runs(), cruise.shows(&w.pace)), (100, None, 100));
    }

    #[test]
    fn cruise_ends_by_a_key_and_a_scene_but_not_by_an_aim() {
        let (mut w, start) = (Walk::new(), Instant::now());
        w.start(false, Stage::Sprint);
        assert!(!w.step(false, true, false, start) && !w.step(false, false, true, start + GONE * 9), "it waits");
        assert!(!w.step(false, false, false, start + GONE * 10), "a moment's doubt");
        assert!(!w.step(false, true, false, start + GONE * 11) && !w.step(false, false, false, start + GONE * 12));
        assert!(w.step(false, false, false, start + GONE * 13) && w.cruise.is_none());
        w.start(false, Stage::Sprint);
        assert!(w.step(true, true, false, start + GONE * 14) && !w.step(true, true, false, start + GONE * 14));
    }

    #[test]
    fn a_tap_lasts_until_the_character_stands_and_a_hold_until_let_go() {
        let (mut k, start) = (SprintKey::new(), Instant::now());
        let ms = |n: u64| start + Duration::from_millis(n);
        assert_eq!([k.step(true, true, ms(0)), k.step(true, true, ms(100)), k.step(true, false, ms(150)), k.step(true, false, ms(900))], [Sprints::Own, Sprints::Own, Sprints::Tapped, Sprints::Tapped]);
        assert_eq!([k.step(true, true, ms(1000)), k.step(true, true, ms(1300))], [Sprints::Tapped, Sprints::Now]);
        assert_eq!([k.step(true, false, ms(3000)), k.step(true, false, ms(4000))], [Sprints::Back; 2]);
        assert_eq!([k.step(true, true, ms(4100)), k.step(true, false, ms(4200))], [Sprints::Back, Sprints::Tapped], "a tap again");
        k.step(true, true, ms(5000));
        assert_eq!(k.step(true, true, ms(5300)), Sprints::Now);
        assert_eq!([k.step(false, true, ms(5400)), k.step(false, false, ms(5500)), k.step(true, false, ms(5600))], [Sprints::Own; 3], "stood");
        // From W to A, and then a stop.
        k.step(true, true, ms(6000));
        assert_eq!([k.step(true, false, ms(6100)), k.step(false, false, ms(6200)), k.step(true, false, ms(6250))], [Sprints::Tapped, Sprints::Own, Sprints::Tapped]);
        assert_eq!([k.step(false, false, ms(6300)), k.step(false, false, ms(6600)), k.step(true, false, ms(6700))], [Sprints::Own; 3]);
        // Tapped before setting off is no sprint.
        k.step(false, true, ms(7000));
        assert_eq!([k.step(false, false, ms(7100)), k.step(true, false, ms(7150))], [Sprints::Own; 2]);
        // The wheel has the last word.
        k.step(true, true, ms(8000));
        assert_eq!(k.step(true, false, ms(8100)), Sprints::Tapped);
        k.follow_bar();
        assert_eq!(k.step(true, false, ms(8200)), Sprints::Back);
    }

    #[test]
    fn a_mission_may_allow_a_jog() {
        assert_eq!([1.0, 1.25, 2.0, 3.0].map(Place::at_most), [INSIDE, INSIDE, Place::Held(Stage::Jog), Place::Open]);
        let (mut p, now) = (Pace::new(), Instant::now());
        put(&mut p, Place::Held(Stage::Jog));
        (0..30).for_each(|_| p.notch(true, false, now + REST));
        assert!(p.shown() > JOGS && p.sprint() == 3.0, "pushed through");
        put(&mut p, INSIDE);
        assert_eq!(p.shown(), WALKS, "less is allowed");
        put(&mut p, Place::Held(Stage::Jog));
        for n in 0..3 {
            p.notch(true, false, now + REST * (4 + n));
        }
        assert_eq!((p.shown(), p.runs().is_some(), p.sprint()), (WALKS + 3, true, 3.0), "allowed: nothing to push through");
        for n in 0..60 {
            p.notch(true, false, now + REST * (10 + n));
        }
        assert_eq!((p.shown(), p.runs()), (JOGS, Some(2.0)), "slow notches never do");
    }

    #[test]
    fn the_gap_is_the_players() {
        let now = Instant::now();
        for gap in [1, 10] {
            let mut p = Pace { gap, ..Pace::new() };
            put(&mut p, INSIDE);
            (0..gap).for_each(|_| p.notch(true, false, now));
            assert_eq!((p.shown(), p.push(now)), (WALKS, 100));
            p.notch(true, false, now);
            assert!(p.shown() > WALKS);
        }
    }

    #[test]
    fn every_part_may_begin_after_a_push() {
        let (now, all) = (Instant::now(), Pace { gaps: Gaps::All, ..Pace::new() });
        for place in [Place::Open, INSIDE, Place::Held(Stage::Jog)] {
            let mut p = all;
            put(&mut p, place);
            assert_eq!(p.stops(), [true; 2]);
            (0..PUSHES).for_each(|_| p.notch(true, false, now));
            assert_eq!(p.shown(), WALKS);
            (0..30).for_each(|_| {
                if p.shown() < JOGS {
                    p.notch(true, false, now);
                }
            });
            assert_eq!(p.shown(), JOGS, "never past it by one quick notch");
            (0..PUSHES).for_each(|_| p.notch(true, false, now));
            assert_eq!((p.shown(), p.push(now)), (JOGS, 100));
            p.notch(true, false, now);
            assert!(p.shown() > JOGS);
            (0..30).for_each(|_| p.notch(false, false, now));
            assert_eq!(p.shown(), 0, "down again with nothing in the way");
        }
        let mut p = Pace { gaps: Gaps::Off, ..all };
        put(&mut p, INSIDE);
        p.notch(true, false, now);
        assert_eq!((p.shown(), p.stops()), (WALKS + 1, [false; 2]));
        assert_eq!(all.stops(), [false; 2], "switched off");
    }

    #[test]
    fn the_run_goes_on_out_of_the_door() {
        let (mut p, now) = (Pace::new(), Instant::now());
        put(&mut p, INSIDE);
        (0..12).for_each(|_| p.notch(true, false, now));
        let run = p.shown();
        assert!(run > WALKS);
        put(&mut p, Place::Open);
        assert_eq!(p.shown(), run);
    }

    #[test]
    fn a_title_that_jogs_by_itself_begins_there() {
        let (mut p, now) = (Pace::new(), Instant::now());
        put(&mut p, Place::Open);
        p.by_itself(true);
        assert_eq!((p.shown(), p.runs(), p.stick()), (JOGS, None, 1.0), "the title's own jog");
        p.notch(true, false, now);
        assert!(p.runs().is_some_and(|speed| speed > 2.0));
        (0..8).for_each(|_| p.notch(false, false, now));
        assert_eq!((p.shown() <= WALKS, p.runs()), (true, None));
        assert!(p.stick() <= 0.5, "half the stick is its walk");
        let shown = p.shown();
        p.by_itself(false);
        assert_eq!(p.shown(), shown, "set by the wheel: stays");
    }

    #[test]
    fn every_level_of_the_walk_inside_is_reached() {
        let (mut p, start) = (Pace::new(), Instant::now());
        put(&mut p, INSIDE);
        for n in 1..=u32::from(WALKS) {
            p.notch(false, false, start + REST * n);
            assert_eq!(u32::from(p.shown()), u32::from(WALKS) - n);
        }
        assert_eq!(p.walk, 0);
    }

    #[test]
    fn two_keys_are_no_faster_than_one() {
        assert_eq!(stick([1.0, -1.0], 1.0), [1.0, -1.0], "whole: as ever");
        assert_eq!(stick([0.0, -1.0], 0.4), [0.0, -0.4]);
        assert_eq!(stick([0.0, 0.0], 0.4), [0.0, 0.0]);
        let [x, y] = stick([1.0, -1.0], 0.4);
        assert!((x.hypot(y) - 0.4).abs() < 1e-5 && x == -y);
        assert!((stick([0.5, 0.0], 0.4)[0] - 0.2).abs() < 1e-5, "an analog key's travel counts");
    }

    #[test]
    fn up_to_a_jog_the_bar_ends_with_it() {
        let (mut p, now) = (Pace::new(), Instant::now());
        p.place(Place::Open, Stage::Jog, false);
        assert_eq!((p.shown(), p.marks(), p.runs()), (50, Some(TO_JOG), None));
        (0..30).for_each(|_| p.notch(true, false, now));
        assert_eq!((p.shown(), p.runs(), p.sprint()), (100, Some(2.0), 3.0), "the key still sprints");
        assert_eq!((p.stops(), p.push(now)), ([false; 2], 0), "nothing after it");
        p.place(Place::Open, Stage::Sprint, false);
        assert_eq!((p.shown(), p.runs()), (JOGS, Some(2.0)), "as fast on the longer bar");
        (0..30).for_each(|_| p.notch(true, false, now));
        p.place(Place::Open, Stage::Jog, false);
        assert_eq!((p.shown(), p.runs()), (100, Some(2.0)));
        p.place(INSIDE, Stage::Jog, true);
        assert_eq!((p.shown(), p.allowed(), p.stops()), (50, 50, [true, false]));
    }

    #[test]
    fn what_the_title_allows_is_the_end_unless_told_otherwise() {
        let (mut p, now) = (Pace::new(), Instant::now());
        p.place(Place::Open, Stage::Sprint, false);
        (0..30).for_each(|_| p.notch(true, false, now));
        p.place(INSIDE, Stage::Sprint, false);
        assert_eq!((p.shown(), p.marks(), p.allowed(), p.by_key(), p.sprint()), (100, None, 100, false, 1.0), "all of the bar is the walk");
        (0..30).for_each(|_| p.notch(true, false, now));
        assert_eq!((p.runs(), p.stick()), (None, 1.0));
        p.place(Place::Open, Stage::Sprint, false);
        assert_eq!(p.runs(), Some(3.0), "out again");
        p.place(INSIDE, Stage::Sprint, false);
        p.notch(false, false, now);
        p.place(Place::Open, Stage::Sprint, false);
        assert_eq!(p.runs(), None, "slowed down inside");
        p.place(Place::Held(Stage::Jog), Stage::Sprint, false);
        (0..30).for_each(|_| p.notch(true, false, now));
        assert_eq!((p.shown(), p.runs(), p.sprint()), (100, Some(2.0), 2.0), "a mission's jog");
    }

    #[test]
    fn a_limited_sprint_key_goes_past_what_is_allowed_only_as_far_as_the_bar() {
        let now = Instant::now();
        let limited = || Pace { key_limited: true, ..Pace::new() };
        let mut p = limited();
        put(&mut p, INSIDE);
        assert_eq!((p.runs(), p.by_key()), (None, false), "below the green part: the title's own walk");
        (0..PUSHES + 5).for_each(|_| p.notch(true, false, now));
        let bar = p.runs().unwrap();
        assert!(bar > 1.0 && bar < 3.0);
        assert_eq!(p.sprint(), bar, "in it: the bar's");
        (0..30).for_each(|_| p.notch(true, false, now));
        assert_eq!(p.sprint(), 3.0);
        // A mission's jog: up to that by the key, whatever the bar says below it.
        let mut p = limited();
        put(&mut p, Place::Held(Stage::Jog));
        (0..3).for_each(|n| p.notch(true, false, now + REST * n));
        assert!(p.runs().is_some_and(|bar| bar < 2.0) && p.sprint() == 2.0);
        // The open has no limit.
        put(&mut p, Place::Open);
        assert_eq!((p.by_key(), p.sprint()), (true, 3.0));
        // Cruise begun with the key held is no way around it.
        let mut w = Walk { pace: limited(), ..Walk::new() };
        w.both(|p| put(p, INSIDE));
        w.start(true, Stage::Sprint);
        assert_eq!(w.now(false).runs(), None);
    }

    #[test]
    fn a_walk_only_wheel_leaves_the_run_to_the_key() {
        let (mut p, now) = (Pace::new(), Instant::now());
        for (place, anywhere, by_key) in [(Place::Open, false, false), (Place::Open, true, false), (INSIDE, false, false), (INSIDE, true, true)] {
            p.place(place, Stage::Walk, anywhere);
            (0..30).for_each(|_| p.notch(true, false, now));
            assert_eq!((p.shown(), p.marks(), p.runs(), p.by_key()), (100, None, None, by_key), "{place:?}");
        }
        assert_eq!(p.sprint(), 3.0);
    }
}
