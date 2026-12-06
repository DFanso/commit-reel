//! Stars slide: sparkles pop in and twinkle, three lines, then the giant lime count-up.
// beats (reference offsets from slide start 63.9 s; transition occupies our first 0.6 s):
//   0.8 s  "TOTAL STARS · ALL TIME" label + "They say reach / for the stars..." fade/rise in;
//          cream tile pops in bottom-right
//   0.8 s  sparkles pop in with a back-ease: lime (large, right of the lines), pink (0.9),
//          white small (1.0), lavender (1.05, bottom-left); each then twinkles (scale/turn)
//   2.8 s  "But you didn't / just reach." rolls in 2.8..3.0 (blocks roll up one block height; clipped band)
//   4.8 s  "You collected / them."  (rolls out 6.8..7.0)
//   6.78 s giant lime number fades in and counts 0 -> N over 1.4 s, front-loaded
//          (ref 51 / 80 / 119 / 138 / 150 / 159 at 6.75 / 6.9 / 7.03 / 7.15 / 7.28 / 7.4; 168 by 8.1)
//   6.85 s small burst sparkles (white, pink, lavender, lime) pop around the number and fade by ~8.3
//   6.95 s "You didn't / reach. You / collected." (huge display, cream) fades/rises in below
//   7.4 s  "They say reach / for the stars." rises in at the top
//   8.3 s  at rest until 12.6 s

use crate::anim::{count_frac, ease_out_back, ease_out_cubic, ease_out_expo, prog};
use crate::fonts::{self, Family};
use crate::slides::{clip_lines, rise, shadow_tile, style, swap_line};
use crate::stats::Stats;
use crate::svg::{self, Anchor};
use crate::timeline::Slide;

/// Left edge of the giant lime number (the recording sets it a little right of the margin).
pub const NUMBER_X: f32 = 94.0;
/// Width available to the giant lime number (it runs nearly to the right edge, as recorded).
pub const NUMBER_BOX: f32 = 930.0;
pub const NUMBER_WEIGHT: u16 = 900;
pub const NUMBER_STRETCH: f32 = 125.0;
pub const NUMBER_SIZE: f32 = 415.0;

const LIME: &str = "#d4ff3a";
const PINK: &str = "#ff4fb0";
const WHITE: &str = "#ffffff";
const LAVENDER: &str = "#c9b8ff";
const CREAM: &str = "#f3f1ec";
/// Intro blocks roll by their own height (two 85 px lines).
const ROLL: f32 = 170.0;
const COUNT_START: f32 = 6.78;
const COUNT_DUR: f32 = 1.4;

/// Resident sparkles: (cx, cy, tip radius, colour, pop-in time, twinkle phase).
const SPARKLES: [(f32, f32, f32, &str, f32, f32); 4] = [
    (852.0, 498.0, 112.0, LIME, 0.8, 0.0),
    (616.0, 644.0, 40.0, PINK, 0.9, 1.7),
    (932.0, 752.0, 26.0, WHITE, 1.0, 3.1),
    (160.0, 1544.0, 50.0, LAVENDER, 1.05, 4.4),
];

/// Burst sparkles around the number during the count-up: (cx, cy, r, colour, pop-in time).
const BURSTS: [(f32, f32, f32, &str, f32); 6] = [
    (576.0, 676.0, 22.0, LAVENDER, 6.85),
    (1000.0, 920.0, 16.0, WHITE, 6.9),
    (216.0, 1106.0, 18.0, PINK, 6.95),
    (772.0, 1090.0, 12.0, LIME, 7.0),
    (130.0, 820.0, 12.0, WHITE, 7.05),
    (880.0, 1110.0, 10.0, LIME, 7.1),
];

/// A sparkle at `(cx, cy)` scaled by `k` and turned `rot` degrees about its centre.
fn star(cx: f32, cy: f32, r: f32, col: &str, k: f32, rot: f32, o: f32) -> String {
    svg::group(
        &format!("translate({cx} {cy}) rotate({rot}) scale({k}) translate({} {})", -cx, -cy),
        o,
        &svg::sparkle(cx, cy, r, col),
    )
}

