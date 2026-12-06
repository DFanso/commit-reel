//! Languages slide: three lines, then the tilted #1 card and the ranked rows.
// beats (reference offsets from slide start 76.4 s; transition occupies our first 0.6 s):
//   0.8 s  "TOP LANGUAGES" label + "You speak many / languages..." fade/rise in; white tile
//          (black shadow) pops in bottom-left
//   2.8 s  "But a few resonated / deeply." rolls in 2.8..3.0 (blocks roll up one block height; clipped band)
//   4.8 s  "Your top tools of choice."  (rolls out 6.8..7.0)
//   7.06 s black #1 card (rotated CARD_ROT) flips up from its bottom edge (0.3 s back-ease):
//          lime "1", the top language in cream, lime "{pct}% OF CODE" counting up over 1.0 s
//          (the count starts 0.1 s before the flip, as recorded)
//          (front-loaded: ref 44% / 48% / 51% / 53% / 54% / 55% at 7.15 / 7.3 / 7.4 / 7.53 / 7.65 / 7.9)
//   7.2 s  rows 2..n slide in from the right one after another (0.1 s stagger): rank, name,
//          right-aligned "{pct}%" counting up over 1.0 s, divider under every row but the last
//   7.5 s  "These five / spoke back." (huge display; count in words) fades/rises in at the top;
//          with no languages "No public / code yet." and no card or rows
//   8.6 s  at rest until 12.6 s

use crate::anim::{count_frac, ease_out_back, ease_out_cubic, ease_out_expo, prog};
use crate::fonts::{self, Family};
use crate::slides::{clip_lines, rise, shadow_tile, style, swap_line};
use crate::stats::{Lang, Stats};
use crate::svg::{self, Anchor};
use crate::timeline::Slide;

/// Width available to the #1 language name inside the card.
pub const CARD_NAME_BOX: f32 = 740.0;
/// Width available to a row's language name (between the rank and the percentage).
pub const ROW_NAME_BOX: f32 = 600.0;
pub const NAME_WEIGHT: u16 = 900;
pub const NAME_STRETCH: f32 = 125.0;
pub const CARD_NAME_SIZE: f32 = 88.0;
pub const ROW_NAME_WEIGHT: u16 = 700;
pub const ROW_NAME_STRETCH: f32 = 110.0;
pub const ROW_NAME_SIZE: f32 = 64.0;
/// Rotation of the #1 card (degrees).
pub const CARD_ROT: f32 = -2.5;
/// Width available to the reveal headline.
pub const HEADLINE_BOX: f32 = 912.0;

const INK: &str = "#0b0b0b";
const LIME: &str = "#d4ff3a";
const CREAM: &str = "#f3f1ec";
/// Intro blocks roll by their own height (two 85 px lines).
const ROLL: f32 = 170.0;
/// The #1 card: (x, y, w, h) before rotation about its centre.
const CARD: (f32, f32, f32, f32) = (88.0, 684.0, 912.0, 332.0);
const CARD_AT: f32 = 7.06;
const ROWS_AT: f32 = 7.2;
const ROW_STAGGER: f32 = 0.1;
const ROW0: f32 = 1180.0;
const ROW_PITCH: f32 = 130.0;
const PCT_DUR: f32 = 1.0;

/// Whole-number percentage, rounding half up.
pub fn whole_pct(pct: f32) -> u32 {
    (pct.max(0.0) + 0.5).floor() as u32
}

/// The reveal headline as two lines, counting the languages in words.
pub fn headline(n: usize) -> [&'static str; 2] {
    match n {
        0 => ["No public", "code yet."],
        1 => ["This one", "spoke back."],
        2 => ["These two", "spoke back."],
        3 => ["These three", "spoke back."],
        4 => ["These four", "spoke back."],
        _ => ["These five", "spoke back."],
    }
}

/// `{pct}%` counting up from `start`.
fn pct_text(l: &Lang, t: f32, start: f32) -> String {
    format!("{}%", count_frac(whole_pct(l.pct), ease_out_expo(prog(t, start, PCT_DUR))))
}

fn card(l: &Lang, t: f32) -> String {
    let p = ease_out_back(prog(t, CARD_AT, 0.3)).max(0.0);
    if p <= 0.0 {
        return String::new();
    }
    let (x, y, w, h) = CARD;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let mut body = svg::rect(x, y, w, h, 40.0, INK);
    let one = style(Family::Display, 900, 125.0, 160.0, Anchor::Start, LIME, 0.0);
    body += &svg::text(x + 64.0, y + 184.0, &one, "1");
    let size = fonts::fit(&l.name, Family::Display, NAME_WEIGHT, NAME_STRETCH, CARD_NAME_SIZE, CARD_NAME_BOX);
    let ns = style(Family::Display, NAME_WEIGHT, NAME_STRETCH, size, Anchor::Start, CREAM, 0.0);
    body += &svg::text(x + 64.0, y + 290.0, &ns, &l.name);
    let ps = style(Family::Mono, 700, 100.0, 30.0, Anchor::End, LIME, 3.0);
    body += &svg::text(x + w - 56.0, y + 70.0, &ps, &format!("{} OF CODE", pct_text(l, t, CARD_AT - 0.1)));
    // flips up from its bottom edge
    let by = y + h;
    let flip = svg::group(&format!("translate({cx} {by}) scale(1 {p}) translate({} {})", -cx, -by), 1.0, &body);
    svg::group(&format!("rotate({CARD_ROT} {cx} {cy})"), 1.0, &flip)
}

