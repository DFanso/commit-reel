//! Per-slide rendering. Colours live here; slide bodies are placeholders until
//! each slide is implemented.

pub mod intro;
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

/// Placeholder body: the slide name, centred.
pub fn render(slide: Slide, s: &Stats, local: f32) -> String {
    match slide {
        Slide::Year => return year::render(s, local),
        Slide::Intro => return intro::render(s, local),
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
