//! The picture of the gas bar ([`crate::throttle`]): the limit, and above it cruise while it is on, with dots between
//! them, each with its number beside it. Everything lets the game through, so it is not put together on
//! the panel's canvas, which is solid; only the letters come from there.

use std::sync::Mutex;

use super::paint::{BODY_FACE, Brush, Canvas, HEAD_FACE, Rgb, WHITE};
use super::{Picture, Shown, lock, tr};
use crate::throttle::{Bar, What, settings};

/// The title's own: its rings' pink and its health bar's blue.
const LIMIT: Rgb = (0xFD, 0x8A, 0xB4);
const CRUISE: Rgb = (0x6F, 0xE4, 0xCF);
/// The number while it flashes.
const WARNS: Rgb = (0xFF, 0x4B, 0x3E);

/// The lines between the parts of the pace, and how high they are.
const GRAY: Rgb = (0x24, 0x24, 0x2A);
const LINE: f32 = 1.4;
/// How far two parts are from each other where the wheel stops, one such place on the bar or two: the dots are in between.
const GAPS: [f32; 2] = [9.0, 7.0];

/// The size of the whole, in the draft's measures; at the usual size a screen is this many of them high.
const TALL: f32 = 90.0;
const SCREEN: f32 = 740.0;
/// The bars' left and top in it.
const EDGE: f32 = 7.0;
/// The words' left, and what is free right of them. The bar is as wide as its widest word, whatever it says now: it
/// would jump with every notch.
const TEXT: f32 = EDGE + 13.0;
const AFTER: f32 = 5.0;
const NUMBER_SIZE: f32 = 14.0;
const WORD_SIZE: f32 = 9.5;
/// Each part's top and height. The limit stays where it is whether cruise is above it or not.
const CRUISES: (f32, f32) = (0.0, 26.0);
const LIMITS: (f32, f32) = (38.0, 38.0);
/// The middle of the dots between them.
const DOTS: f32 = 32.0;
/// Below this size the word is too small to read, and is left out.
const WORDS: f32 = 0.7;

/// A picture that lets what is under it through: red, green, blue times the alpha, and the alpha.
struct Glass {
    w: usize,
    h: usize,
    k: f32,
    px: Vec<[f32; 4]>,
}

impl Glass {
    fn put(&mut self, i: usize, (r, g, b): Rgb, a: f32) {
        let p = &mut self.px[i];
        for (c, new) in p.iter_mut().zip([f32::from(r) / 255.0, f32::from(g) / 255.0, f32::from(b) / 255.0, 1.0]) {
            *c = *c * (1.0 - a) + new * a;
        }
    }

    /// A box with round corners, in the draft's measures.
    fn round(&mut self, (x0, y0, x1, y1): (f32, f32, f32, f32), round: f32, rgb: Rgb, a: f32) {
        let k = self.k;
        let (x0, y0, x1, y1, round) = (x0 * k, y0 * k, x1 * k, y1 * k, round * k);
        for y in (y0 as usize).saturating_sub(1)..(y1.ceil() as usize + 1).min(self.h) {
            for x in (x0 as usize).saturating_sub(1)..(x1.ceil() as usize + 1).min(self.w) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let (dx, dy) = ((x0 - px).max(px - x1) + round, (y0 - py).max(py - y1) + round);
                let away = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round;
                let cover = (0.5 - away).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.put(y * self.w + x, rgb, a * cover);
                }
            }
        }
    }

    /// A line, whole pixels high: a blurred one is hard to see.
    fn hair(&mut self, (x0, x1): (f32, f32), y: f32, rgb: Rgb, a: f32) {
        let high = ((LINE * self.k).round() as usize).max(2);
        let top = (y * self.k - high as f32 / 2.0).round().max(0.0) as usize;
        for y in top..(top + high).min(self.h) {
            for x in (x0 * self.k).round() as usize..((x1 * self.k).round() as usize).min(self.w) {
                self.put(y * self.w + x, rgb, a);
            }
        }
    }

    fn disc(&mut self, x: f32, y: f32, r: f32, rgb: Rgb, a: f32) {
        self.round((x - r, y - r, x + r, y + r), r, rgb, a);
    }

    /// White letters on black are how much of each pixel they cover.
    fn text(&mut self, (x, mid): (f32, f32), size: f32, face: &'static str, text: &str, (rgb, solid): (Rgb, f32)) -> Option<()> {
        let mut b = Brush::words(Canvas::new(self.w as u32, self.h as u32)?, self.k);
        let font = b.font(face, size);
        b.c.text(x * self.k, mid * self.k, text, font, WHITE);
        let cover: Vec<f32> = b.c.px().chunks_exact(4).map(|p| f32::from(p[1]) / 255.0).collect();
        for (i, a) in cover.into_iter().enumerate().filter(|c| c.1 > 0.0) {
            self.put(i, rgb, a * solid);
        }
        Some(())
    }
}