fn rows(langs: &[Lang], t: f32) -> String {
    let rank = style(Family::Display, 900, 125.0, 84.0, Anchor::Start, INK, 0.0);
    let ps = style(Family::Mono, 700, 100.0, 30.0, Anchor::End, INK, 0.0);
    let mut out = String::new();
    for (k, l) in langs.iter().enumerate().skip(1) {
        let at = ROWS_AT + (k - 1) as f32 * ROW_STAGGER;
        let p = ease_out_cubic(prog(t, at, 0.4));
        if p <= 0.0 {
            continue;
        }
        let y = ROW0 + (k - 1) as f32 * ROW_PITCH;
        let size = fonts::fit(&l.name, Family::Display, ROW_NAME_WEIGHT, ROW_NAME_STRETCH, ROW_NAME_SIZE, ROW_NAME_BOX);
        let ns = style(Family::Display, ROW_NAME_WEIGHT, ROW_NAME_STRETCH, size, Anchor::Start, INK, 0.0);
        let mut row = svg::text(86.0, y, &rank, &(k + 1).to_string())
            + &svg::text(240.0, y, &ns, &l.name)
            + &svg::text(1000.0, y, &ps, &pct_text(l, t, at));
        if k + 1 < langs.len() {
            row += &svg::rect(86.0, y + 44.0, 914.0, 3.0, 0.0, INK);
        }
        out += &svg::group(&format!("translate({} 0)", (1.0 - p) * 100.0), p, &row);
    }
    out
}

