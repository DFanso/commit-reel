//! Month slide: 12 base squares over J..D, three lines, then the columns stack up and the
//! peak month is called out.
// beats (reference offsets from slide start 38.8 s; transition occupies our first 0.6 s):
//   0.8 s  "MOST PRODUCTIVE MONTH" label + "Every coder has a / moment..." fade/rise in
//   0.85 s 12 dim base squares pop in left to right over the J F M A M J J A S O N D labels
//   3.0 s  "A moment of pure / brilliance." (old line drifts up as the new one rises)
//   5.0 s  "Here's when you / peaked."  (fades out 6.75..7.0)
//   6.9 s  non-peak columns stack round(month/peak*6) dim squares, bottom up, each square
//          growing up from its bottom edge (done ~7.3)
//   7.3 s  peak column's base turns black and its 6 black squares stack up (done ~7.65)
//   7.75 s lavender cube (corner tile) pops onto the top of the peak column
//   8.0 s  "{Month}" rises in (huge display)
//   8.2 s  "{total} commits in {days} days." fades in
//   8.55 s "Every coder has a / moment. Yours was" rises in above the month
//   9.0 s  at rest until 12.6 s

use crate::anim::{count, ease_out_back, ease_out_cubic, lerp, prog};
use crate::fonts::{self, Family};
use crate::slides::{rise, shadow_tile, style, swap_line};
use crate::stats::Stats;
use crate::svg::{self, Anchor};
use crate::timeline::Slide;

/// Width available to the month name.
pub const MONTH_BOX: f32 = 912.0;
pub const NAME_WEIGHT: u16 = 900;
pub const NAME_STRETCH: f32 = 118.0;
pub const NAME_SIZE: f32 = 240.0;

const INK: &str = "#0b0b0b";
/// Opacity of the dim (non-peak) squares: black over orange.
const DIM: f32 = 0.28;
const SQ: f32 = 64.0;
const PITCH_X: f32 = 77.6;
const PITCH_Y: f32 = 77.0;
const X0: f32 = 86.0;
const BASE_Y: f32 = 1686.0;
const RX: f32 = 12.0;
const MAX_STACK: u32 = 6;

const NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
const LETTERS: [&str; 12] = ["J", "F", "M", "A", "M", "J", "J", "A", "S", "O", "N", "D"];

/// Squares stacked above the base square for a month with `month` commits.
pub fn stack_height(month: u32, peak: u32) -> u32 {
    if peak == 0 {
        return 0;
    }
    ((month as f32 / peak as f32) * MAX_STACK as f32).round().min(MAX_STACK as f32) as u32
}

/// A square growing up from its bottom edge as `p` goes 0 -> 1.
fn grow(x: f32, y: f32, p: f32, fill: &str, opacity: f32) -> String {
    if p <= 0.0 {
        return String::new();
    }
    let (cx, by) = (x + SQ / 2.0, y + SQ);
    svg::group(
        &format!("translate({cx} {by}) scale(1 {p}) translate({} {})", -cx, -by),
        opacity,
        &svg::rect(x, y, SQ, SQ, RX, fill),
    )
}

fn grid(s: &Stats, t: f32) -> String {
    let mut out = String::new();
    let peak = s.peak_month.as_ref();
    let mono = style(Family::Mono, 700, 100.0, 24.0, Anchor::Middle, INK, 0.0);
    for c in 0..12usize {
        let x = X0 + c as f32 * PITCH_X;
        let cx = x + SQ / 2.0;
        let is_peak = peak.is_some_and(|p| p.index == c);

        // base square + label
        let p = ease_out_back(prog(t, 0.85 + c as f32 * 0.02, 0.35)).max(0.0);
        if p > 0.0 {
            let cy = BASE_Y + SQ / 2.0;
            // the peak's base square darkens to solid black as its column starts stacking
            let o = if is_peak { lerp(DIM, 1.0, prog(t, 7.3, 0.1)) } else { DIM };
            let body = svg::group("", o, &svg::rect(x, BASE_Y, SQ, SQ, RX, INK));
            out += &svg::group(&format!("translate({cx} {cy}) scale({p}) translate({} {})", -cx, -cy), p.min(1.0), &body);
            out += &svg::group("", p.min(1.0), &svg::text(cx, 1804.0, &mono, LETTERS[c]));
        }

        // stack
        let Some(pk) = peak else { continue };
        for j in 1..=stack_height(s.months[c], pk.total) {
            let y = BASE_Y - j as f32 * PITCH_Y;
            out += &if is_peak {
                grow(x, y, ease_out_cubic(prog(t, 7.3 + (j - 1) as f32 * 0.05, 0.12)), INK, 1.0)
            } else {
                grow(x, y, ease_out_cubic(prog(t, 6.9 + c as f32 * 0.012 + (j - 1) as f32 * 0.06, 0.15)), INK, DIM)
            };
        }
    }
    out
}

