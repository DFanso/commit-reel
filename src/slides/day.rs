//! Day slide: outlined Monday..Sunday list, three lines, then a highlight scans the list and
//! lands on the best day, which fills solid and grows.
// beats (reference offsets from slide start 51.3 s; transition occupies our first 0.6 s):
//   0.8 s  "PEAK PERFORMANCE DAY" label + "We've analyzed your / patterns." fade/rise in;
//          black tile (cream shadow) pops in bottom-right
//   0.9 s  outlined weekday rows rise in top to bottom (0.05 s stagger); Sat/Sun at ~40%
//   2.8 s  "One day stood out / above the rest." rolls in 2.8..3.0 (blocks roll up one block height; clipped band)
//   4.8 s  "Your most productive / day."  (rolls out 6.8..7.0)
//   6.85 s a solid fill scans down the list one row per 0.085 s (each fading over 0.15 s),
//          wraps to Monday and stops on the best day (~7.6 s for Wednesday)
//   land   best day turns solid and scales to 1.1 (0.3 s back-ease); rows below shift down
//   7.7 s  "We analysed your / patterns. One day / stood out." rises in (not without a best day)
//   7.75 s "{n} commits on {Day}s. The code just flows." (body, wrapped) fades in bottom-left
//   8.3 s  at rest until 12.6 s

use crate::anim::{count, ease_out_back, ease_out_cubic, lerp, prog};
use crate::fonts::{self, Family};
use crate::slides::{clip_lines, rise, shadow_tile, style, swap_line};
use crate::stats::Stats;
use crate::svg::{self, Anchor};
use crate::timeline::Slide;

/// Width available to a weekday row (1080 minus 84 px margins), including the best day's
/// 1.1x growth.
pub const DAY_BOX: f32 = 912.0;
pub const WEEKEND_OPACITY: f32 = 0.4;
pub const BEST_SCALE: f32 = 1.1;
pub const SOLID_WEIGHT: u16 = 900;
pub const OUTLINE_WEIGHT: u16 = 900;
pub const STRETCH: f32 = 125.0;
/// Width the wrapped stat line may use (left of the black tile).
pub const STAT_BOX: f32 = 580.0;

const INK: &str = crate::theme::TEXT;
/// Intro blocks roll by their own height (two 85 px lines).
const ROLL: f32 = 170.0;
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const X: f32 = 84.0;
const ROW0: f32 = 794.0;
const PITCH: f32 = 116.0;
const SCAN_START: f32 = 6.85;
const SCAN_STEP: f32 = 0.085;

/// Weekday font size: the widest name, solid and grown, fits `DAY_BOX`.
pub fn day_size() -> f32 {
    fonts::fit("Wednesday", Family::Display, SOLID_WEIGHT, STRETCH, 112.0, DAY_BOX / BEST_SCALE)
}

pub fn stat_line(s: &Stats) -> String {
    match s.best_weekday {
        Some((i, n)) => format!("{} commits on {}s. The code just flows.", count(n, 1.0), DAYS[i.min(6)]),
        None => "\u{2014}".to_string(),
    }
}

/// Greedy word wrap to `max` px.
fn wrap(text: &str, fam: Family, weight: u16, size: f32, max: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for w in text.split_whitespace() {
        match lines.last_mut() {
            Some(l) if fonts::measure(&format!("{l} {w}"), fam, weight, 100.0, size) <= max => {
                l.push(' ');
                l.push_str(w);
            }
            _ => lines.push(w.to_string()),
        }
    }
    lines
}

/// Time the scan lands on the best day.
fn land_time(best: usize) -> f32 {
    SCAN_START + (7 + best) as f32 * SCAN_STEP
}

/// Strength (0..1) of the scanning fill on row `i` at `t`, excluding the final landing.
fn scan(t: f32, i: usize, best: Option<usize>) -> f32 {
    let Some(b) = best else { return 0.0 };
    let mut v: f32 = 0.0;
    for k in [i, i + 7] {
        if k >= 7 + b {
            continue;
        }
        let at = SCAN_START + k as f32 * SCAN_STEP;
        if t >= at {
            v = v.max(1.0 - prog(t, at + SCAN_STEP, 0.15));
        }
    }
    v
}