pub fn render(s: &Stats, t: f32) -> String {
    let mut out = String::new();
    out += &shadow_tile(s, Slide::Languages, t, 0.8);

    let p = ease_out_cubic(prog(t, 0.8, 0.4));
    let ls = style(Family::Mono, 700, 100.0, 26.0, Anchor::Start, INK, 6.4);
    out += &svg::group("", p, &svg::text(84.0, 362.0, &ls, "TOP LANGUAGES"));

    let body = style(Family::Display, 700, 108.0, 70.0, Anchor::Start, INK, 0.0);
    let lines = |ls: &[&str]| -> String { ls.iter().enumerate().map(|(i, l)| svg::text(84.0, 472.0 + i as f32 * 85.0, &body, l)).collect() };
    let mut rolled = String::new();
    for (start, end, ls) in [
        (0.8, 2.9, &["You speak many", "languages..."][..]),
        (2.9, 4.9, &["But a few resonated", "deeply."][..]),
        (4.9, 6.9, &["Your top tools of choice."][..]),
    ] {
        rolled += &swap_line(t, start, end, 0.2, ROLL, &lines(ls));
    }
    out += &clip_lines("languages-lines", &rolled);

    let langs = &s.languages[..s.languages.len().min(5)];
    if let Some(top) = langs.first() {
        out += &card(top, t);
        out += &rows(langs, t);
    }

    let p = ease_out_cubic(prog(t, 7.5, 0.4));
    if p > 0.0 {
        let [a, b] = headline(langs.len());
        let wide = |l: &str| fonts::fit(l, Family::Display, 900, 125.0, 101.0, HEADLINE_BOX);
        let hs = style(Family::Display, 900, 125.0, wide(a).min(wide(b)), Anchor::Start, INK, 0.0);
        out += &rise(p, 24.0, svg::text(84.0, 492.0, &hs, a) + &svg::text(84.0, 596.0, &hs, b));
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
    fn languages_parses_at_beats() {
        let s = sample();
        for t in [0.0, 0.8, 1.0, 3.0, 5.0, 6.95, 7.1, 7.25, 7.45, 7.8, 8.3, 12.6] {
            parse(&render(&s, t));
        }
    }

    #[test]
    fn languages_shows_value() {
        let s = sample();
        let doc = render(&s, 12.6);
        assert!(doc.contains("TOP LANGUAGES"));
        assert!(doc.contains(">TypeScript<"));
        assert!(doc.contains(">55% OF CODE<"));
        assert!(doc.contains(">These five<") && doc.contains(">spoke back.<"));
        for (rank, name, pct) in [("2", "Rust", "30%"), ("3", "C++", "5%"), ("4", "Go", "5%"), ("5", "Swift", "5%")] {
            assert!(doc.contains(&format!(">{rank}<")) && doc.contains(&format!(">{name}<")) && doc.contains(&format!(">{pct}<")), "{name}");
        }
        assert!(doc.contains(">1<"));
        assert!(doc.contains(&format!("rotate({CARD_ROT}")));
        // dividers between rows 2..5 (none under the last)
        assert_eq!(doc.matches("height=\"3\"").count(), 3);
    }

    #[test]
    fn languages_headline_counts_in_words() {
        assert_eq!(headline(5), ["These five", "spoke back."]);
        assert_eq!(headline(4), ["These four", "spoke back."]);
        assert_eq!(headline(3), ["These three", "spoke back."]);
        assert_eq!(headline(2), ["These two", "spoke back."]);
        assert_eq!(headline(1), ["This one", "spoke back."]);
        assert_eq!(headline(0), ["No public", "code yet."]);
    }

    #[test]
    fn languages_whole_percent_rounds_half_up() {
        assert_eq!(whole_pct(55.0), 55);
        assert_eq!(whole_pct(4.5), 5);
        assert_eq!(whole_pct(30.49), 30);
        assert_eq!(whole_pct(0.0), 0);
        assert_eq!(whole_pct(100.0), 100);
    }

    #[test]
    fn languages_reveal_staggers_and_counts() {
        let s = sample();
        // card and percentages count up; rows arrive in rank order
        let early = render(&s, 7.2);
        assert!(early.contains(">TypeScript<") && !early.contains(">55% OF CODE<"));
        assert!(!render(&s, 6.8).contains(">TypeScript<"));
        let d = render(&s, 7.5);
        assert!(d.contains(">Rust<") && !d.contains(">Swift<"));
        assert!(!render(&s, 7.2).contains(">These five<"));
    }

    #[test]
    fn languages_lines_cross_fade() {
        let s = sample();
        assert!(render(&s, 2.0).contains(">You speak many<"));
        assert!(render(&s, 4.0).contains(">But a few resonated<"));
        assert!(render(&s, 6.0).contains(">Your top tools of choice.<"));
        assert!(!render(&s, 12.6).contains(">Your top tools of choice.<"));
        let lines = ["You speak many", "But a few resonated", "Your top tools of choice."];
        let mut t: f32 = 1.0;
        while t <= 6.7 {
            let doc = render(&s, t);
            let o: f32 = lines.iter().map(|w| line_opacity(&doc, w)).sum();
            assert!(o > 0.99, "blank at {t}: {o}");
            t += 0.01;
        }
    }

    #[test]
    fn languages_corner_tile_at_rest() {
        let s = sample();
        let doc = render(&s, 12.6);
        let (x, y, w, h, rot, col) = crate::scene::corner_tile(crate::timeline::Slide::Languages);
        assert!(doc.contains(&format!("translate({} {}) rotate({rot}) scale(1)", x + w / 2.0, y + h / 2.0)));
        assert!(doc.contains(col));
    }

    #[test]
    fn languages_extreme_fits() {
        let mut x = Stats::load("fixtures/extreme.json").unwrap();
        x.avatar.clear();
        let doc = render(&x, 12.6);
        assert!(doc.contains(">Common Workflow Language<") && doc.contains(">80% OF CODE<"));
        assert!(doc.contains(">These two<") && doc.contains(">Jupyter Notebook<") && doc.contains(">20%<"));
        assert_eq!(doc.matches("height=\"3\"").count(), 0);
        parse(&doc);
        let n = "Common Workflow Language";
        let size = fonts::fit(n, Family::Display, NAME_WEIGHT, NAME_STRETCH, CARD_NAME_SIZE, CARD_NAME_BOX);
        assert!(size < CARD_NAME_SIZE);
        assert!(fonts::measure(n, Family::Display, NAME_WEIGHT, NAME_STRETCH, size) <= CARD_NAME_BOX + 0.5);
        let size = fonts::fit(n, Family::Display, ROW_NAME_WEIGHT, ROW_NAME_STRETCH, ROW_NAME_SIZE, ROW_NAME_BOX);
        assert!(fonts::measure(n, Family::Display, ROW_NAME_WEIGHT, ROW_NAME_STRETCH, size) <= ROW_NAME_BOX + 0.5);
    }

    #[test]
    fn languages_empty_has_no_card() {
        let e = Stats::load("fixtures/empty.json").unwrap();
        let doc = render(&e, 12.6);
        assert!(doc.contains(">No public<") && doc.contains(">code yet.<"));
        assert!(!doc.contains("OF CODE"));
        assert!(!doc.contains(&format!("rotate({CARD_ROT}")));
        parse(&doc);
    }

    #[test]
    fn languages_single_language() {
        let mut s = sample();
        s.languages.truncate(1);
        s.languages[0].pct = 100.0;
        let doc = render(&s, 12.6);
        assert!(doc.contains(">This one<") && doc.contains(">100% OF CODE<"));
        assert!(!doc.contains(">Rust<"));
        parse(&doc);
    }
}