pub fn render(s: &Stats, t: f32) -> String {
    let mut out = String::new();

    let p = ease_out_cubic(prog(t, 0.8, 0.4));
    let ls = style(Family::Mono, 700, 100.0, 26.0, Anchor::Start, INK, 6.4);
    out += &svg::group("", p, &svg::text(84.0, 362.0, &ls, "MOST PRODUCTIVE MONTH"));

    let body = style(Family::Display, 700, 108.0, 70.0, Anchor::Start, INK, 0.0);
    let two = |a: &str, b: &str| svg::text(84.0, 472.0, &body, a) + &svg::text(84.0, 556.0, &body, b);
    for (start, end, a, b) in [
        (0.8, 3.0, "Every coder has a", "moment..."),
        (3.0, 5.0, "A moment of pure", "brilliance."),
        (5.0, 7.0, "Here's when you", "peaked."),
    ] {
        out += &swap_line(t, start, end, 0.3, 24.0, &two(a, b));
    }

    out += &grid(s, t);
    out += &shadow_tile(Slide::Month, t, 7.75);

    let name = s.peak_month.as_ref().map_or("\u{2014}", |p| NAMES[p.index.min(11)]);
    let size = fonts::fit(name, Family::Display, NAME_WEIGHT, NAME_STRETCH, NAME_SIZE, MONTH_BOX);
    let ns = style(Family::Display, NAME_WEIGHT, NAME_STRETCH, size, Anchor::Start, INK, 0.0);
    let p = ease_out_cubic(prog(t, 8.0, 0.5));
    if p > 0.0 {
        out += &rise(p, 40.0, svg::text(80.0, 830.0, &ns, name));
    }
    if let Some(pk) = &s.peak_month {
        let p = ease_out_cubic(prog(t, 8.2, 0.4));
        if p > 0.0 {
            let st = style(Family::Body, 500, 100.0, 50.0, Anchor::Start, INK, 0.0);
            let line = format!("{} commits in {} days.", count(pk.total, 1.0), pk.days);
            out += &rise(p, 16.0, svg::text(84.0, 948.0, &st, &line));
        }
    }
    let p = ease_out_cubic(prog(t, 8.55, 0.45));
    if p > 0.0 {
        out += &rise(p, 24.0, two("Every coder has a", "moment. Yours was"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anim::count;
    use crate::fonts::{self, Family};
    use crate::svg;
    use resvg::usvg;

    fn sample() -> Stats {
        Stats::load("fixtures/sample.json").unwrap()
    }

    fn parse(doc: &str) {
        usvg::Tree::from_str(&svg::doc(doc), &usvg::Options { fontdb: fonts::db().clone(), ..Default::default() }).unwrap();
    }

    #[test]
    fn month_parses_at_beats() {
        let s = sample();
        for t in [0.0, 0.8, 1.0, 3.0, 5.0, 6.9, 7.3, 7.75, 8.0, 8.2, 8.55, 12.6] {
            parse(&render(&s, t));
        }
    }

    #[test]
    fn month_shows_value() {
        let s = sample();
        let doc = render(&s, 12.6);
        assert!(doc.contains(">July<"));
        assert!(doc.contains(&format!(">{} commits in 31 days.<", count(1899, 1.0))));
        assert!(doc.contains(">Every coder has a<"));
        assert!(doc.contains(">moment. Yours was<"));
        assert!(doc.contains("MOST PRODUCTIVE MONTH"));
        for l in ["J", "F", "M", "A", "S", "O", "N", "D"] {
            assert!(doc.contains(&format!(">{l}<")));
        }
    }

    #[test]
    fn month_lines_cross_fade() {
        let s = sample();
        assert!(render(&s, 2.0).contains(">moment...<"));
        assert!(!render(&s, 4.0).contains(">moment...<"));
        assert!(render(&s, 4.0).contains(">brilliance.<"));
        assert!(render(&s, 6.0).contains(">Here&apos;s when you<"));
        assert!(!render(&s, 12.6).contains(">Here&apos;s when you<"));
        assert!(!render(&s, 6.0).contains(">July<"));
    }

    #[test]
    fn month_stacks_scale_to_peak() {
        let s = sample();
        let p = s.peak_month.as_ref().unwrap();
        let heights: Vec<u32> = s.months.iter().map(|m| stack_height(*m, p.total)).collect();
        assert_eq!(heights, vec![2, 2, 3, 3, 3, 3, 6, 3, 2, 2, 2, 2]);
        assert_eq!(stack_height(0, p.total), 0);
        assert_eq!(stack_height(0, 0), 0);
        // 12 base squares + 33 stacked squares at rest; only the 12 base before the reveal
        assert_eq!(render(&s, 12.6).matches("rx=\"12\"").count(), 12 + 33);
        assert_eq!(render(&s, 5.0).matches("rx=\"12\"").count(), 12);
    }

    #[test]
    fn month_corner_cube_at_rest_pose() {
        let s = sample();
        let doc = render(&s, 12.6);
        let (x, y, w, h, rot, col) = crate::scene::corner_tile(crate::timeline::Slide::Month);
        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
        assert!(doc.contains(&format!("translate({cx} {cy}) rotate({rot}) scale(1)")));
        assert!(doc.contains(col));
    }

    #[test]
    fn month_empty_shows_dash() {
        let s = Stats::load("fixtures/empty.json").unwrap();
        let doc = render(&s, 12.6);
        assert!(doc.contains(">\u{2014}<"));
        assert!(!doc.contains("commits in"));
        assert_eq!(doc.matches("rx=\"12\"").count(), 12);
        parse(&doc);
    }

    #[test]
    fn month_extreme_fits() {
        let mut s = Stats::load("fixtures/extreme.json").unwrap();
        s.avatar.clear();
        parse(&render(&s, 12.6));
        assert!(render(&s, 12.6).contains(">December<"));
        let size = fonts::fit("September", Family::Display, NAME_WEIGHT, NAME_STRETCH, NAME_SIZE, MONTH_BOX);
        assert!(fonts::measure("September", Family::Display, NAME_WEIGHT, NAME_STRETCH, size) <= MONTH_BOX + 0.5);
    }
}