fn list(s: &Stats, t: f32) -> String {
    let size = day_size();
    let best = s.best_weekday.map(|(i, _)| i.min(6));
    let q = best.map_or(0.0, |b| ease_out_back(prog(t, land_time(b), 0.3)));
    let landed = best.is_some_and(|b| t >= land_time(b));
    let mut outline = style(Family::Display, OUTLINE_WEIGHT, STRETCH, size, Anchor::Start, "none", 0.0);
    outline.stroke = Some((INK.into(), 4.5));
    let fill = style(Family::Display, OUTLINE_WEIGHT, STRETCH, size, Anchor::Start, INK, 0.0);
    let solid = style(Family::Display, SOLID_WEIGHT, STRETCH, size, Anchor::Start, crate::theme::AURORA_TEXT, 0.0);

    let mut out = String::new();
    for (i, name) in DAYS.iter().enumerate() {
        let p = ease_out_cubic(prog(t, 0.9 + i as f32 * 0.05, 0.45));
        if p <= 0.0 {
            continue;
        }
        let shift = match best {
            Some(b) if i == b => 30.0 * q,
            Some(b) if i > b => 52.0 * q,
            _ => 0.0,
        };
        let y = ROW0 + i as f32 * PITCH + shift;
        let is_best = landed && Some(i) == best;
        // a weekend best day comes up to full strength as it lands
        let dim = if i < 5 { 1.0 } else if is_best { lerp(WEEKEND_OPACITY, 1.0, q.min(1.0)) } else { WEEKEND_OPACITY };
        let row = if is_best {
            let k = lerp(1.0, BEST_SCALE, q);
            svg::group(&format!("translate({X} {y}) scale({k}) translate({} {})", -X, -y), 1.0, &svg::text(X, y, &solid, name))
        } else {
            let mut r = svg::text(X, y, &outline, name);
            let v = scan(t, i, best);
            if v > 0.0 {
                r += &svg::group("", v, &svg::text(X, y, &fill, name));
            }
            r
        };
        out += &rise(p, 40.0, svg::group("", dim, &row));
    }
    out
}