/// The word beside the level.
fn word(bar: Bar) -> String {
    match bar.what {
        What::Limit => tr!("bar-limit"),
        What::Pace => match bar.marks {
            None => tr!("bar-pace"),
            Some([walk, _]) if bar.limit <= walk => tr!("bar-walk"),
            Some([_, jog]) if bar.limit <= jog => tr!("bar-jog"),
            Some(_) => tr!("bar-sprint"),
        },
        What::Pedal => match bar.marks {
            None => tr!("bar-easy"),
            Some([easy, _]) if bar.limit <= easy => tr!("bar-easy"),
            Some([_, whole]) if bar.limit > whole => tr!("bar-sprint"),
            _ => tr!("bar-pedal"),
        },
        What::Press => tr!("bar-press"),
    }
}

/// How wide the bar is.
fn wide(bar: Bar, size: f32, k: f32) -> Option<f32> {
    let mut b = Brush::words(Canvas::new(1, 1)?, k);
    let (number, word) = (b.font(HEAD_FACE, NUMBER_SIZE), b.font(BODY_FACE, WORD_SIZE));
    let mut most = b.width(&tr!("percent", value = "100"), number);
    if size >= WORDS {
        for limit in [0, bar.marks.map_or(0, |m| m[1]), 100] {
            most = most.max(b.width(&self::word(Bar { limit, ..bar }), word));
        }
        if bar.what != What::Press {
            most = most.max(b.width(&tr!("bar-cruise"), word));
        }
    }
    Some(TEXT + most + AFTER)
}

fn paint(bar: Bar, lit: bool, solid: f32, size: f32, k: f32) -> Option<Picture> {
    let wide = wide(bar, size, k)?;
    let (w, h) = ((wide * k).ceil().max(1.0) as usize, (TALL * k).ceil().max(1.0) as usize);
    let mut g = Glass { w, h, k, px: vec![[0.0; 4]; w * h] };
    g.round((0.0, if bar.cruise.is_some() { 0.0 } else { LIMITS.0 }, wide, TALL), 7.0, (0, 0, 0), 0.28);
    let middle = EDGE + 4.0;
    // The one the wheel works now stands out.
    let parts = [(bar.cruise, CRUISES, CRUISE, tr!("bar-cruise"), true), (Some(bar.limit), LIMITS, LIMIT, word(bar), bar.cruise.is_none())];
    for (level, (top, tall), colour, name, on) in parts {
        let Some(level) = level else { continue };
        let top = EDGE + top;
        let (half, faint) = if on { (3.0, 1.0) } else { (1.5, 0.7) };
        // What is faster than the title allows is in cruise's colour. That, and what is past a stop, is a bar of its own.
        let allowed = if on { bar.allowed.min(100) } else { 100 };
        let marks: Vec<(u8, bool)> = bar.marks.filter(|_| on).into_iter().flat_map(|m| m.into_iter().zip(bar.stops)).filter(|m| m.0 < 100).collect();
        let stops = marks.iter().filter(|m| m.1).count();
        let gap = if stops > 1 { GAPS[1] } else { GAPS[0] };
        let at = |level: u8, below: usize| top + tall - (tall - gap * stops as f32) * f32::from(level) / 100.0 - gap * below as f32;
        let own = |above: bool| if above { CRUISE } else { colour };
        let (mut from, mut below) = (0, 0);
        for (to, stop) in marks.iter().copied().filter(|&(m, stop)| stop || m == allowed).chain([(100, false)]) {
            let green = from >= allowed;
            let track = if green { (CRUISE, 0.35) } else { (WHITE, 0.3) };
            g.round((middle - half, at(to, below), middle + half, at(from, below)), 1.5, track.0, track.1 * faint);
            if level > from {
                let (y0, y1) = (at(level.min(to), below), at(from, below));
                g.round((middle - half, y0, middle + half, y1), 1.5_f32.min((y1 - y0) / 2.0), own(green), faint);
            }
            for &(mark, _) in marks.iter().filter(|m| (from + 1..to).contains(&m.0)) {
                g.hair((middle - half, middle + half), at(mark, below), GRAY, 0.85);
            }
            if stop {
                // The dots light up one after the other as the wheel pushes.
                for n in 0..3u8 {
                    let lit = level > to || (level == to && u32::from(bar.push) * 3 > u32::from(n) * 100 + 50);
                    let (rgb, a) = if lit { (own(to >= allowed), 1.0) } else { (WHITE, 0.35) };
                    g.disc(middle + 4.0 * (f32::from(n) - 1.0), at(to, below) - gap / 2.0, 1.2, rgb, a);
                }
                below += 1;
            }
            from = to;
        }
        let colour = own(level > allowed);
        let mid = top + tall / 2.0;
        let words = size >= WORDS;
        let warns = lit && on;
        let number = tr!("percent", value = format!("{level}"));
        g.text((TEXT, if words { mid - 4.5 } else { mid }), NUMBER_SIZE, HEAD_FACE, &number, (if warns { WARNS } else { WHITE }, faint))?;
        if words {
            g.text((TEXT, mid + 6.0), WORD_SIZE, BODY_FACE, &name, (if warns { WARNS } else { colour }, faint))?;
        }
    }
    if bar.cruise.is_some() {
        for n in [-1.0, 0.0, 1.0] {
            g.disc(middle + 4.0 * n, EDGE + DOTS, 1.2, WHITE, 0.35);
        }
    }
    let byte = |c: f32| (c * solid * 255.0).round().clamp(0.0, 255.0) as u8;
    Some(Picture { width: w as u32, height: h as u32, pixels: g.px.iter().map(|&[r, g, b, a]| [byte(b), byte(g), byte(r), byte(a)]).collect() })
}

