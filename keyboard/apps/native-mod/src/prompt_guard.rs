//! The keys of the melee attacks (R, and the left mouse while no firearm is in hand) do other things too, and an attack
//! with those is not wanted:
//!
//! - A key pressed on a prompt of its own (dance, hold hands, cancel a throw) is that prompt's only. On a prompt to hold
//!   (put down) a quick tap still attacks, as the key is let go.
//! - With a firearm out, the reload key reloads at a tap, and attacks only once held: next to someone it hit them.
//! - The grab's key (E, the interact key too) grabs no one on any other action's prompt on that key ("You
//!   drive" to a partner). Letting go of someone is not held back by a prompt, as they could then not be let go of.
//! - A press in the weapon wheel or the character selector, which slow time down, is theirs: it neither grabs nor lets
//!   go, so someone held stays held.
//!
//! Only the attacks and the grab are held back: whatever else is on the key has it from the start, so the title times
//! its own holds.
//!
//! The title's prompt widgets are remembered as it updates them, and read again as a key goes down: one that stays on
//! screen is not built again. What a press found stays until it is let go, as the prompt is often gone at once.
//! After TrueKeys' PRs #214 and #307.

use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::native_input::{BIN_THROW, RT_SOURCE, action_hash, copy, is_grab, is_grab_release, is_melee_attack, key_of_held, our_window_in_front, rd_u32, rd_u64, vk_down};
use crate::native_live::{self, Live, Standin};

/// A prompt widget's update, and the one call to it.
const UPDATE: usize = 0x0059_1980;
const UPDATE_CALL: usize = 0x058c_95a6;
type Update = unsafe extern "win64" fn(usize, usize) -> u64;
/// What finds a prompt's icons, `(_, text, list)`, and the calls to it for prompts. The list: up to 6 icons, their count at `+0x18`.
const RESOLVE: usize = 0x05b6_c900;
const RESOLVE_CALLS: [usize; 2] = [0x01be_3e06, 0x01be_4755];
type Resolve = unsafe extern "win64" fn(usize, usize, usize) -> u8;

/// In a widget: its parent, its flags (`0x400`: hidden), whether it is shown, its text and how many icons it has.
const PARENT: usize = 0x70;
const FLAGS: usize = 0x148;
const SHOWN: usize = 0x155;
const TOKEN: usize = 0x160;
const ICONS: usize = 0x1c8;

const X_SOURCE: u32 = 0x3007;
const LEFT_MOUSE: u32 = 0x01;
/// How long a prompt counts after it was last seen: the title may be building its icons again as the key comes.
const FRESH: Duration = Duration::from_millis(120);
const LOOK_EVERY: Duration = Duration::from_millis(50);
const MOST_WIDGETS: usize = 48;
/// From here a press is a hold.
const HOLD: Duration = Duration::from_millis(220);
/// How long the attack of a tap is pressed, once the key is let go.
const STRIKE: Duration = Duration::from_millis(120);

/// An action that prompts on foot ask for, on a controller button that shares its key with the attacks.
struct Prompt {
    name: &'static str,
    hash: u32,
    button: u32,
    /// Always to be held. Others are when their button is drawn more than once, for the ring around it.
    hold: bool,
}

static PROMPTS: LazyLock<Vec<Prompt>> = LazyLock::new(|| {
    let named = |button, names: &[&'static str]| names.iter().map(|&name| Prompt { name, hash: action_hash(name), button, hold: false }).collect::<Vec<_>>();
    let mut all = named(
        RT_SOURCE,
        &["INPUT_CONTEXT_RT", "INPUT_SCRIPT_RT", "INPUT_ATTACK", "INPUT_TOGGLE_HAND_HOLD", "INPUT_DANCE", "INPUT_DANCE_MOVE_B", "INPUT_EMOTE_DANCE"],
    );
    all.extend(named(
        X_SOURCE,
        &[
            "INPUT_THROW_CANCEL",
            "INPUT_CONTEXT_X",
            "INPUT_SCRIPT_RLEFT",
            "INPUT_RELOAD",
            "INPUT_SHOVE",
            "INPUT_INTERACT_NEG",
            "INPUT_INTERACT_LOCKON_NEG",
            "INPUT_VEH_SMASH_WINDOW",
            "INPUT_DANCE_TOGGLE_INTIMATE",
            "INPUT_DANCE_FLOURISH",
            "INPUT_DANCE_MOVE_C",
        ],
    ));
    // No names known.
    let unnamed = |name, hash, button, hold| Prompt { name, hash, button, hold };
    all.extend([
        unnamed("0x0d1cac3e (throw away at a bin)", BIN_THROW, RT_SOURCE, false),
        unnamed("0xa9f2f468 (put down)", 0xa9f2_f468, X_SOURCE, true),
        unnamed("0x71d60860", 0x71d6_0860, X_SOURCE, false),
        unnamed("0x28ca46bf", 0x28ca_46bf, X_SOURCE, false),
    ]);
    all
});

/// The widgets last updated with such a prompt: address and vtable. Any may be gone since, so they are only read by copy.
static WIDGETS: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

/// The actions a prompt's text names: `~INPUT_A~`, `INPUTHC_0x07b8beaf|0`, several apart by commas.
fn actions(token: &str) -> impl Iterator<Item = u32> + '_ {
    token.split(',').filter_map(|part| {
        let name = part.trim().trim_start_matches('~').split(['~', '|']).next()?;
        match name.strip_prefix("INPUTHC_0x") {
            Some(hex) => u32::from_str_radix(hex, 16).ok(),
            None => name.starts_with("INPUT_").then(|| action_hash(name)),
        }
    })
}

