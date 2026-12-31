//! The trigger box's picture, in the menu's colours and letters (`super::super::paint`).

use super::super::paint::{BODY_FACE, Brush, Canvas, DIM, Font, GOLD, HEAD_FACE, INK, IVORY, LILAC, MARK_FACE, PINK, Picture, Rgb, WHITE};
use super::model::Mode;
use crate::settings::i18n::{text, tr};
use super::{BAR, CLOSE, H, HANDLE_R, HELP, MINI, HELP_TOP, help_bottom, HELP_W, help_bar, help_max, help_thumb, set_help_max, KEEP, LINK, RING_R, RING_T, Rect, Scene, Spot, W, card, centre, check, chip, latch, mode, number, on_ring, reset, unbind};

/// The range's band on the ring.
const BAND: Rgb = (0x8A, 0x2F, 0x62);

/// The help: each part's heading and text, by the ids of their messages.
pub(super) const HELP_TEXT: [(&str, &str); 16] = [
    ("trigger-help-what", "trigger-help-what-text"),
    ("trigger-help-open", "trigger-help-open-text"),
    ("trigger-help-keys", "trigger-help-keys-text"),
    ("trigger-help-ring", "trigger-help-ring-text"),
    ("trigger-help-pin", "trigger-help-pin-text"),
    ("trigger-help-ramp", "trigger-help-ramp-text"),
    ("trigger-help-depth", "trigger-help-depth-text"),
    ("trigger-help-pulse", "trigger-help-pulse-text"),
    ("trigger-help-latch", "trigger-help-latch-text"),
    ("trigger-help-link", "trigger-help-link-text"),
    ("trigger-help-steps", "trigger-help-steps-text"),
    ("trigger-help-recipes", "trigger-help-recipes-text"),
    ("trigger-help-hidden", "trigger-help-hidden-text"),
    ("trigger-help-away", "trigger-help-away-text"),
    ("trigger-help-saved", "trigger-help-saved-text"),
    ("trigger-help-limits", "trigger-help-limits-text"),
];

pub(super) fn paint(s: &Scene, k: f32) -> Option<Picture> {
    let wide = s.wide();
    let (w, h) = ((wide * k).round() as u32, (s.tall() * k).round() as u32);
    let mut b = Brush::words(Canvas::new(w, h)?, k);
    b.c.background();
    header(&mut b, s);
    if s.minimised {
        b.outline((0.0, 0.0, W, BAR), LILAC);
        return Some(Picture { width: w, height: h, pixels: b.c.finish() });
    }
    for i in 0..2 {
        keys(&mut b, s, i);
        ring_card(&mut b, s, i);
    }
    tick(&mut b, LINK, &tr!("trigger-link"), s.link, s.under == Some(Spot::Link), 16.0);
    tick(&mut b, KEEP, &tr!("trigger-hidden"), !s.keep, s.under == Some(Spot::Keep), 16.0);
    if s.helping() {
        help(&mut b, s);
    }
    if !s.conflicts.is_empty() {
        warning(&mut b, s);
    }
    b.outline((0.0, 0.0, W, H + s.warning_tall()), LILAC);
    if s.helping() {
        b.outline((W - 1.0, 0.0, wide, s.tall()), LILAC);
    }
    let pixels = b.c.finish();
    Some(Picture { width: w, height: h, pixels })
}

/// A font for `text` alone: as large as `size`, or as it has `room` for.
fn fitting(b: &mut Brush, face: &'static str, size: f32, text: &str, room: f32) -> Font {
    b.shared_font(face, size, std::iter::once((text, room)))
}

