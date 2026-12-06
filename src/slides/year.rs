//! Year slide: "20"/"26" stacked, mini grid lighting up, green tile pops, tagline.
// beats (reference offset from slide start 3.2 s; the "Counting your commits..." loading
// screen is dropped, so our slide starts on the lime page):
//   0.0 s  "20" / "26" rise in (ref ~1.0 s)
//   0.6 s  5x4 mini grid cells light up in a diagonal stagger (ref ~1.5-2.0 s)
//   1.0 s  green tile pops in with a back-ease (ref ~1.7 s)
//   1.0 s  "Your year in / code is ready." fades up (ref ~1.5 s)
//   2.0 s  everything at rest until 4.5 s

use crate::anim::{ease_out_back, ease_out_cubic, lerp, prog};
use crate::fonts::{self, Family};
use crate::scene::corner_tile;
use crate::stats::Stats;
use crate::svg::{self, Anchor, TextStyle};
use crate::timeline::Slide;

/// Width available to the stacked year digits.
pub const DIGITS_BOX: f32 = 930.0;

fn display(size: f32, anchor: Anchor, stretch: f32, weight: u16) -> TextStyle {
    TextStyle {
        family: Family::Display,
        weight,
        stretch,
        size,
        fill: crate::theme::TEXT.into(),
        anchor,
        letter_spacing: 0.0,
        stroke: None,
    }
}

pub fn render(s: &Stats, t: f32) -> String {
    let y = s.year.to_string();
    let (hi, lo) = (
        y.get(..2).unwrap_or("20").to_string(),
        y.get(2..4).unwrap_or("26").to_string(),
    );
    let size = fonts::fit(&hi, Family::Display, 900, 110.0, 680.0, DIGITS_BOX)
        .min(fonts::fit(&lo, Family::Display, 900, 110.0, 680.0, DIGITS_BOX));
    let st = TextStyle { fill: crate::theme::AURORA_TEXT.into(), ..display(size, Anchor::Start, 110.0, 900) };
    let mut out = String::new();
    for (i, (txt, base)) in [(&hi, 715.0), (&lo, 1188.0)].into_iter().enumerate() {
        let p = ease_out_cubic(prog(t, 0.0 + i as f32 * 0.12, 0.5));
        let dy = lerp(80.0, 0.0, p);
        out += &svg::group(&format!("translate(0 {dy})"), p, &svg::text(20.0, base, &st, txt));
    }

    // mini grid, 5 columns x 4 rows
    let n = s.grid.len();
    for col in 0..5usize {
        for row in 0..4usize {
            let level = if n >= 5 { s.grid[n - 5 + col].get(row).copied().unwrap_or(0) } else { 0 };
            let a = [0.12, 0.28, 0.48, 0.72, 1.0][(level as usize).min(4)];
            let cell = [crate::theme::LILAC, crate::theme::VIOLET, crate::theme::VIOLET, crate::theme::CYAN, crate::theme::AQUA][(level as usize).min(4)];
            let p = ease_out_back(prog(t, 0.6 + (col + row) as f32 * 0.07, 0.35));
            let (x, y) = (76.0 + col as f32 * 88.0, 1285.0 + row as f32 * 88.0);
            let (cx, cy) = (x + 34.0, y + 34.0);
            let body = svg::group("", a, &svg::rect(x, y, 68.0, 68.0, 14.0, cell));
            out += &svg::group(&format!("translate({cx} {cy}) scale({p}) translate({} {})", -cx, -cy), p.clamp(0.0, 1.0), &body);
        }
    }

    // tile
    let (x, ty, w, h, rot, col) = corner_tile(Slide::Year);
    let p = ease_out_back(prog(t, 1.0, 0.5)).max(0.0);
    let (cx, cy) = (x + w / 2.0, ty + h / 2.0);
    let tile = crate::theme::glass_tile(cx - w / 2.0, cy - h / 2.0, w, h, 40.0, col);
    out += &svg::group(&format!("translate({cx} {cy}) rotate({rot}) scale({p}) translate({} {})", -cx, -cy), 1.0, &tile);

    // tagline
    let p = ease_out_cubic(prog(t, 1.0, 0.5));
    let tag = display(64.0, Anchor::Start, 105.0, 800);
    let lines = svg::text(76.0, 1739.0, &tag, "Your year in") + &svg::text(76.0, 1814.0, &tag, "code is ready.");
    out += &crate::slides::rise(p, 30.0, lines);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::usvg;

    fn sample() -> Stats {
        Stats::load("fixtures/sample.json").unwrap()
    }

    #[test]
    fn year_parses_at_beats() {
        let s = sample();
        for t in [0.0, 0.6, 1.0, 2.0, 4.5] {
            let doc = svg::doc(&render(&s, t));
            usvg::Tree::from_str(&doc, &usvg::Options { fontdb: fonts::db().clone(), ..Default::default() }).unwrap();
        }
    }

    #[test]
    fn year_shows_value() {
        let s = sample();
        let doc = render(&s, 4.5);
        let y = s.year.to_string();
        assert!(doc.contains(&format!(">{}<", &y[..2])) && doc.contains(&format!(">{}<", &y[2..])));
        assert!(doc.contains("code is ready."));
        assert!(!doc.contains("TAP"));
    }
}