/// Whether `token` is a prompt to follow: one of [`PROMPTS`], or an attack's own (a door to break open).
fn followed(token: &str) -> bool {
    actions(token).any(|hash| is_melee_attack(hash) || PROMPTS.iter().any(|p| p.hash == hash))
}

/// Whether `token` is a prompt on a key of the grab, for something else.
fn on_grab_key(live: &Live, token: &str) -> bool {
    let keys = grab_keys(live);
    actions(token).any(|hash| keys.iter().any(|&vk| takes_grab(live, hash, vk)))
}

/// Whether a prompt for `action` has `vk` for itself, and not for the grab. The controller button is known for
/// [`PROMPTS`] alone: others count by their own line.
fn takes_grab(live: &Live, action: u32, vk: u32) -> bool {
    let button = PROMPTS.iter().find(|p| p.hash == action).map_or(0, |p| p.button);
    !is_grab(action) && !is_grab_release(action) && works(live, action, button, vk)
}

/// Whether `vk` works `action`, by its own line or by its controller button's.
fn works(live: &Live, action: u32, button: u32, vk: u32) -> bool {
    let line = live.actions.get(&action);
    line.is_some_and(|a| a.keys.contains(&vk)) || (!line.is_some_and(|a| a.blocked) && live.buttons.get(&button).is_some_and(|keys| keys.contains(&vk)))
}

fn fresh(at: Option<Instant>, now: Instant) -> bool {
    at.is_some_and(|at| now.saturating_duration_since(at) <= FRESH)
}

/// When each of [`PROMPTS`] was last seen, and seen as one to hold; an attack's own prompt; and every action's, for the
/// grab.
#[derive(Default)]
struct Hints {
    seen: Vec<[Option<Instant>; 2]>,
    melee: Option<Instant>,
    any: Vec<(u32, Instant)>,
}

static HINTS: Mutex<Hints> = Mutex::new(Hints { seen: Vec::new(), melee: None, any: Vec::new() });

/// The prompts on one key now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Asked {
    tap: Option<&'static str>,
    hold: Option<&'static str>,
    melee: bool,
}

impl Hints {
    /// `ring`: its button is drawn more than once. That holds for as long as the prompt stays.
    fn observe(&mut self, token: &str, ring: bool, now: Instant) {
        self.seen.resize(PROMPTS.len(), [None; 2]);
        self.any.retain(|&(_, at)| fresh(Some(at), now));
        for hash in actions(token) {
            self.any.retain(|a| a.0 != hash);
            self.any.push((hash, now));
            if is_melee_attack(hash) {
                self.melee = Some(now);
            }
            for (_, [seen, held]) in PROMPTS.iter().zip(&mut self.seen).filter(|(p, _)| p.hash == hash) {
                if ring || (fresh(*seen, now) && fresh(*held, now)) {
                    *held = Some(now);
                }
                *seen = Some(now);
            }
        }
    }

    fn on(&self, live: &Live, vk: u32, now: Instant) -> Asked {
        let mut asked = Asked { melee: fresh(self.melee, now), ..Asked::default() };
        for (prompt, [seen, held]) in PROMPTS.iter().zip(&self.seen) {
            if !fresh(*seen, now) || !works(live, prompt.hash, prompt.button, vk) {
                continue;
            }
            // The left mouse never attacks on a prompt. Cancelling a throw is a tap, whatever is drawn around it.
            let hold = vk != LEFT_MOUSE && prompt.name != "INPUT_THROW_CANCEL" && (prompt.hold || fresh(*held, now));
            let place = if hold { &mut asked.hold } else { &mut asked.tap };
            place.get_or_insert(prompt.name);
        }
        asked
    }

