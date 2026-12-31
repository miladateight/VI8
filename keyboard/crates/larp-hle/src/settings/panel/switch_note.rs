//! Switching to a key profile with its key in play ([`crate::settings::profile_keys`]), and the short message over
//! the game that says which one it is now.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use super::paint::{BODY_FACE, Brush, Canvas, DIM, HEAD_FACE, IVORY, LILAC, PINK};
use super::profile_tab::{last_applied_profile_name, remember_applied_profile};
use super::{Picture, Shown, is_open, lock, tr};
use crate::settings::profiles;

/// How long it shows; with a second line there is more to read.
const SHOWS: Duration = Duration::from_millis(2500);
const SHOWS_LONGER: Duration = Duration::from_secs(6);

/// The message and, under it, what else there is to know.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    line: String,
    also: Option<String>,
}

/// Numbered; since when it shows.
static NOTE: Mutex<(u64, Option<(Said, Instant)>)> = Mutex::new((0, None));

fn say(said: Said) {
    let mut note = lock(&NOTE);
    *note = (note.0 + 1, Some((said, Instant::now())));
}

/// Makes the profile `name` the player's keys, and says so. On a thread of its own: this is called by the input's
/// poll, which files must not hold up.
pub(super) fn switch_to(name: &str) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Relaxed) {
        return;
    }
    let name = name.to_owned();
    let started = std::thread::Builder::new().name("native input: key profile".into()).spawn(move || {
        say(switched(&name));
        BUSY.store(false, Relaxed);
    });
    if let Err(e) = started {
        tracing::warn!(error = %e, "native input: no thread to switch the key profile");
        BUSY.store(false, Relaxed);
    }
}

fn switched(name: &str) -> Said {
    let plain = |line| Said { line, also: None };
    let found = profiles::list(last_applied_profile_name().as_deref());
    let Some(at) = found.names.iter().position(|n| profiles::same_name(n, name)) else {
        return plain(tr!("switch-profile-missing", name = name));
    };
    let name = found.names[at].as_str();
    // Already on it. Keys changed since stay: only Apply in the menu undoes them.
    if found.active_index == Some(at) {
        let shown = if found.is_modified { tr!("set-profile-changed", name = name) } else { name.to_owned() };
        return plain(tr!("switch-profile", name = shown));
    }
    match profiles::apply(name) {
        Ok(backed_up) => {
            remember_applied_profile(name);
            Said { line: tr!("switch-profile", name = name), also: backed_up.then(|| tr!("switch-profile-kept")) }
        }
        Err(e) => {
            tracing::warn!(profile = name, error = %e, "native input: key profile not switched to");
            plain(tr!("note-not-saved", error = e))
        }
    }
}

/// `drawn`: the number of what is on the screen now, 0 for nothing.
pub fn shown(drawn: u64, width: u32, height: u32) -> Option<Shown> {
    let (number, said) = {
        let note = lock(&NOTE);
        let (said, since) = note.1.as_ref()?;
        let shows = if said.also.is_some() { SHOWS_LONGER } else { SHOWS };
        if since.elapsed() > shows || is_open() {
            return None;
        }
        (note.0, said.clone())
    };
    let k = (height as f32 / 1080.0).min(width as f32 / (WIDEST + 40.0)).max(0.1);
    let (wide, tall) = size(&said, k)?;
    let picture = if drawn == number { None } else { Some(paint(&said, (wide, tall), k)?) };
    Some(Shown { number, left: ((width as f32 - wide * k) / 2.0).max(0.0) as i32, top: (height as f32 * 0.07) as i32, picture })
}

/// In the menu's measures, as all below.
const WIDEST: f32 = 760.0;
/// The words' left, after the small keyboard, and what is free right of them.
const TEXT: f32 = 58.0;
const AFTER: f32 = 20.0;
const LINE: f32 = 44.0;
const ALSO: f32 = 24.0;

fn size(said: &Said, k: f32) -> Option<(f32, f32)> {
    let mut b = Brush::words(Canvas::new(1, 1)?, k);
    let (line, small) = (b.font(HEAD_FACE, 22.0), b.font(BODY_FACE, 16.0));
    let also = said.also.as_ref().map_or(0.0, |also| b.width(also, small));
    let wide = (TEXT + b.width(&said.line, line).max(also) + AFTER + 2.0).min(WIDEST);
    Some((wide, LINE + if said.also.is_some() { ALSO } else { 0.0 }))
}

fn paint(said: &Said, (wide, tall): (f32, f32), k: f32) -> Option<Picture> {
    let (w, h) = ((wide * k).ceil().max(1.0) as u32, (tall * k).ceil().max(1.0) as u32);
    let mut b = Brush::words(Canvas::new(w, h)?, k);
    b.c.background();
    b.rect((0.0, 0.0, 5.0, tall), PINK, 1.0);
    // A keyboard: two rows of keys and the space bar.
    let mid = LINE / 2.0;
    b.outline((20.0, mid - 9.0, 46.0, mid + 9.0), IVORY);
    for (row, y) in [mid - 5.0, mid - 1.0].into_iter().enumerate() {
        for n in 0..4 {
            let x = 24.0 + 5.0 * n as f32 + row as f32;
            b.rect((x, y, x + 2.5, y + 2.0), IVORY, 1.0);
        }
    }
    b.rect((27.0, mid + 3.5, 39.0, mid + 5.5), IVORY, 1.0);
    let (line, small) = (b.font(HEAD_FACE, 22.0), b.font(BODY_FACE, 16.0));
    b.text(TEXT, wide - AFTER + 2.0, mid, &said.line, line, IVORY);
    if let Some(also) = &said.also {
        b.text(TEXT, wide - AFTER + 2.0, LINE + ALSO / 2.0 - 6.0, also, small, DIM);
    }
    b.outline((0.0, 0.0, wide, tall), LILAC);
    Some(Picture { width: w, height: h, pixels: b.c.finish() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_paints_as_large_as_it_says() {
        let long = "A profile with a much longer name than most, and then some more of it to go past the widest it may get to be";
        for (n, (line, also)) in [("Key profile: Flying", false), ("Key profile: Flying", true), (long, false)].into_iter().enumerate() {
            let said = Said { line: line.to_owned(), also: also.then(|| tr!("switch-profile-kept")) };
            for k in [0.5, 1.0, 4.0 / 3.0] {
                let size = size(&said, k).unwrap();
                assert!(size.0 <= WIDEST);
                let p = paint(&said, size, k).unwrap();
                assert_eq!(p.pixels.len(), (p.width * p.height) as usize);
                super::super::tests::save_picture(&format!("switched-{n}"), k, &p);
            }
        }
    }
}
