//! Commits slide: scrolling outlined "commit git" rows, three lines, count-up reveal.
// beats (reference offsets from slide start 26.2 s; transition occupies our first 0.6 s):
//   0.8 s  outlined "commit git" rows (rotated -8 deg, stroke only) scroll left at constant
//          speed for the whole slide; orange tile pops in bottom-left with hard shadow
//   1.0 s  "You've been busy..." rolls in (ref 1.0 s)
//   2.95 s "Typing, clicking, / committing." rolls in 2.85..3.05 (blocks roll up one block
//          height through a clipped band, cross-fading with no blank frame)
//   4.95 s "All those commits, / counted."  (rolls out 6.85..7.05)
//   6.83 s reveal: "TOTAL COMMITS" label + number fade/rise in together while the number
//          counts up over 1.6 s, front-loaded (ref 4,247 / 7,575 / 9,395 / 10,329 at
//          6.95 / 7.1 / 7.3 / 7.6; 10,717 by ~8.4)
//   7.25 s "THAT'S A LOT / OF CODE SHIPPED" fades in bottom-right
//   7.5 s  "Typing, clicking, / shipping. That's {avg} / commits a day." rises
//   9.0 s  at rest until 12.6 s

use crate::anim::{count, count_frac, ease_out_cubic, ease_out_expo, prog};
use crate::fonts::{self, Family};
use crate::slides::{clip_band, rise, shadow_tile, style, swap_line};
use crate::stats::Stats;
use crate::svg::{self, Anchor};
use crate::timeline::Slide;

/// Width available to the giant black number.
pub const NUMBER_BOX: f32 = 900.0;
/// The count-up: front-loaded (expo) like the recording, which starts it just before the
/// 7.0 s beat (fitted to 4,247 / 7,575 / 9,395 / 10,329 at 6.95 / 7.1 / 7.3 / 7.6 s).
const COUNT_START: f32 = 6.83;
const COUNT_DUR: f32 = 1.6;
/// Pattern scroll speed in px/s (constant).
pub const SCROLL_SPEED: f32 = 70.0;

const INK: &str = crate::theme::TEXT;
/// Intro blocks roll by the two-line block height.
const ROLL: f32 = 172.0;
/// Band the intro lines roll through (the recording clips them at these edges).
const LINES_BAND: (f32, f32) = (1186.0, 1440.0);

/// Three rows of stroke-only text, seamless at any `t` (offset wraps by one unit width).
fn pattern(t: f32) -> String {
    const SIZE: f32 = 98.0;
    let mut st = style(Family::Display, 800, 125.0, SIZE, Anchor::Start, "none", 0.0);
    st.stroke = Some((INK.into(), 2.5));
    let unit = "commit git ";
    let w = fonts::measure(unit, Family::Display, 800, 125.0, SIZE);
    let reps = (1500.0 / w).ceil() as usize + 2;
    let row_txt = unit.repeat(reps);
    let mut rows = String::new();
    for (i, phase) in [0.0, 0.37, 0.71].into_iter().enumerate() {
        let off = (t * SCROLL_SPEED + phase * w).rem_euclid(w);
        rows += &svg::text(-400.0 - off, 420.0 + i as f32 * 112.0, &st, &row_txt);
    }
    let o = ease_out_cubic(prog(t, 0.8, 0.5)) * 0.4;
    svg::group("rotate(-8 540 520)", o, &rows)
}