    /// The action of a prompt that has `vk` for itself, and not for the grab.
    fn over_grab(&self, live: &Live, vk: u32, now: Instant) -> Option<u32> {
        self.any.iter().find(|&&(hash, at)| fresh(Some(at), now) && takes_grab(live, hash, vk)).map(|a| a.0)
    }
}

/// The text at `at`, not read past its page: the next one may not be there.
fn text(read: impl Fn(u64, usize) -> Option<Vec<u8>>, at: u64) -> Option<String> {
    let mut bytes = read(at, 96.min(0x1000 - (at & 0xfff) as usize))?;
    let end = bytes.iter().position(|&b| b == 0)?;
    bytes.truncate(end);
    String::from_utf8(bytes).ok()
}

fn shown(widget: &[u8]) -> bool {
    rd_u32(widget, FLAGS) & 0x400 == 0 && widget[SHOWN] == 1
}

/// The text of the widget at `at` while it is on screen, with everything it is in.
fn on_screen(read: impl Fn(u64, usize) -> Option<Vec<u8>>, (at, vtable): (u64, u64)) -> Option<String> {
    let widget = read(at, ICONS + 4)?;
    if rd_u64(&widget, 0) != vtable || !shown(&widget) || rd_u32(&widget, ICONS).cast_signed() <= 0 {
        return None;
    }
    let token = text(&read, rd_u64(&widget, TOKEN))?;
    let (mut child, mut parent) = (at, rd_u64(&widget, PARENT));
    for _ in 0..32 {
        if parent == 0 || parent == child {
            return Some(token);
        }
        let panel = read(parent, SHOWN + 1)?;
        if !shown(&panel) {
            return None;
        }
        (child, parent) = (parent, rd_u64(&panel, PARENT));
    }
    None
}

unsafe extern "win64" fn update(widget: usize, context: usize) -> u64 {
    let base = crate::native_input::BASE.load(std::sync::atomic::Ordering::Relaxed);
    // SAFETY: the title's own function, with its own arguments.
    let result = unsafe { std::mem::transmute::<usize, Update>(base + UPDATE)(widget, context) };
    let at = widget as u64;
    let token = copy(at, TOKEN + 8).and_then(|w| Some((rd_u64(&w, 0), text(copy, rd_u64(&w, TOKEN))?)));
    if let Some((vtable, token)) = token
        && (followed(&token) || native_live::read(|live| on_grab_key(live, &token)))
    {
        remember(&mut WIDGETS.lock().unwrap_or_else(PoisonError::into_inner), at, vtable);
    }
    result
}

unsafe extern "win64" fn resolve(this: usize, token: usize, list: usize) -> u8 {
    let base = crate::native_input::BASE.load(std::sync::atomic::Ordering::Relaxed);
    // SAFETY: the title's own function, with its own arguments.
    let result = unsafe { std::mem::transmute::<usize, Resolve>(base + RESOLVE)(this, token, list) };
    if let Some(token) = text(copy, token as u64).filter(|t| followed(t) || native_live::read(|live| on_grab_key(live, t)))
        && let Some(icons) = copy(list as u64, 0x1c)
    {
        HINTS.lock().unwrap_or_else(PoisonError::into_inner).observe(&token, ringed(&icons), Instant::now());
    }
    result
}

/// Whether a list of icons is one button drawn more than once.
fn ringed(list: &[u8]) -> bool {
    let count = (rd_u32(list, 0x18) as usize).min(6);
    count > 1 && (1..count).all(|n| rd_u32(list, n * 4) == rd_u32(list, 0))
}

/// The oldest goes when there are too many.
fn remember(widgets: &mut Vec<(u64, u64)>, at: u64, vtable: u64) {
    if let Some(known) = widgets.iter_mut().find(|w| w.0 == at) {
        known.1 = vtable;
        return;
    }
    if widgets.len() >= MOST_WIDGETS {
        widgets.remove(0);
    }
    widgets.push((at, vtable));
}

