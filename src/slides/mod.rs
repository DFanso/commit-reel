//! Per-slide rendering. Colours live here; slide bodies are placeholders until
//! each slide is implemented.

pub mod commits;
pub mod day;
pub mod intro;
pub mod languages;
pub mod month;
pub mod stars;
pub mod streak;
pub mod year;

use crate::stats::Stats;
use crate::svg::{self, Anchor, TextStyle};
use crate::fonts::Family;
use crate::timeline::Slide;

pub fn bg(slide: Slide) -> &'static str {
    match slide {
        Slide::Year => "#d4ff3a",
        Slide::Intro => "#39d353",
        Slide::Streak => "#2f3bff",
        Slide::Commits => "#ff4fb0",
        Slide::Month => "#ff6a1f",
        Slide::Day => "#c9b8ff",
        Slide::Stars => "#0b0b0b",
        Slide::Languages => "#f3f1ec",
        Slide::Summary => "#0b0b0b",
    }
}

pub fn fg(slide: Slide) -> &'static str {
    match slide {
        Slide::Streak | Slide::Stars | Slide::Summary => "#ffffff",
        _ => "#0b0b0b",
    }
}

pub(crate) fn style(fam: Family, weight: u16, stretch: f32, size: f32, anchor: Anchor, fill: &str, ls: f32) -> TextStyle {
    TextStyle { family: fam, weight, stretch, size, fill: fill.into(), anchor, letter_spacing: ls, stroke: None }
}

/// A line block that owns `[start, end]`: it fades in over `fade` s centred on `start` while
/// rising `dy` px into place, and fades out over `fade` s centred on `end` while rolling up
/// `dy` px with the same easing. Blocks sharing a boundary therefore cross-fade with no blank
/// instant and stay exactly `dy` apart, like the recording's roll (pass the block height).
pub(crate) fn swap_line(t: f32, start: f32, end: f32, fade: f32, dy: f32, body: &str) -> String {
    use crate::anim::{ease_out_cubic, lerp, prog};
    let pin = prog(t, start - fade / 2.0, fade);
    let pout = prog(t, end - fade / 2.0, fade);
    let o = pin.min(1.0 - pout);
    if o <= 0.0 {
        return String::new();
    }
    let y = if pout > 0.0 { -dy * ease_out_cubic(pout) } else { lerp(dy, 0.0, ease_out_cubic(pin)) };
    svg::group(&format!("translate(0 {y})"), o, body)
}

/// Top/bottom of the intro-line window on Month and Day: lines roll in and out of it.
pub(crate) const LINES_CLIP: (f32, f32) = (392.0, 600.0);

/// `body` clipped to the full-width band `LINES_CLIP` (`id` must be unique per slide).
pub(crate) fn clip_lines(id: &str, body: &str) -> String {
    let (y0, y1) = LINES_CLIP;
    clip_band(id, y0, y1, body)
}

/// `body` clipped to the full-width band `y0..y1` (`id` must be unique per slide).
pub(crate) fn clip_band(id: &str, y0: f32, y1: f32, body: &str) -> String {
    if body.is_empty() {
        return String::new();
    }
    format!(
        "<clipPath id=\"{id}\"><rect x=\"0\" y=\"{y0}\" width=\"1080\" height=\"{}\"/></clipPath><g clip-path=\"url(#{id})\">{body}</g>",
        y1 - y0
    )
}

/// Fade `body` in while it rises `dy` px into place as `p` goes 0 -> 1.
pub(crate) fn rise(p: f32, dy: f32, body: String) -> String {
    svg::group(&format!("translate(0 {})", crate::anim::lerp(dy, 0.0, p)), p, &body)
}