pub fn render(s: &Stats, t: f32) -> String {
    let mut out = String::new();
    out += &shadow_tile(s, Slide::Day, t, 0.8);

    let p = ease_out_cubic(prog(t, 0.8, 0.4));
    let ls = style(Family::Mono, 700, 100.0, 26.0, Anchor::Start, INK, 6.4);
    out += &svg::group("", p, &svg::text(84.0, 362.0, &ls, "PEAK PERFORMANCE DAY"));

    let body = style(Family::Display, 700, 108.0, 70.0, Anchor::Start, INK, 0.0);
    let lines = |ls: &[&str]| -> String { ls.iter().enumerate().map(|(i, l)| svg::text(84.0, 472.0 + i as f32 * 85.0, &body, l)).collect() };
    let mut rolled = String::new();
    for (start, end, ls) in [
        (0.8, 2.9, ["We've analyzed your", "patterns."]),
        (2.9, 4.9, ["One day stood out", "above the rest."]),
        (4.9, 6.9, ["Your most productive", "day."]),
    ] {
        rolled += &swap_line(t, start, end, 0.2, ROLL, &lines(&ls));
    }
    out += &clip_lines("day-lines", &rolled);

    out += &list(s, t);

    let p = ease_out_cubic(prog(t, 7.7, 0.45));
    if p > 0.0 && s.best_weekday.is_some() {
        out += &rise(p, 24.0, lines(&["We analysed your", "patterns. One day", "stood out."]));
    }
    let p = ease_out_cubic(prog(t, 7.75, 0.45));
    if p > 0.0 {
        let st = style(Family::Body, 500, 100.0, 50.0, Anchor::Start, INK, 0.0);
        let txt: String = wrap(&stat_line(s), Family::Body, 500, 50.0, STAT_BOX)
            .iter()
            .enumerate()
            .map(|(i, l)| svg::text(84.0, 1668.0 + i as f32 * 63.0, &st, l))
            .collect();
        out += &rise(p, 16.0, txt);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::{self, Family};
    use crate::svg;
    use resvg::usvg;

    fn sample() -> Stats {
        Stats::load("fixtures/sample.json").unwrap()
    }

    fn parse(doc: &str) {
        usvg::Tree::from_str(&svg::doc(doc), &usvg::Options { fontdb: fonts::db().clone(), ..Default::default() }).unwrap();
    }

    /// The `<text ...>` element whose content is `word`.
    fn element<'a>(doc: &'a str, word: &str) -> &'a str {
        let end = doc.find(&format!(">{word}<")).unwrap_or_else(|| panic!("{word} missing"));
        let start = doc[..end].rfind("<text").unwrap();
        &doc[start..end]
    }

    /// Opacity of the innermost group enclosing `word`.
    fn opacity(doc: &str, word: &str) -> f32 {
        let end = doc.find(&format!(">{word}<")).unwrap();
        let i = doc[..end].rfind("opacity=\"").unwrap() + 9;
        doc[i..].split('"').next().unwrap().parse().unwrap()
    }

    #[test]
    fn day_parses_at_beats() {
        let s = sample();
        for t in [0.0, 0.8, 1.0, 3.0, 5.0, 6.85, 7.3, 7.6, 7.9, 8.0, 8.3, 12.6] {
            parse(&render(&s, t));
        }
    }

    #[test]
    fn day_shows_value() {
        let s = sample();
        let doc = render(&s, 12.6);
        assert!(doc.contains(">Wednesday<"));
        assert!(doc.contains("PEAK PERFORMANCE DAY"));
        assert_eq!(stat_line(&s), "1,898 commits on Wednesdays. The code just flows.");
        assert!(doc.contains(">1,898 commits on<"));
        assert!(doc.contains(">We analysed your<"));
        assert!(doc.contains(">stood out.<"));
    }

    #[test]
    fn day_lines_cross_fade() {
        let s = sample();
        assert!(render(&s, 2.0).contains("We&apos;ve analyzed your"));
        assert!(render(&s, 4.0).contains("One day stood out"));
        assert!(render(&s, 6.0).contains("Your most productive"));
        assert!(!render(&s, 12.6).contains("Your most productive"));
        assert!(!render(&s, 6.0).contains("commits on"));
    }

    #[test]
    fn day_best_is_solid_others_outlined_weekend_dim() {
        let s = sample();
        let doc = render(&s, 12.6);
        assert!(!element(&doc, "Wednesday").contains("stroke="));
        assert!(element(&doc, "Wednesday").contains("fill=\"url(#aurora-text)\""));
        for d in ["Monday", "Tuesday", "Thursday", "Friday", "Saturday", "Sunday"] {
            assert!(element(&doc, d).contains(&format!("stroke=\"{}\"", crate::theme::TEXT)), "{d} not outlined");
        }
        assert!((opacity(&doc, "Saturday") - WEEKEND_OPACITY).abs() < 1e-3);
        assert!((opacity(&doc, "Sunday") - WEEKEND_OPACITY).abs() < 1e-3);
        assert!((opacity(&doc, "Monday") - 1.0).abs() < 1e-3);
        assert!(doc.contains(&format!("scale({BEST_SCALE})")));
    }

    #[test]
    fn day_weekend_best_is_full_strength() {
        let mut s = Stats::load("fixtures/extreme.json").unwrap();
        s.avatar.clear();
        let doc = render(&s, 12.6);
        assert!(!element(&doc, "Sunday").contains("stroke="));
        assert!((opacity(&doc, "Saturday") - WEEKEND_OPACITY).abs() < 1e-3);
        assert!(opacity(&doc, "Sunday") > 0.99);
        parse(&doc);
    }

    #[test]
    fn day_corner_tile_at_rest() {
        let s = sample();
        let doc = render(&s, 12.6);
        let (x, y, w, h, rot, _) = crate::scene::corner_tile(crate::timeline::Slide::Day);
        assert!(doc.contains(&format!("translate({} {}) rotate({rot}) scale(1)", x + w / 2.0, y + h / 2.0)));
    }

    #[test]
    fn day_empty_all_outlined_dash() {
        let s = Stats::load("fixtures/empty.json").unwrap();
        let doc = render(&s, 12.6);
        for d in ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"] {
            assert!(element(&doc, d).contains("stroke="), "{d} not outlined");
        }
        assert!(doc.contains(">\u{2014}<"));
        assert!(!doc.contains("commits on"));
        assert!(!doc.contains("stood out."));
        parse(&doc);
    }

    #[test]
    fn day_wednesday_fits_at_scale() {
        let w = fonts::measure("Wednesday", Family::Display, SOLID_WEIGHT, STRETCH, day_size()) * BEST_SCALE;
        assert!(w <= DAY_BOX + 0.5, "{w}");
        const { assert!(84.0 + DAY_BOX <= 1080.0 - 84.0 + 0.5) };
    }
}
