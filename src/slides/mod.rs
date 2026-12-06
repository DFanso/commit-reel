//! Per-slide rendering. Colours live here; slide bodies are placeholders until
//! each slide is implemented.

pub mod commits;
pub mod intro;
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

/// Opacity of a line visible on `[start, end]` that fades in/out over `fade` seconds
/// (full opacity at `end` boundary is not reached: the next line takes over).
pub(crate) fn fade_window(t: f32, start: f32, end: f32, fade: f32) -> f32 {
    crate::anim::prog(t, start, fade).min(1.0 - crate::anim::prog(t, end - fade, fade))
}

/// The slide's at-rest corner tile with a hard black shadow, popping in at `at` (0.5 s back-ease).
pub(crate) fn shadow_tile(slide: Slide, t: f32, at: f32) -> String {
    let (x, y, w, h, rot, col) = crate::scene::corner_tile(slide);
    let p = crate::anim::ease_out_back(crate::anim::prog(t, at, 0.5)).max(0.0);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let rx = w.min(h) * 0.14;
    let body = svg::rect(x + 10.0, y + 10.0, w, h, rx, "#0b0b0b") + &svg::rect(x, y, w, h, rx, col);
    svg::group(&format!("translate({cx} {cy}) rotate({rot}) scale({p}) translate({} {})", -cx, -cy), 1.0, &body)
}

/// Placeholder body: the slide name, centred.
pub fn render(slide: Slide, s: &Stats, local: f32) -> String {
    match slide {
        Slide::Year => return year::render(s, local),
        Slide::Intro => return intro::render(s, local),
        Slide::Streak => return streak::render(s, local),
        Slide::Commits => return commits::render(s, local),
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