fn header(b: &mut Brush, s: &Scene) {
    b.rect((0.0, 0.0, W, 40.0), INK, if s.under == Some(Spot::Title) { 0.62 } else { 0.5 });
    let (name, end) = (tr!("trigger-title"), MINI.0 - 8.0);
    if s.minimised {
        // What the triggers are at, small, after the title.
        let shown: Vec<String> = (0..2).filter(|&i| s.setups[i].on).map(|i| format!("{} {}", ["LT", "RT"][i], percent(s.values[i]))).collect();
        let shown = shown.join("  ");
        let taken = if s.conflicts.is_empty() { String::new() } else { tr!("trigger-taken") };
        // Both get smaller where the title is long.
        let least = b.font(HEAD_FACE, 22.0 * 0.75);
        let all = end - 14.0 - 14.0 - 10.0;
        let room = all - b.width(&name, least);
        let beside = format!("{shown}{taken}");
        let small = fitting(b, BODY_FACE, 15.0, &beside, room - 1.0);
        let (shown_wide, taken_wide) = (b.width(&shown, small), b.width(&taken, small));
        let title = fitting(b, HEAD_FACE, 22.0, &name, all - shown_wide - taken_wide);
        b.text(14.0, end, 20.0, &name, title, WHITE);
        let x = 14.0 + b.width(&name, title) + 14.0;
        b.text(x, end, 20.0, &shown, small, DIM);
        b.text(x + shown_wide + 10.0, end, 20.0, &taken, small, GOLD);
    } else {
        let title = fitting(b, HEAD_FACE, 22.0, &name, end - 14.0);
        b.text(14.0, end, 20.0, &name, title, WHITE);
    }
    let marks = b.font(MARK_FACE, 15.0);
    let mini = if s.minimised { "\u{25A1}" } else { "\u{2013}" };
    let mut buttons = vec![(MINI, mini, Spot::Mini, false)];
    if !s.minimised {
        buttons.push((HELP, "?", Spot::Help, s.help));
    }
    for (r, mark, spot, on) in buttons {
        let over = s.under == Some(spot);
        if on || over {
            b.rect(r, if on { PINK } else { LILAC }, if on { 1.0 } else { 0.45 });
        }
        b.centred(r, mark, marks, if on { INK } else { WHITE });
    }
    let over = s.under == Some(Spot::Close);
    if over {
        b.rect(CLOSE, PINK, 1.0);
    }
    b.cross(CLOSE, 6.0, if over { INK } else { WHITE });
}

fn keys(b: &mut Brush, s: &Scene, i: usize) {
    let setup = &s.setups[i];
    let c = chip(i);
    let head = b.font(HEAD_FACE, 16.0);
    b.text(c.0 - 21.0, c.0, (c.1 + c.3) / 2.0, ["LT", "RT"][i], head, WHITE);
    let (word, end) = (tr!("trigger-key"), c.0 - 30.0);
    let label = fitting(b, HEAD_FACE, 14.0, &word, end - card(i).0);
    b.text(card(i).0, end, (c.1 + c.3) / 2.0, &word, label, DIM);
    let waiting = s.waiting == Some(i);
    let default = setup.key == Some([1, 2][i]);
    let (fill, ink) = if waiting { (INK, WHITE) } else if !default { (GOLD, INK) } else { (IVORY, INK) };
    b.rect(c, fill, if waiting { 0.8 } else { 1.0 });
    if s.under == Some(Spot::Chip(i)) || waiting {
        b.outline(c, PINK);
    }
    let name = if waiting { tr!("key-waiting") } else { setup.key.map_or("—".to_owned(), cap) };
    let font = if waiting { fitting(b, BODY_FACE, 12.0, &name, c.2 - c.0) } else { b.key_font(BODY_FACE, 14.0) };
    b.centred(c, &name, font, ink);
    b.turn_back(reset(i), 4.5, if s.under == Some(Spot::Reset(i)) { PINK } else { DIM });
    b.cross(unbind(i), 4.0, if s.under == Some(Spot::Unbind(i)) { PINK } else { DIM });
}

/// A share as the menu's language writes it.
fn percent(value: u8) -> String {
    tr!("percent", value = value.to_string())
}

/// A key's name as the menu's keyboard writes it on a cap.
fn cap(vk: u8) -> String {
    super::super::super::binds::cap_text(&super::super::super::binds::shown_name(vk))
}

