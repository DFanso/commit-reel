//! Streak slide: label, three cross-fading lines, then the lime count-up reveal.
// beats (reference offsets from slide start 13.6 s; transition occupies our first 0.6 s):
//   0.8 s  pink tile pops in bottom-right (hard black shadow); "LONGEST STREAK" label fades in
//   1.0 s  "Consistency is key..." rolls in (ref 1.0 s)
//   2.95 s "And you've been on fire." rolls in 2.85..3.05 (lines roll up one line pitch,
//          cross-fading with no blank frame; clipped band as on Month/Day)
//   4.95 s "Let's see your streak."  (rolls out 6.85..7.05)
//   6.89 s reveal: lime number fades in while counting 0 -> N over 1.5 s, front-loaded
//          (ref 29 / 50 / 62 at 7.0 / 7.15 / 7.3; 73 by ~8.2)
//   7.0 s  "days straight." rises; 12 squares pop in from 7.1 s with a 0.04 s stagger
//   7.25 s date range + "YOUR BEST RUN OF {year}" fade in
//   7.4 s  "Consistency is key. You / didn't miss a day for" fades in above the number
//   8.5 s  at rest until 12.6 s

use crate::anim::{count, count_frac, ease_out_back, ease_out_cubic, ease_out_expo, prog};
use crate::fonts::{self, Family};
use crate::slides::{clip_lines, rise, shadow_tile, style, swap_line};
use crate::stats::Stats;
use crate::svg::{self, Anchor};
use crate::timeline::Slide;

/// Width available to the giant lime number.
pub const NUMBER_BOX: f32 = 900.0;

const LIME: &str = crate::theme::CYAN;
/// The count-up: front-loaded (expo) like the recording, which starts it just before the
/// 7.0 s beat (fitted to 29 / 50 / 62 at 7.0 / 7.15 / 7.3 s).
const COUNT_START: f32 = 6.89;
const COUNT_DUR: f32 = 1.5;
/// Intro lines roll by one line pitch.
const ROLL: f32 = 85.0;

fn date_range(s: &Stats) -> String {
    match (s.streak.days, s.streak.start, s.streak.end) {
        (d, Some(a), Some(b)) if d > 0 => {
            format!("{} \u{2192} {}", a.format("%b %-d").to_string().to_uppercase(), b.format("%b %-d").to_string().to_uppercase())
        }
        _ => "\u{2014}".to_string(),
    }
}