/// Before the title runs.
pub fn install(base: usize) {
    let to: Update = update;
    // SAFETY: this build, whose code no thread runs yet; `update` has the function's signature.
    match unsafe { larp_loader::callhook::replace_call(base + UPDATE_CALL, base + UPDATE, to as usize) } {
        Ok(()) => tracing::info!("native input: a key pressed on a prompt does not attack too"),
        Err(e) => tracing::warn!(error = %e, "native input: prompts not followed; a key pressed on one attacks too"),
    }
    let to: Resolve = resolve;
    for call in RESOLVE_CALLS {
        // SAFETY: as above, with `resolve`.
        if let Err(e) = unsafe { larp_loader::callhook::replace_call(base + call, base + RESOLVE, to as usize) } {
            tracing::warn!(error = %e, "native input: prompts to hold are not all told from those to tap");
        }
    }
}

/// A key of the attacks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Press {
    #[default]
    Up,
    /// It attacks.
    Free,
    /// It does not, until it is let go.
    Blocked,
    /// On a prompt to hold: it attacks if let go before then.
    Tap(Instant),
    /// The reload key with a firearm out: it attacks from then on.
    Reload(Instant),
}

/// What a frame has for one key.
#[derive(Clone, Copy, Debug)]
struct Frame {
    now: Instant,
    down: bool,
    asked: Asked,
    /// The game has the keys: no menu, phone or weapon wheel.
    play: bool,
    firearm: bool,
    /// The key reloads now: on foot, a firearm out.
    reload: bool,
    /// The player has just got out of a vehicle.
    got_out: bool,
}

impl Press {
    /// The key after a frame, and whether its tap attacks now.
    fn step(self, f: Frame) -> (Self, bool) {
        let (now, asked) = (f.now, f.asked);
        if !f.down {
            let strikes = matches!(self, Self::Tap(until) if now < until && f.play && !f.firearm && asked.tap.is_none());
            return (Self::Up, strikes);
        }
        let next = match self {
            Self::Up if asked.tap.is_some() => Self::Blocked,
            Self::Up if asked.hold.is_some() => Self::Tap(now + HOLD),
            Self::Up if f.reload && !asked.melee => Self::Reload(now + HOLD),
            Self::Up => Self::Free,
            // Held since the vehicle: a press of its own first.
            Self::Free if f.got_out && f.reload => Self::Blocked,
            Self::Tap(until) if now >= until || !f.play || asked.tap.is_some() => Self::Blocked,
            Self::Reload(_) if !f.reload || asked.tap.is_some() || asked.hold.is_some() => Self::Blocked,
            Self::Reload(from) if now >= from => Self::Free,
            same => same,
        };
        (next, false)
    }
}

#[derive(Default)]
struct Keys {
    looked: Option<Instant>,
    on_foot: bool,
    presses: Vec<(u32, Press)>,
    /// The key whose tap attacks, and until when.
    strike: Option<(u32, Instant)>,
    /// The keys of the grab and its release that are down: found as they go down, kept until they are let go.
    grabs: Vec<(u32, Grab)>,
}

/// What a press of a key of the grab may do.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grab {
    grab: bool,
    release: bool,
}

impl Grab {
    /// `prompt`: one has the key for itself. `slowed`: the weapon wheel or the character selector is up.
    fn pressed(prompt: bool, slowed: bool) -> Self {
        Self { grab: !prompt && !slowed, release: !slowed }
    }
}

/// The weapon wheel or the character selector is up. The selector is, for as long as its key is held.
fn slowed(live: &Live) -> bool {
    static SELECTOR: LazyLock<u32> = LazyLock::new(|| action_hash("INPUT_SHOW_SWITCH_CHARACTER"));
    larp_hle::native::wheel_shown() || key_of_held(live, &[*SELECTOR])
}

static KEYS: Mutex<Keys> = Mutex::new(Keys { looked: None, on_foot: false, presses: Vec::new(), strike: None, grabs: Vec::new() });

/// The keys of the attacks.
fn melee_keys(live: &Live) -> Vec<u32> {
    keys_of(live, is_melee_attack)
}

/// The keys of the grab.
fn grab_keys(live: &Live) -> Vec<u32> {
    keys_of(live, is_grab)
}