/// The slide's at-rest corner tile with a hard shadow (black, or cream under a black tile as
/// in the recording), at `scene::corner_tile_for`'s pose, popping in at `at` (0.5 s back-ease).
pub(crate) fn shadow_tile(s: &Stats, slide: Slide, t: f32, at: f32) -> String {
    let (x, y, w, h, rot, col) = crate::scene::corner_tile_for(slide, s);
    let p = crate::anim::ease_out_back(crate::anim::prog(t, at, 0.5)).max(0.0);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let rx = w.min(h) * 0.14;
    let shadow = if col == "#0b0b0b" { "#f3f1ec" } else { "#0b0b0b" };
    let body = svg::rect(x + 10.0, y + 10.0, w, h, rx, shadow) + &svg::rect(x, y, w, h, rx, col);
    svg::group(&format!("translate({cx} {cy}) rotate({rot}) scale({p}) translate({} {})", -cx, -cy), 1.0, &body)
}

/// Test helper: opacity of the innermost group enclosing the text element whose content is
/// exactly `word` (0 if absent).
#[cfg(test)]
pub(crate) fn line_opacity(doc: &str, word: &str) -> f32 {
    let Some(end) = doc.find(&format!(">{word}<")) else { return 0.0 };
    let i = doc[..end].rfind("opacity=\"").unwrap() + 9;
    doc[i..].split('"').next().unwrap().parse().unwrap()
}

/// Placeholder body: the slide name, centred.
pub fn render(slide: Slide, s: &Stats, local: f32) -> String {
    match slide {
        Slide::Year => return year::render(s, local),
        Slide::Intro => return intro::render(s, local),
        Slide::Streak => return streak::render(s, local),
        Slide::Commits => return commits::render(s, local),
        Slide::Month => return month::render(s, local),
        Slide::Day => return day::render(s, local),
        Slide::Stars => return stars::render(s, local),
        Slide::Languages => return languages::render(s, local),
        _ => {}
    }
    let st = TextStyle {
        family: Family::Display,
        weight: 800,
        stretch: 100.0,
        size: 120.0,
        fill: fg(slide).to_string(),
        anchor: Anchor::Middle,
        letter_spacing: 0.0,
        stroke: None,
    };
    svg::text(540.0, 960.0, &st, &format!("{slide:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opacity(doc: &str) -> f32 {
        let i = doc.find("opacity=\"").unwrap() + 9;
        doc[i..].split('"').next().unwrap().parse().unwrap()
    }

    #[test]
    fn swap_lines_cross_fade_without_gap() {
        // consecutive lines sharing boundary 2.9 with fade 0.2: crossfade 2.8..3.0
        let a = |t| swap_line(t, 0.8, 2.9, 0.2, 24.0, "A");
        let b = |t| swap_line(t, 2.9, 4.9, 0.2, 24.0, "B");
        for i in 0..=40 {
            let t = 2.7 + i as f32 * 0.01;
            let oa = if a(t).is_empty() { 0.0 } else { opacity(&a(t)) };
            let ob = if b(t).is_empty() { 0.0 } else { opacity(&b(t)) };
            assert!(oa + ob > 0.99, "gap at {t}: {oa} + {ob}");
        }
        // the outgoing block rolls up exactly one block height ahead of the incoming one
        let ty = |d: &str| -> f32 { d.split("translate(0 ").nth(1).unwrap().split(')').next().unwrap().parse().unwrap() };
        for t in [2.82, 2.9, 2.97] {
            assert!((ty(&b(t)) - ty(&a(t)) - 24.0).abs() < 0.01, "at {t}");
        }
        assert!(b(2.79).is_empty());
        assert!(a(3.01).is_empty());
        assert!(b(3.0).contains("translate(0 0)") && (opacity(&b(3.0)) - 1.0).abs() < 1e-4);
    }

    #[test]
    fn palette() {
        assert_eq!(bg(Slide::Year), "#d4ff3a");
        assert_eq!(bg(Slide::Languages), "#f3f1ec");
        assert_eq!(fg(Slide::Streak), "#ffffff");
        assert_eq!(fg(Slide::Commits), "#0b0b0b");
        for s in Slide::ALL {
            assert!(bg(s).starts_with('#') && fg(s).starts_with('#'));
        }
    }
}