fn tick(b: &mut Brush, r: Rect, text: &str, on: bool, over: bool, size: f32) {
    let font = fitting(b, BODY_FACE, size, text, r.2 - r.0 - 20.0);
    let mid = (r.1 + r.3) / 2.0;
    let square = (r.0, mid - 7.0, r.0 + 14.0, mid + 7.0);
    if on {
        b.rect(square, PINK, 1.0);
    } else {
        b.outline(square, if over { WHITE } else { DIM });
    }
    b.text(r.0 + 20.0, r.2, mid, text, font, if over { WHITE } else { IVORY });
}

fn ring_card(b: &mut Brush, s: &Scene, i: usize) {
    let setup = &s.setups[i];
    b.rect(card(i), INK, 0.32);
    tick(b, check(i), ["LT", "RT"][i], setup.on, s.under == Some(Spot::Check(i)), 16.0);
    let small = b.font(BODY_FACE, 14.0);
    tick(b, latch(i), &tr!("trigger-latch"), setup.latch, s.under == Some(Spot::Latch(i)), 14.0);
    let c = centre(i);
    let dim = if setup.on { 1.0 } else { 0.35 };
    arc(b, c, RING_R, RING_T, (0.0, 1.0), LILAC, 0.25 * dim);
    arc(b, c, RING_R, RING_T, (setup.lo(), setup.hi()), BAND, dim);
    let value = f32::from(s.values[i]) / 100.0;
    if setup.on && value > setup.lo() - 0.001 {
        arc(b, c, RING_R, RING_T * 0.5, (0.0, value.max(0.004)), PINK, 1.0);
    }
    if setup.mode == Mode::Pin {
        let p = f32::from(setup.pin) / 100.0;
        let (a, z) = (on_ring(p, RING_R - RING_T * 0.9, c), on_ring(p, RING_R + RING_T * 0.9, c));
        b.line(a, z, 2.0, WHITE);
    }
    arc(b, c, HANDLE_R, 2.0, (0.0, 1.0), LILAC, 0.3 * dim);
    for (top, share) in [(false, setup.lo()), (true, setup.hi())] {
        let (x, y) = on_ring(share, HANDLE_R, c);
        let over = s.under == Some(Spot::Handle(i, top));
        let r = if over { 7.5 } else { 6.0 };
        disc(b, (x, y), r, PINK);
        if !top {
            disc(b, (x, y), r - 2.5, INK);
        }
    }
    let shown = if setup.on { percent(s.values[i]) } else { tr!("trigger-off") };
    let big = fitting(b, HEAD_FACE, 30.0, &shown, 80.0);
    b.centred((c.0 - 40.0, c.1 - 18.0, c.0 + 40.0, c.1 + 10.0), &shown, big, WHITE);
    b.centred((c.0 - 40.0, c.1 + 10.0, c.0 + 40.0, c.1 + 28.0), &format!("{}–{}", setup.min, setup.max), small, DIM);
    let hint = text(setup.hint());
    let font = fitting(b, BODY_FACE, 14.0, &hint, 180.0);
    b.centred((c.0 - 90.0, 232.0, c.0 + 90.0, 248.0), &hint, font, DIM);
    let modes = Mode::ALL.map(|m| text(m.label()));
    let font = b.shared_font(BODY_FACE, 14.0, modes.iter().map(|name| (name.as_str(), mode(i, 0).2 - mode(i, 0).0)));
    for (m, kind) in Mode::ALL.into_iter().enumerate() {
        b.button_in(mode(i, m), &modes[m], font, setup.mode == kind, s.under == Some(Spot::Mode(i, kind)));
    }
    let n = number(i);
    let over = s.under == Some(Spot::Number(i));
    if over {
        b.outline(n, LILAC);
    }
    let line = if setup.mode == Mode::Pin && !s.pin_hint.is_empty() { s.pin_hint.clone() } else { setup.number() };
    let font = fitting(b, BODY_FACE, 14.0, &line, n.2 - n.0);
    b.centred(n, &line, font, if over { WHITE } else { DIM });
}