fn keys_of(live: &Live, of: impl Fn(u32) -> bool) -> Vec<u32> {
    let mut keys: Vec<u32> = live.actions.iter().filter(|(hash, _)| of(**hash)).flat_map(|(_, a)| a.keys.iter().copied()).collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// Each frame, before the keys are fed. The title's update thread only. `phone`: the phone is out.
pub fn step(phone: bool) {
    let now = Instant::now();
    let captured = our_window_in_front() && larp_hle::native::mouse_captured();
    let play = captured && !phone && !larp_hle::native::wheel_shown();
    let firearm = captured && crate::middle_finger::firearm_out() == Some(true);
    let on_foot = captured && crate::middle_finger::on_foot();
    let mut keys = KEYS.lock().unwrap_or_else(PoisonError::into_inner);
    let got_out = on_foot && !std::mem::replace(&mut keys.on_foot, on_foot);
    native_live::read(|live| {
        let was = std::mem::take(&mut keys.presses);
        let held: Vec<(u32, Press, bool)> =
            melee_keys(live).into_iter().map(|vk| (vk, was.iter().find(|k| k.0 == vk).map_or(Press::Up, |k| k.1), vk_down(vk))).collect();
        let grabbed = std::mem::take(&mut keys.grabs);
        let grabs: Vec<(u32, Option<Grab>)> =
            keys_of(live, |action| is_grab(action) || is_grab_release(action)).into_iter().filter(|&vk| vk_down(vk)).map(|vk| (vk, grabbed.iter().find(|g| g.0 == vk).map(|g| g.1))).collect();
        let wanted = grabs.iter().any(|g| g.1.is_none()) || held.iter().any(|&(_, was, down)| down && was == Press::Up || matches!(was, Press::Tap(_) | Press::Reload(_)));
        if captured && (wanted || keys.looked.is_none_or(|t| now.saturating_duration_since(t) >= LOOK_EVERY)) {
            keys.looked = Some(now);
            let widgets = WIDGETS.lock().unwrap_or_else(PoisonError::into_inner).clone();
            // Read before the hints are locked: the title's own threads wait for those.
            let tokens: Vec<String> = widgets.into_iter().filter_map(|w| on_screen(copy, w)).collect();
            let mut hints = HINTS.lock().unwrap_or_else(PoisonError::into_inner);
            for token in tokens {
                hints.observe(&token, false, now);
            }
        }
        for (vk, was) in grabs {
            let may = was.unwrap_or_else(|| {
                let over = if captured { HINTS.lock().unwrap_or_else(PoisonError::into_inner).over_grab(live, vk, now) } else { None };
                let slowed = captured && slowed(live);
                if slowed {
                    tracing::info!(key = vk, "native input: the key is the wheel's or the selector's, no grab or release until it is let go");
                } else if let Some(action) = over {
                    tracing::info!(key = vk, prompt = format_args!("{action:#010x}"), "native input: the key is the prompt's, no grab until it is let go");
                }
                Grab::pressed(over.is_some(), slowed)
            });
            keys.grabs.push((vk, may));
        }
        for (vk, was, down) in held {
            let asked = if captured { HINTS.lock().unwrap_or_else(PoisonError::into_inner).on(live, vk, now) } else { Asked::default() };
            let reload = play && on_foot && firearm && vk != LEFT_MOUSE && works(live, action_hash("INPUT_RELOAD"), X_SOURCE, vk);
            let (press, strikes) = was.step(Frame { now, down, asked, play, firearm, reload, got_out });
            if was == Press::Up {
                match press {
                    Press::Blocked => tracing::info!(key = vk, prompt = asked.tap, "native input: the key is the prompt's, no melee until it is let go"),
                    Press::Tap(_) => tracing::info!(key = vk, prompt = asked.hold, "native input: the key is on a prompt to hold, melee only at a tap"),
                    _ => {}
                }
            }
            if strikes {
                tracing::info!(key = vk, "native input: a tap on a prompt to hold, melee");
                keys.strike = Some((vk, now + STRIKE));
            }
            keys.presses.push((vk, press));
        }
    });
    if !play || keys.strike.is_some_and(|(_, until)| now >= until) {
        keys.strike = None;
    }
}

/// Whether `vk`, held, may work the attacks.
pub fn melee_free(vk: u32) -> bool {
    KEYS.lock().unwrap_or_else(PoisonError::into_inner).presses.contains(&(vk, Press::Free))
}

/// Whether `vk`, held, may grab someone.
pub fn grab_free(vk: u32) -> bool {
    KEYS.lock().unwrap_or_else(PoisonError::into_inner).grabs.iter().any(|g| g.0 == vk && g.1.grab)
}

/// Whether `vk`, held, is no prompt's: a key of the grab on a prompt is that prompt's alone (E is the turn signal at the wheel as well).
pub fn off_prompts(live: &Live, vk: u32) -> bool {
    !grab_keys(live).contains(&vk) || grab_free(vk)
}

/// Whether `vk`, held, may let go of someone.
pub fn release_free(vk: u32) -> bool {
    KEYS.lock().unwrap_or_else(PoisonError::into_inner).grabs.iter().any(|g| g.0 == vk && g.1.release)
}

/// Whether the tap of a key that is up again presses `standin`, an attack's.
pub fn strikes(live: &Live, standin: Standin) -> bool {
    standin.own
        && is_melee_attack(standin.action)
        && KEYS.lock().unwrap_or_else(PoisonError::into_inner).strike.is_some_and(|(vk, _)| live.actions.get(&standin.action).is_some_and(|a| a.keys.contains(&vk)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_input::{DEFAULT_BINDINGS, pad_source};

    const R: u32 = b'R' as u32;
    const PUT_DOWN: &str = "~INPUTHC_0xa9f2f468~";

    fn live(text: &str) -> Live {
        native_live::parse(text, pad_source)
    }

    /// What `tokens` ask of `vk`; `ring`: drawn as ones to hold.
    fn asked(live: &Live, vk: u32, tokens: &[&str], ring: bool) -> Asked {
        let (mut hints, now) = (Hints::default(), Instant::now());
        for token in tokens {
            hints.observe(token, ring, now);
        }
        hints.on(live, vk, now)
    }

    #[test]
    fn prompts_are_known_by_name_and_hash_on_their_own_key() {
        let stock = live(DEFAULT_BINDINGS);
        for token in ["INPUT_CONTEXT_RT", "~INPUT_DANCE~", "INPUTHC_0x07b8beaf|0", "~INPUTHC_0x2f342465~", "~INPUTHC_0x0d1cac3e~", "INPUT_CONTEXT_LT,INPUT_SCRIPT_RT"] {
            assert!(asked(&stock, LEFT_MOUSE, &[token], false).tap.is_some(), "{token}");
            assert_eq!(asked(&stock, R, &[token], false), Asked::default(), "{token}");
        }
        for token in ["INPUT_THROW_CANCEL", "INPUTHC_0x83809060", "INPUT_CONTEXT_X", "INPUT_RELOAD", "INPUTHC_0x28ca46bf", "INPUT_SHOVE"] {
            assert!(asked(&stock, R, &[token], false).tap.is_some(), "{token}");
            assert_eq!(asked(&stock, LEFT_MOUSE, &[token], false), Asked::default(), "{token}");
        }
        for token in ["", "Dance", "INPUT_CONTEXT_LT", "INPUT_FRONTEND_ACCEPT", "INPUTHC_0xzz"] {
            assert!(!followed(token), "{token}");
        }
        assert_eq!(asked(&stock, R, &["INPUT_MELEE_ATTACK_HOLD_ON"], false), Asked { melee: true, ..Asked::default() });
    }

    #[test]
    fn a_prompt_moved_to_another_key_leaves_the_old_one() {
        let on = |text: &str| asked(&live(text), LEFT_MOUSE, &["INPUT_DANCE"], false).tap.is_some();
        assert!(!on("RT = Mouse1\nINPUT_DANCE = none, G\n"));
        assert!(!on("RT = Mouse4\n"));
        assert!(on("RT = Mouse4\nINPUT_DANCE = none, Mouse1\n"));
        let moved = live("X = Z\n");
        assert!(asked(&moved, b'Z' as u32, &[PUT_DOWN], false).hold.is_some());
        assert_eq!(asked(&moved, R, &[PUT_DOWN], false), Asked::default());
    }

    #[test]
    fn prompts_to_hold_are_told_from_those_to_tap() {
        let stock = live(DEFAULT_BINDINGS);
        let is_hold = |a: Asked| a.hold.is_some() && a.tap.is_none();
        assert!(is_hold(asked(&stock, R, &[PUT_DOWN], false)));
        assert!(is_hold(asked(&stock, R, &["INPUT_CONTEXT_X"], true)));
        assert!(!is_hold(asked(&stock, R, &["INPUT_THROW_CANCEL"], true)));
        assert!(asked(&stock, LEFT_MOUSE, &["INPUT_CONTEXT_RT"], true).tap.is_some(), "the left mouse");

        // Drawn with a ring once, then only seen: still one to hold. Gone for a while, it is asked again.
        let (mut hints, start) = (Hints::default(), Instant::now());
        let ms = Duration::from_millis;
        hints.observe("INPUT_CONTEXT_X", true, start);
        for n in 1..20 {
            hints.observe("INPUT_CONTEXT_X", false, start + ms(50 * n));
        }
        assert!(is_hold(hints.on(&stock, R, start + ms(960))));
        assert_eq!(hints.on(&stock, R, start + ms(1200)), Asked::default());
        hints.observe("INPUT_CONTEXT_X", false, start + ms(1300));
        assert!(!is_hold(hints.on(&stock, R, start + ms(1300))));
    }

    #[test]
    fn any_other_prompt_on_the_grabs_key_comes_first() {
        const E: u32 = b'E' as u32;
        let over = |live: &Live, vk: u32, token: &str| {
            let (mut hints, now) = (Hints::default(), Instant::now());
            hints.observe(token, false, now);
            let over = hints.over_grab(live, vk, now).is_some();
            assert_eq!(over, on_grab_key(live, token), "{token}");
            assert_eq!(hints.over_grab(live, vk, now + FRESH * 2), None, "{token}: gone");
            over
        };
        let stock = live(DEFAULT_BINDINGS);
        assert_eq!(grab_keys(&stock), [E]);
        assert!(over(&stock, E, "~INPUT_SCRIPT_RDOWN~"));
        let apart = live("INPUT_MELEE_GRAPPLE = none, T\nINPUT_SCRIPT_RDOWN = none, E\n");
        assert!(!over(&apart, b'T' as u32, "~INPUT_SCRIPT_RDOWN~"));

        let moved = live(
            "X = R\nINPUT_MELEE_GRAPPLE = none, E\nINPUT_MELEE_GRAPPLE_RELEASE = none, E\n\
             INPUT_SCRIPT_RDOWN = none, E\nINPUT_CONTEXT = none, E\nINPUT_DANCE = none, G\n",
        );
        for token in ["~INPUT_SCRIPT_RDOWN~", "INPUT_CONTEXT", "INPUT_DANCE,INPUT_CONTEXT"] {
            assert!(over(&moved, E, token), "{token}");
        }
        for token in ["INPUT_MELEE_GRAPPLE", "INPUT_MELEE_GRAPPLE_RELEASE", "INPUT_DANCE", "INPUT_RELOAD", "INPUT_JUMP"] {
            assert!(!over(&moved, E, token), "{token}");
        }
        // By a controller button's line, for the prompts whose button is known.
        assert!(over(&live("X = R\nINPUT_MELEE_GRAPPLE = none, R\n"), R, "INPUT_RELOAD"));
    }

    #[test]
    fn a_prompt_holds_back_the_grab_and_a_slowed_screen_its_release_too() {
        for (prompt, slowed, grab, release) in [(false, false, true, true), (true, false, false, true), (false, true, false, false), (true, true, false, false)] {
            assert_eq!(Grab::pressed(prompt, slowed), Grab { grab, release }, "{prompt} {slowed}");
        }
        assert!(!live(DEFAULT_BINDINGS).actions[&action_hash("INPUT_SHOW_SWITCH_CHARACTER")].keys.is_empty(), "how the selector is told");
    }

    #[test]
    fn a_ring_is_one_icon_repeated() {
        let list = |icons: [u32; 6], count: u32| icons.into_iter().chain([count]).flat_map(u32::to_le_bytes).collect::<Vec<u8>>();
        assert!(ringed(&list([32, 32, 0, 0, 0, 0], 2)));
        assert!(!ringed(&list([32, 37, 0, 0, 0, 0], 2)));
        assert!(!ringed(&list([32, 0, 0, 0, 0, 0], 1)) && !ringed(&list([0; 6], 0)));
    }

    fn frame(now: Instant, down: bool) -> Frame {
        Frame { now, down, asked: Asked::default(), play: true, firearm: false, reload: false, got_out: false }
    }

    const TAP: Asked = Asked { tap: Some("tap"), hold: None, melee: false };
    const TO_HOLD: Asked = Asked { tap: None, hold: Some("hold"), melee: false };

    #[test]
    fn what_a_press_found_stays_until_it_is_let_go() {
        let now = Instant::now();
        for (asked, state) in [(TAP, Press::Blocked), (Asked::default(), Press::Free)] {
            assert_eq!(Press::Up.step(Frame { asked, ..frame(now, true) }), (state, false));
            // Whatever prompt comes or goes.
            for later in [TAP, TO_HOLD, Asked::default()] {
                assert_eq!(state.step(Frame { asked: later, ..frame(now + HOLD * 2, true) }), (state, false));
            }
            assert_eq!(state.step(frame(now, false)), (Press::Up, false));
        }
    }

    #[test]
    fn put_down_attacks_at_a_tap_only() {
        let now = Instant::now();
        let ms = Duration::from_millis(1);
        let (press, _) = Press::Up.step(Frame { asked: TO_HOLD, ..frame(now, true) });
        assert_eq!(press, Press::Tap(now + HOLD));
        // The prompt may be gone at once.
        assert_eq!(press.step(frame(now + HOLD - ms, true)), (press, false));
        assert_eq!(press.step(frame(now + HOLD - ms, false)), (Press::Up, true));
        assert_eq!(press.step(frame(now + HOLD, false)), (Press::Up, false));
        assert_eq!(press.step(frame(now + HOLD, true)), (Press::Blocked, false));
        // A throw to cancel comes up, a menu opens, or a firearm is out: no attack.
        let let_go = frame(now + ms, false);
        for f in [Frame { asked: TAP, ..let_go }, Frame { play: false, ..let_go }, Frame { firearm: true, ..let_go }] {
            assert_eq!(press.step(f), (Press::Up, false));
        }
        for f in [Frame { asked: TAP, ..frame(now, true) }, Frame { play: false, ..frame(now, true) }] {
            assert_eq!(press.step(f), (Press::Blocked, false));
        }
    }

    #[test]
    fn with_a_firearm_a_tap_reloads_and_a_hold_attacks() {
        let now = Instant::now();
        let ms = Duration::from_millis(1);
        let armed = |at, down| Frame { firearm: true, reload: true, ..frame(at, down) };
        let (press, _) = Press::Up.step(armed(now, true));
        assert_eq!(press, Press::Reload(now + HOLD));
        assert_eq!(press.step(armed(now + HOLD - ms, true)), (press, false));
        assert_eq!(press.step(armed(now + HOLD - ms, false)), (Press::Up, false), "a tap");
        assert_eq!(press.step(armed(now + HOLD, true)), (Press::Free, false), "a hold");
        // A prompt, a menu, the firearm put away.
        for f in [Frame { asked: TAP, ..armed(now, true) }, Frame { asked: TO_HOLD, ..armed(now, true) }, Frame { reload: false, ..armed(now, true) }] {
            assert_eq!(press.step(f), (Press::Blocked, false));
        }
        // At a door to break open it attacks at once.
        let door = Asked { melee: true, ..Asked::default() };
        assert_eq!(Press::Up.step(Frame { asked: door, ..armed(now, true) }), (Press::Free, false));
        // Held since the vehicle.
        assert_eq!(Press::Free.step(Frame { got_out: true, ..armed(now, true) }), (Press::Blocked, false));
    }

    #[test]
    fn the_shipped_attacks_are_on_r_and_the_left_mouse() {
        let stock = live(DEFAULT_BINDINGS);
        assert_eq!(melee_keys(&stock), [LEFT_MOUSE, R]);
        assert!(works(&stock, action_hash("INPUT_RELOAD"), X_SOURCE, R));
    }

    #[test]
    fn a_widget_counts_only_while_it_and_its_panel_are_shown() {
        const VTABLE: u64 = 0x1234;
        let widget = |parent: u64| {
            let mut w = vec![0u8; ICONS + 4];
            w[..8].copy_from_slice(&VTABLE.to_le_bytes());
            w[PARENT..PARENT + 8].copy_from_slice(&parent.to_le_bytes());
            w[SHOWN] = 1;
            w[TOKEN..TOKEN + 8].copy_from_slice(&0x3000u64.to_le_bytes());
            w[ICONS] = 1;
            w
        };
        let check = |w: &[u8], panel: &[u8]| {
            let read = |at: u64, len: usize| match at {
                0x1000 => Some(w[..len].to_vec()),
                0x2000 => Some(panel[..len].to_vec()),
                0x3000 => Some(b"INPUT_DANCE\0".to_vec()),
                _ => None,
            };
            on_screen(read, (0x1000, VTABLE)).is_some()
        };
        let (good, panel) = (widget(0x2000), widget(0));
        assert!(check(&good, &panel));
        for (at, value) in [(FLAGS + 1, 4), (SHOWN, 0), (ICONS, 0), (0, 0)] {
            let mut bad = good.clone();
            bad[at] = value;
            assert!(!check(&bad, &panel), "{at:#x}");
        }
        for (at, value) in [(FLAGS + 1, 4), (SHOWN, 0)] {
            let mut hidden = panel.clone();
            hidden[at] = value;
            assert!(!check(&good, &hidden), "panel {at:#x}");
        }
        assert!(on_screen(|_, _| None, (0x1000, VTABLE)).is_none());
    }

    #[test]
    fn the_oldest_widget_makes_room() {
        let mut widgets = Vec::new();
        for at in 0..=MOST_WIDGETS as u64 {
            remember(&mut widgets, at, 1);
        }
        remember(&mut widgets, 5, 2);
        assert_eq!(widgets.len(), MOST_WIDGETS);
        assert!(!widgets.iter().any(|w| w.0 == 0) && widgets.contains(&(5, 2)));
    }
}