pub fn render(s: &Stats, t: f32) -> String {
    let mut out = pattern(t);
    out += &shadow_tile(s, Slide::Commits, t, 0.8);

    let body = style(Family::Display, 700, 108.0, 70.0, Anchor::Start, INK, 0.0);
    let mut rolled = String::new();
    for (start, end, lines) in [
        (1.0, 2.95, vec!["You've been busy..."]),
        (2.95, 4.95, vec!["Typing, clicking,", "committing."]),
        (4.95, 6.95, vec!["All those commits,", "counted."]),
    ] {
        let txt: String = lines.iter().enumerate().map(|(i, l)| svg::text(84.0, 1258.0 + i as f32 * 86.0, &body, l)).collect();
        rolled += &swap_line(t, start, end, 0.2, ROLL, &txt);
    }
    out += &clip_band("commits-lines", LINES_BAND.0, LINES_BAND.1, &rolled);

    if t >= COUNT_START {
        // label and number fade/rise in together while the number counts
        let p = ease_out_cubic(prog(t, COUNT_START, 0.35));
        let ls = style(Family::Mono, 600, 100.0, 26.0, Anchor::Start, INK, 4.0);
        out += &rise(p, 40.0, svg::text(84.0, 908.0, &ls, "TOTAL COMMITS"));
        let fin = count(s.commits, 1.0);
        let size = fonts::fit(&fin, Family::Display, 900, 125.0, 220.0, NUMBER_BOX);
        let ns = style(Family::Display, 900, 125.0, size, Anchor::Start, crate::theme::AURORA_TEXT, 0.0);
        let shown = count_frac(s.commits, ease_out_expo(prog(t, COUNT_START, COUNT_DUR)));
        out += &rise(p, 40.0, svg::text(84.0, 1130.0, &ns, &shown));

        let p = ease_out_cubic(prog(t, 7.5, 0.5));
        let avg = format!("{:.1}", s.avg_per_day);
        let l3 = format!("shipping. That's {avg}");
        out += &rise(
            p,
            24.0,
            svg::text(84.0, 1258.0, &body, "Typing, clicking,") + &svg::text(84.0, 1344.0, &body, &l3) + &svg::text(84.0, 1430.0, &body, "commits a day."),
        );

        let ms = style(Family::Mono, 500, 100.0, 26.0, Anchor::End, INK, 3.0);
        let p = ease_out_cubic(prog(t, 7.25, 0.5));
        out += &rise(p, 20.0, svg::text(996.0, 1748.0, &ms, "THAT'S A LOT") + &svg::text(996.0, 1796.0, &ms, "OF CODE SHIPPED"));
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
    fn commits_parses_at_beats() {
        let s = sample();
        for t in [0.0, 0.8, 1.0, 3.0, 5.0, 7.0, 7.25, 7.5, 8.5, 12.6] {
            parse(&render(&s, t));
        }
    }

    #[test]
    fn commits_shows_value() {
        let s = sample();
        let doc = render(&s, 12.6);
        assert!(doc.contains(">10,717<"));
        assert!(doc.contains("TOTAL COMMITS"));
        assert!(doc.contains(&format!("shipping. That&apos;s {:.1}", s.avg_per_day)));
        assert!(doc.contains("OF CODE SHIPPED"));
    }

    #[test]
    fn commits_pattern_is_stroke_only_and_constant_speed() {
        let p = pattern(2.0);
        assert!(p.contains("fill=\"none\"") && p.contains("stroke="));
        assert!(p.contains("rotate(-8"));
        let x = |t: f32| -> f32 {
            let d = pattern(t);
            let i = d.find("<text x=\"").unwrap() + 9;
            d[i..].split('"').next().unwrap().parse().unwrap()
        };
        // mid-slide, away from the wrap point: displacement is linear in t
        let (a, b, c) = (x(2.0), x(3.0), x(4.0));
        assert!(((a - b) - (b - c)).abs() < 0.5 || (a - b).abs() > 300.0 || (b - c).abs() > 300.0);
        assert!((a - b - SCROLL_SPEED).abs() < 0.5 || (b - a) > 100.0);
    }

    #[test]
    fn commits_extreme_fits() {
        let mut s = Stats::load("fixtures/extreme.json").unwrap();
        s.avatar.clear();
        s.commits = 2_500_000;
        parse(&render(&s, 12.6));
        let size = fonts::fit(&count(2_500_000, 1.0), Family::Display, 900, 125.0, 220.0, NUMBER_BOX);
        assert!(fonts::measure("2,500,000", Family::Display, 900, 125.0, size) <= NUMBER_BOX + 0.5);
    }


    #[test]
    fn commits_lines_never_blank() {
        // the intro lines cross-fade at each swap: no frame without a line
        let s = sample();
        let (a, b) = (1.2, 6.8);
        let mut t: f32 = a;
        while t <= b {
            let doc = render(&s, t);
            let o: f32 = ["You&apos;ve been busy...", "Typing, clicking,", "All those commits,"].iter().map(|w| line_opacity(&doc, w)).sum();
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
    fn commits_count_up_tracks_recording() {
        // reference (ref 26.2 s + offset): 4,247 / 7,575 / 9,395 / 10,329 at 6.95 / 7.1 / 7.3 / 7.6
        let s = sample();
        for (t, want) in [(6.95, 4247.0), (7.1, 7575.0), (7.3, 9395.0), (7.6, 10329.0)] {
            let got = shown(&s, t).unwrap_or(0) as f32;
            assert!((got - want).abs() < 0.05 * 10717.0, "at {t}: {got} vs {want}");
        }
        assert_eq!(shown(&s, 9.0), Some(10717));
        assert_eq!(shown(&s, 6.7), None);
        // the number and label fade in while it counts
        let doc = render(&s, 6.95);
        assert!(doc.contains("TOTAL COMMITS"));
        let o = line_opacity(&doc, &count(shown(&s, 6.95).unwrap(), 1.0));
        assert!(o > 0.0 && o < 1.0, "{o}");
    }
}