fn sparkles(t: f32) -> String {
    let mut out = String::new();
    for (cx, cy, r, col, at, phase) in SPARKLES {
        let p = ease_out_back(prog(t, at, 0.5)).max(0.0);
        if p <= 0.0 {
            continue;
        }
        // twinkle: a slow scale oscillation with a slight turn, once popped in
        let w = (t - at) * std::f32::consts::TAU / 1.6 + phase;
        let settle = prog(t, at + 0.5, 0.3);
        let k = p * (1.0 + 0.09 * settle * w.sin());
        let rot = 6.0 * settle * (w * 0.5).sin();
        out += &star(cx, cy, r, col, k, rot, p.min(1.0));
    }
    for (cx, cy, r, col, at) in BURSTS {
        let p = ease_out_back(prog(t, at, 0.35)).max(0.0);
        let o = p.min(1.0) * (1.0 - prog(t, at + 0.6, 0.6));
        if o <= 0.0 {
            continue;
        }
        out += &star(cx, cy, r, col, p, 0.0, o);
    }
    out
}

pub fn render(s: &Stats, t: f32) -> String {
    let mut out = String::new();
    out += &shadow_tile(s, Slide::Stars, t, 0.8);

    let p = ease_out_cubic(prog(t, 0.8, 0.4));
    let ls = style(Family::Mono, 700, 100.0, 26.0, Anchor::Start, LIME, 6.4);
    out += &svg::group("", p, &svg::text(84.0, 362.0, &ls, "TOTAL STARS \u{b7} ALL TIME"));

    let body = style(Family::Display, 700, 108.0, 70.0, Anchor::Start, WHITE, 0.0);
    let two = |a: &str, b: &str| svg::text(84.0, 472.0, &body, a) + &svg::text(84.0, 556.0, &body, b);
    let mut rolled = String::new();
    for (start, end, a, b) in [
        (0.8, 2.9, "They say reach", "for the stars..."),
        (2.9, 4.9, "But you didn't", "just reach."),
        (4.9, 6.9, "You collected", "them."),
    ] {
        rolled += &swap_line(t, start, end, 0.2, ROLL, &two(a, b));
    }
    out += &clip_lines("stars-lines", &rolled);

    out += &sparkles(t);

    // reveal
    if t >= COUNT_START {
        let fin = count_frac(s.stars, 1.0);
        let size = fonts::fit(&fin, Family::Display, NUMBER_WEIGHT, NUMBER_STRETCH, NUMBER_SIZE, NUMBER_BOX);
        let ns = style(Family::Display, NUMBER_WEIGHT, NUMBER_STRETCH, size, Anchor::Start, LIME, 0.0);
        let shown = count_frac(s.stars, ease_out_expo(prog(t, COUNT_START, COUNT_DUR)));
        let p = ease_out_cubic(prog(t, COUNT_START, 0.3));
        out += &rise(p, 44.0, svg::text(NUMBER_X, 1046.0, &ns, &shown));
    }
    let p = ease_out_cubic(prog(t, 6.95, 0.45));
    if p > 0.0 {
        let hs = style(Family::Display, 900, 125.0, 89.0, Anchor::Start, CREAM, 0.0);
        let txt: String = ["You didn't", "reach. You", "collected."]
            .iter()
            .enumerate()
            .map(|(i, l)| svg::text(84.0, 1212.0 + i as f32 * 98.0, &hs, l))
            .collect();
        out += &rise(p, 30.0, txt);
    }
    let p = ease_out_cubic(prog(t, 7.4, 0.45));
    if p > 0.0 {
        out += &rise(p, 24.0, two("They say reach", "for the stars."));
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

    /// Opacity of the innermost group enclosing the text `word` (0 if absent).
    fn line_opacity(doc: &str, word: &str) -> f32 {
        let Some(end) = doc.find(&format!(">{word}<")) else { return 0.0 };
        let i = doc[..end].rfind("opacity=\"").unwrap() + 9;
        doc[i..].split('"').next().unwrap().parse().unwrap()
    }

    #[test]
    fn stars_parses_at_beats() {
        let s = sample();
        for t in [0.0, 0.8, 1.0, 1.05, 3.0, 5.0, 6.7, 6.95, 7.3, 8.1, 12.6] {
            parse(&render(&s, t));
        }
    }

    #[test]
    fn stars_shows_value() {
        let s = sample();
        let doc = render(&s, 12.6);
        assert!(doc.contains(">168<"));
        assert!(doc.contains("TOTAL STARS \u{b7} ALL TIME"));
        for l in ["You didn&apos;t", "reach. You", "collected.", "They say reach", "for the stars."] {
            assert!(doc.contains(&format!(">{l}<")), "{l}");
        }
        assert!(doc.contains("#d4ff3a"));
    }

    #[test]
    fn stars_counts_up() {
        let s = sample();
        assert!(!render(&s, 6.5).contains(">168<"));
        let mid = render(&s, 7.0);
        assert!(!mid.contains(">168<") && !mid.contains(">0<"), "count-up in progress at 7.0");
        assert!(render(&s, 8.2).contains(">168<"));
    }

    #[test]
    fn stars_lines_cross_fade() {
        let s = sample();
        assert!(render(&s, 2.0).contains(">for the stars...<"));
        assert!(render(&s, 4.0).contains(">But you didn&apos;t<"));
        assert!(render(&s, 6.0).contains(">You collected<"));
        assert!(!render(&s, 12.6).contains(">You collected<"));
        assert!(!render(&s, 12.6).contains(">for the stars...<"));
        let lines = ["They say reach", "But you didn&apos;t", "You collected"];
        let mut t: f32 = 1.0;
        while t <= 6.7 {
            let doc = render(&s, t);
            let o: f32 = lines.iter().map(|w| line_opacity(&doc, w)).sum();
            assert!(o > 0.99, "blank at {t}: {o}");
            t += 0.01;
        }
    }

    #[test]
    fn stars_sparkles_pop_and_twinkle() {
        let s = sample();
        // four sparkle colours at rest; none before the transition ends
        let rest = render(&s, 12.6);
        for c in ["#d4ff3a", "#ff4fb0", "#ffffff", "#c9b8ff"] {
            assert!(rest.contains(&format!(" Z\" fill=\"{c}\"")), "{c}");
        }
        assert!(!render(&s, 0.5).contains("<path"));
        // twinkle: the lime sparkle's transform changes over time once popped
        let first = |d: &str| d.split("<path").next().unwrap().rsplit("transform=\"").next().unwrap().split('"').next().unwrap().to_string();
        assert_ne!(first(&render(&s, 3.0)), first(&render(&s, 3.4)));
    }

    #[test]
    fn stars_corner_tile_at_rest() {
        let s = sample();
        let doc = render(&s, 12.6);
        let (x, y, w, h, rot, col) = crate::scene::corner_tile(crate::timeline::Slide::Stars);
        assert!(doc.contains(&format!("translate({} {}) rotate({rot}) scale(1)", x + w / 2.0, y + h / 2.0)));
        assert!(doc.contains(col));
    }

    #[test]
    fn stars_extreme_and_empty() {
        let mut x = Stats::load("fixtures/extreme.json").unwrap();
        x.avatar.clear();
        let doc = render(&x, 12.6);
        assert!(doc.contains(">2,500,000<"));
        parse(&doc);
        let size = fonts::fit("2,500,000", Family::Display, NUMBER_WEIGHT, NUMBER_STRETCH, NUMBER_SIZE, NUMBER_BOX);
        assert!(fonts::measure("2,500,000", Family::Display, NUMBER_WEIGHT, NUMBER_STRETCH, size) <= NUMBER_BOX + 0.5);
        const { assert!(NUMBER_X + NUMBER_BOX <= 1080.0 - 48.0) };

        let e = Stats::load("fixtures/empty.json").unwrap();
        let doc = render(&e, 12.6);
        assert!(doc.contains(">0<"));
        parse(&doc);
    }
}