/// Part of a ring, from share `from` to `to` of it, `thick` across.
fn arc(b: &mut Brush, (cx, cy): (f32, f32), r: f32, thick: f32, (from, to): (f32, f32), rgb: Rgb, a: f32) {
    if to <= from {
        return;
    }
    let k = b.k;
    let (cx, cy, r, half) = (cx * k, cy * k, r * k, thick * k / 2.0);
    let reach = r + half + 1.0;
    let sweep = 270.0f32.to_radians() * r;
    b.c.shape((cx - reach, cy - reach, cx + reach, cy + reach), rgb, a, true, |x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let across = (dx.hypot(dy) - r).abs() - half;
        let from_start = (dy.atan2(dx).to_degrees() - 135.0).rem_euclid(360.0);
        // Along the ring, past either end: how far, in pixels; the gap's middle splits the two ends.
        let share = if from_start < 315.0 { from_start / 270.0 } else { (from_start - 360.0) / 270.0 };
        let along = if share < from { (from - share) * sweep } else if share > to { (share - to) * sweep } else { -((share - from).min(to - share) * sweep) };
        across.max(along)
    });
}

/// Under the box: what its keys took from the game just now, so a click that acts oddly is no surprise.
fn warning(b: &mut Brush, s: &Scene) {
    let top = H;
    b.rect((0.0, top, W, top + s.warning_tall()), GOLD, 0.16);
    b.rect((0.0, top, W, top + 1.0), GOLD, 0.8);
    let name = tr!("trigger-blocking");
    let (head, body) = (fitting(b, HEAD_FACE, 15.0, &name, W - 32.0), b.font(BODY_FACE, 15.0));
    b.text(16.0, W - 16.0, top + 22.0, &name, head, GOLD);
    for (n, line) in s.conflicts.iter().enumerate() {
        b.text(16.0, W - 16.0, top + super::WARN_TOP + super::WARN_LINE * (n as f32 + 0.5), line, body, IVORY);
    }
}

fn disc(b: &mut Brush, (x, y): (f32, f32), r: f32, rgb: Rgb) {
    let k = b.k;
    b.c.disc(x * k, y * k, r * k, rgb);
}

fn help(b: &mut Brush, s: &Scene) {
    let k = b.k;
    let around = b.c.px().to_vec();
    let x0 = W + 14.0;
    let end = W + HELP_W - 18.0;
    let (title, body) = (b.font(HEAD_FACE, 14.0), b.font(BODY_FACE, 13.0));
    let scroll = s.help_scroll.clamp(0.0, help_max());
    let mut y = HELP_TOP + 14.0 - scroll;
    for (name, long) in HELP_TEXT {
        b.text(x0, end, y, &text(name), title, PINK);
        y += 16.0;
        for paragraph in text(long).split('\n') {
            for line in b.c.wrap(paragraph, body, (end - x0) * k) {
                b.text(x0, end + 4.0, y, &line, body, IVORY);
                y += 14.5;
            }
            y += 3.0;
        }
        y += 7.0;
    }
    let bottom = help_bottom(s.tall());
    let max = (y + scroll - bottom).max(0.0);
    set_help_max(max);
    // The text is cut at the view's edges by putting back what was there.
    let row = around.len() / (s.tall() * k).round().max(1.0) as usize;
    let (cut_top, cut_bottom) = ((HELP_TOP * k).round() as usize * row, ((bottom * k).round() as usize * row).min(around.len()));
    let px = b.c.px();
    px[..cut_top].copy_from_slice(&around[..cut_top]);
    px[cut_bottom..].copy_from_slice(&around[cut_bottom..]);
    let head = b.font(HEAD_FACE, 18.0);
    b.text(x0, W + HELP_W, 20.0, &tr!("trigger-help"), head, WHITE);
    b.rect((W + 8.0, HELP_TOP - 1.0, W + HELP_W - 8.0, HELP_TOP), LILAC, 0.4);
    if max > 0.0 {
        let bar = help_bar(bottom);
        let dragging = s.under == Some(Spot::HelpBar);
        b.rect(bar, LILAC, 0.25);
        b.rect(help_thumb(scroll, max, bottom), if dragging { WHITE } else { PINK }, 1.0);
    }
}