pub fn render(s: &Stats, t: f32) -> String {
    let mut out = String::new();
    out += &shadow_tile(s, Slide::Streak, t, 0.8);

    // label
    let p = ease_out_cubic(prog(t, 0.8, 0.4));
    let ls = style(Family::Mono, 700, 100.0, 26.0, Anchor::Start, LIME, 6.4);
    out += &svg::group("", p, &svg::text(84.0, 362.0, &ls, "LONGEST STREAK"));

    // intro lines
    let body = style(Family::Display, 700, 108.0, 70.0, Anchor::Start, crate::theme::TEXT, 0.0);
    let mut rolled = String::new();
    for (start, end, txt) in [
        (1.0, 2.95, "Consistency is key..."),
        (2.95, 4.95, "And you've been on fire."),
        (4.95, 6.95, "Let's see your streak."),
    ] {
        rolled += &swap_line(t, start, end, 0.2, ROLL, &svg::text(84.0, 484.0, &body, txt));
    }
    out += &clip_lines("streak-lines", &rolled);

    // reveal
    let days = s.streak.days;
    let p = ease_out_cubic(prog(t, 7.4, 0.5));
    if p > 0.0 {
        let (l1, l2) = if days == 0 {
            ("No streak yet.", "Every day is a fresh start.")
        } else {
            ("Consistency is key. You", "didn't miss a day for")
        };
        out += &rise(p, 24.0, svg::text(84.0, 484.0, &body, l1) + &svg::text(84.0, 568.0, &body, l2));
    }
    let fin = count(days, 1.0);
    let size = fonts::fit(&fin, Family::Display, 900, 125.0, 580.0, NUMBER_BOX);
    let num = style(Family::Display, 900, 125.0, size, Anchor::Start, crate::theme::AURORA_TEXT, 0.0);
    if t >= COUNT_START {
        // the number fades in while it counts
        let o = ease_out_cubic(prog(t, COUNT_START, 0.35));
        let shown = count_frac(days, ease_out_expo(prog(t, COUNT_START, COUNT_DUR)));
        out += &svg::group("", o, &svg::text(84.0, 1064.0, &num, &shown));
    }
    if t >= 7.0 {
        let ds = style(Family::Display, 800, 125.0, 112.0, Anchor::Start, crate::theme::TEXT, 0.0);
        let ds_size = fonts::fit("days straight.", Family::Display, 800, 125.0, 112.0, 930.0);
        let ds = crate::svg::TextStyle { size: ds_size, ..ds };
        let p = ease_out_cubic(prog(t, 7.0, 0.5));
        out += &rise(p, 30.0, svg::text(84.0, 1216.0, &ds, "days straight."));
    }
    for i in 0..days.min(12) as usize {
        let p = ease_out_back(prog(t, 7.1 + i as f32 * 0.04, 0.35)).max(0.0);
        if p <= 0.0 {
            continue;
        }
        let (x, y, sz) = (60.0 + i as f32 * 80.7, 1282.0, 72.0);
        let (cx, cy) = (x + sz / 2.0, y + sz / 2.0);
        out += &svg::group(
            &format!("translate({cx} {cy}) scale({p}) translate({} {})", -cx, -cy),
            p.min(1.0),
            &svg::rect(x, y, sz, sz, 16.0, LIME),
        );
    }

    let p = ease_out_cubic(prog(t, 7.25, 0.5));
    if p > 0.0 {
        let ms = style(Family::Mono, 500, 100.0, 28.0, Anchor::Start, crate::theme::TEXT, 2.6);
        out += &rise(
            p,
            20.0,
            svg::text(84.0, 1748.0, &ms, &date_range(s)) + &svg::text(84.0, 1794.0, &ms, &format!("YOUR BEST RUN OF {}", s.year)),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::slides::line_opacity;
    use resvg::usvg;

    fn sample() -> Stats {
        Stats::load("fixtures/sample.json").unwrap()
    }

    fn parse(doc: &str) {
        usvg::Tree::from_str(&svg::doc(doc), &usvg::Options { fontdb: fonts::db().clone(), ..Default::default() }).unwrap();
    }

    #[test]
    fn streak_parses_at_beats() {
        let s = sample();
        for t in [0.0, 0.8, 1.0, 3.0, 5.0, 7.0, 7.25, 7.4, 8.0, 12.6] {
            parse(&render(&s, t));
        }
    }

    #[test]
    fn streak_shows_value() {
        let s = sample();
        let doc = render(&s, 12.6);
        assert!(doc.contains(">73<"));
        assert!(doc.contains("days straight."));
        assert!(doc.contains("APR 16 \u{2192} JUN 27"));
        assert!(doc.contains(&format!("YOUR BEST RUN OF {}", s.year)));
        assert_eq!(doc.matches("rx=\"16\"").count(), 12);
    }

    #[test]
    fn streak_counts_up_and_lines_cross_fade() {
        let s = sample();
        assert!(render(&s, 7.3).contains(">") && !render(&s, 7.3).contains(">73<"));
        assert!(render(&s, 2.0).contains("Consistency is key..."));
        assert!(!render(&s, 4.0).contains("Consistency is key..."));
        assert!(render(&s, 4.0).contains("And you&apos;ve been on fire."));
        assert!(!render(&s, 12.6).contains("Let&apos;s see your streak."));
    }

    #[test]
    fn streak_zero_has_dash_and_no_squares() {
        let mut s = sample();
        s.streak = crate::stats::Streak { days: 0, start: None, end: None };
        let doc = render(&s, 12.6);
        assert!(doc.contains(">\u{2014}<"));
        assert_eq!(doc.matches("rx=\"16\"").count(), 0);
        assert!(!doc.contains("didn&apos;t miss a day"), "zero streak must not claim 0 days");
        assert!(doc.contains("No streak yet.") && doc.contains("Every day is a fresh start."));
        parse(&doc);
    }

    #[test]
    fn streak_extreme_fits() {
        let mut s = Stats::load("fixtures/extreme.json").unwrap();
        s.avatar.clear();
        s.streak.days = 365;
        parse(&render(&s, 12.6));
        let size = fonts::fit(&count(365, 1.0), Family::Display, 900, 125.0, 580.0, NUMBER_BOX);
        assert!(fonts::measure("365", Family::Display, 900, 125.0, size) <= NUMBER_BOX + 0.5);
    }


    #[test]
    fn streak_lines_never_blank() {
        // the intro lines cross-fade at each swap: no frame without a line
        let s = sample();
        let (a, b) = (1.2, 6.8);
        let mut t: f32 = a;
        while t <= b {
            let doc = render(&s, t);
            let o: f32 = ["Consistency is key...", "And you&apos;ve been on fire.", "Let&apos;s see your streak."].iter().map(|w| line_opacity(&doc, w)).sum();
            assert!(o > 0.99, "blank at {t}: {o}");
            t += 0.01;
        }
    }
    /// The number the slide shows at `t` (None before it appears): the only all-digit text.
    fn shown(s: &Stats, t: f32) -> Option<u32> {
        render(s, t)
            .split('>')
            .map(|p| p.split('<').next().unwrap())
            .find(|c| !c.is_empty() && c.chars().all(|ch| ch.is_ascii_digit() || ch == ','))
            .map(|c| c.replace(',', "").parse().unwrap())
    }

    #[test]
    fn streak_count_up_tracks_recording() {
        // reference (ref 13.6 s + offset): 29 / 50 / 62 at 7.0 / 7.15 / 7.3, 73 by ~8.3
        let s = sample();
        for (t, want) in [(7.0, 29.0), (7.15, 50.0), (7.3, 62.0)] {
            let got = shown(&s, t).unwrap_or(0) as f32;
            assert!((got - want).abs() <= 4.0, "at {t}: {got} vs {want}");
        }
        assert_eq!(shown(&s, 6.8), None);
        assert_eq!(shown(&s, 9.0), Some(73));
        // the number fades in while it counts
        let doc = render(&s, 7.0);
        let o = line_opacity(&doc, &shown(&s, 7.0).unwrap().to_string());
        assert!(o > 0.0 && o < 1.0, "{o}");
    }
}