/// What a picture was painted from.
#[derive(Clone, Copy, PartialEq)]
struct Drawn {
    bar: Bar,
    lit: bool,
    /// How solid, in steps: each is a new picture.
    solid: u8,
    size: f32,
    place: (f32, f32),
    screen: (u32, u32),
}

/// `drawn`: the number of what is on the screen now, 0 for nothing.
pub fn shown(drawn: u64, width: u32, height: u32) -> Option<Shown> {
    static LAST: Mutex<(u64, Option<Drawn>, f32)> = Mutex::new((0, None, 0.0));
    const STEPS: f32 = 40.0;
    let (bar, solid) = crate::throttle::bar()?;
    let s = settings();
    let now = Drawn { bar, lit: bar.limit == 0 && bar.cruise.is_none() && crate::throttle::lit(), solid: (solid * STEPS).ceil() as u8, size: s.size, place: (s.place, s.height), screen: (width, height) };
    let k = height as f32 / SCREEN * s.size;
    let (number, wide) = {
        let mut last = lock(&LAST);
        if last.1 != Some(now) {
            *last = (last.0 + 1, Some(now), wide(bar, s.size, k)?);
        }
        (last.0, last.2)
    };
    let (left, top) = corner(now.place, (wide * k, TALL * k), (width as f32, height as f32));
    let picture = if drawn == number { None } else { Some(paint(bar, now.lit, f32::from(now.solid) / STEPS, s.size, k)?) };
    Some(Shown { number, left, top, picture })
}

/// On a wider screen than 16:9 the place goes by a 16:9 one in its middle.
fn corner((place, down): (f32, f32), (wide, tall): (f32, f32), (width, height): (f32, f32)) -> (i32, i32) {
    let across = width.min(height * 16.0 / 9.0);
    let left = (width / 2.0 + place * across - wide / 2.0).clamp(0.0, (width - wide).max(0.0));
    (left as i32, (height * down - tall / 2.0).clamp(0.0, (height - tall).max(0.0)) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_paints_and_lets_the_game_through() {
        // On foot: in the open, before the push, in it, past it, a mission that allows a jog, and no gap. Then all
        // the gaps, in the open and inside.
        let (none, all) = ([false; 2], [true; 2]);
        let paces = [
            (85, 100, none, 0), (40, 40, [true, false], 0), (40, 40, [true, false], 66), (85, 40, [true, false], 0), (55, 70, [false, true], 0), (60, 40, none, 0),
            (40, 100, all, 33), (70, 100, all, 66), (90, 100, all, 0), (40, 40, all, 0), (60, 40, all, 0), (90, 70, all, 0),
        ];
        for (n, (limit, allowed, stops, push)) in paces.into_iter().enumerate() {
            let p = paint(Bar { limit, marks: Some([40, 70]), allowed, stops, push, cruise: None, what: What::Pace }, false, 0.9, 1.0, 1440.0 / SCREEN).unwrap();
            super::super::tests::save_picture(&format!("pace-{n:02}"), 1.0, &p);
            let p = paint(Bar { limit, marks: Some([40, 70]), allowed, stops, push, cruise: None, what: What::Pace }, false, 0.5, 1.0, 2160.0 / SCREEN).unwrap();
            super::super::tests::save_picture(&format!("pace-4k-{n:02}"), 1.0, &p);
        }
        // The wheel goes up to a jog: in the open, and past what a building allows.
        for (n, (limit, allowed, stops)) in [(30, 100, [false; 2]), (80, 100, [true, false]), (100, 50, [true, false])].into_iter().enumerate() {
            let bar = Bar { limit, marks: Some([50, 100]), allowed, stops, push: 0, cruise: None, what: What::Pace };
            super::super::tests::save_picture(&format!("pace-jog-{n}"), 1.0, &paint(bar, false, 0.9, 1.0, 2160.0 / SCREEN).unwrap());
        }
        // Cruise on foot, slower and faster than the pace, in the open and past what a building allows.
        for (n, (limit, cruise, allowed)) in [(40, 20, 100), (40, 90, 100), (40, 60, 40)].into_iter().enumerate() {
            let bar = Bar { limit, marks: Some([40, 70]), allowed, stops: [allowed == 40, false], push: 0, cruise: Some(cruise), what: What::Pace };
            super::super::tests::save_picture(&format!("pace-cruise-{n}"), 1.0, &paint(bar, false, 0.9, 1.0, 2160.0 / SCREEN).unwrap());
        }
        let bars = [(45, None, What::Limit), (85, Some(60), What::Limit), (20, Some(100), What::Limit), (100, Some(5), What::Limit), (0, None, What::Limit), (90, None, What::Pace), (40, None, What::Pace), (25, None, What::Pace), (60, None, What::Press)];
        for (n, (limit, cruise, what)) in bars.into_iter().enumerate() {
            for (size, height) in [(0.5, 720.0), (1.0, 1440.0), (2.0, 2160.0)] {
                let p = paint(Bar { limit, marks: (what == What::Pace).then_some([40, 70]), allowed: if limit == 40 { 40 } else { 100 }, stops: [limit == 40, false], push: 63, cruise, what }, n == 4, 0.9, size, height / SCREEN * size).unwrap();
                assert_eq!(p.pixels.len(), (p.width * p.height) as usize);
                assert_eq!(p.pixels[0], [0; 4], "round corners");
                assert!(p.pixels.iter().all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3] && p[3] < 255), "colours times alpha, never solid");
                assert!(p.pixels.iter().any(|p| p[3] > 200));
                super::super::tests::save_picture(&format!("bar-{n}"), size, &p);
            }
        }
    }

    #[test]
    fn it_is_beside_the_middle_whatever_the_screen() {
        let bar = (90.0, 250.0);
        let wide = corner((0.13, 0.8), bar, (5120.0, 1440.0)).0 - 2560;
        assert_eq!(wide, corner((0.13, 0.8), bar, (2560.0, 1440.0)).0 - 1280);
        assert_eq!(corner((0.0, 0.5), bar, (2560.0, 1440.0)), (1235, 595), "the middle");
        for place in [(-0.45, 0.1), (0.45, 0.9)] {
            let (left, top) = corner(place, (180.0, 500.0), (2560.0, 1440.0));
            assert!(left >= 0 && top >= 0 && left as f32 + 180.0 <= 2560.0 && top as f32 + 500.0 <= 1440.0, "all of it is on the screen");
        }
    }
}
