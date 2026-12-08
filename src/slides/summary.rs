//! Summary slide: the Bento card, scaled to the frame width, rising in, then confetti.
// beats (reference offsets from slide start 99.6 s; transition occupies our first 0.6 s):
//   0.87 s the whole card (every value already final) fades in over 0.15 s while rising
//          200 px into place, exponential ease over 0.5 s
//          (ref offsets 152 / 76 / 45 / 25 / 15 / 10 / 5 px at 0.92 / 0.96 / 1.0 / 1.04 /
//          1.08 / 1.12 / 1.16 s; no stagger, no count-ups, no grid sweep)
//   1.54 s confetti drops from above the top edge, starts staggered over 0.45 s, each piece
//          speeding up to its own fall speed (front at ~250 px by 1.8 s, ~1050 px by 2.1 s,
//          past the bottom by 2.6 s); the last pieces leave the bottom by ~3.6 s
//   3.6 s  at rest until 10.4 s (the `--still` frame)
//
// The card is laid out in reference units (the 292 x 522 card of bento-summary.png, footer
// moved up so the card is 510 tall) and
// drawn scaled by `K` so it is 960 px wide with 60 px margins, below the chrome.


use crate::anim::{ease_out_cubic, ease_out_expo, prog};
use crate::fonts::{self, Family};
use crate::slides::style;
use crate::stats::Stats;
use crate::svg::{self, Anchor};

/// Card units -> output px (the reference card is 292 units wide, drawn 960 px wide).
pub const K: f32 = 960.0 / 292.0;
pub const CARD_W: f32 = 292.0;
pub const CARD_H: f32 = 510.0;
/// Left edge and resting top edge of the card in px: centred in the band below the chrome
/// (the chrome label ends at y 138; the card is 1677 px tall).
pub const CARD_X: f32 = 60.0;
pub const CARD_Y: f32 = 196.0;
/// Widths (card units) available to fitted text.
pub const TITLE_BOX: f32 = 186.0;
/// Width shared by the `@login` and the contribs pill.
pub const HEADER_BOX: f32 = 186.0;
pub const COMMITS_BOX: f32 = 131.0;
pub const STREAK_BOX: f32 = 91.0;
pub const MONTH_BOX: f32 = 73.0;
pub const DAY_BOX: f32 = 61.0;
pub const STARS_BOX: f32 = 61.0;
pub const TOP_LANG_BOX: f32 = 190.0;
pub const TIER_BOX: f32 = 150.0;
pub const FOOTER_BOX: f32 = 270.0;
pub const LOGIN_SIZE: f32 = 10.0;
/// Smallest header login size (card units, ~23 px) before it is cut short instead.
pub const LOGIN_MIN: f32 = 7.0;
pub const TOP_LANG_SIZE: f32 = 12.5;
pub const DISPLAY_WEIGHT: u16 = 900;
pub const DISPLAY_STRETCH: f32 = 125.0;
/// Card entrance (local s).
pub const ENTER: f32 = 0.87;
const RISE: f32 = 200.0;
const RISE_DUR: f32 = 0.5;
const FADE_DUR: f32 = 0.15;
const CONFETTI_AT: f32 = 1.54;

/// Text and marks on the glass tiles.
const INK: &str = crate::theme::TEXT;
const CREAM: &str = crate::theme::TEXT;
const LIME: &str = crate::theme::CYAN;
const GREEN: &str = crate::theme::AQUA;
const PINK: &str = crate::theme::MAGENTA;
const LAVENDER: &str = crate::theme::VIOLET;
const ORANGE: &str = crate::theme::FLARE;
const BLUE: &str = crate::theme::INDIGO;
const OUTLINE: &str = crate::theme::LILAC;
const SPARKLE: &str = crate::theme::GOLD;
/// The card itself: dark glass that lets the nebula show through.
const CARD_FILL: &str = "#0b0920";
/// The language bar's track, also drawn between segments so dark colours (C `#555555`) stay apart.
const BAR_BG: &str = "#1c1840";
/// Gap between language segments, in card units (about 1.6 px on screen).
const BAR_GAP: f32 = 0.5;
/// Contribution levels 0-4 as a deep-space ramp: indigo up through violet and cyan to aqua.
const GRID: [&str; 5] = ["#1a1640", "#3a2a8f", "#6a4bff", "#43b8ff", "#5effc8"];
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const DASH: &str = "\u{2014}";
const PILL_SIZE: f32 = 8.6;
const LABEL_SIZE: f32 = 8.6;
pub const LEGEND_SIZE: f32 = 8.1;
pub const LEGEND_MIN: f32 = 6.0;
pub const LEGEND_Y: f32 = 357.7;
pub const LEGEND_PITCH: f32 = 14.7;
pub const LEGEND_X: f32 = 12.7;
pub const LEGEND_RIGHT: f32 = 279.3;
pub const POWER_TOP: f32 = 387.1;
/// Footer baseline: ~11 units closer to the grid than the reference's branding line, so the
/// card leaves a ~47 px bottom margin.
pub const FOOTER_Y: f32 = 496.0;

fn display(size: f32, anchor: Anchor, fill: &str) -> svg::TextStyle {
    style(Family::Display, DISPLAY_WEIGHT, DISPLAY_STRETCH, size, anchor, fill, 0.0)
}

/// `text` in the wide display face at up to `max` units, fitted to `bx`.
fn big(x: f32, y: f32, text: &str, max: f32, bx: f32, anchor: Anchor, fill: &str) -> String {
    let size = fonts::fit(text, Family::Display, DISPLAY_WEIGHT, DISPLAY_STRETCH, max, bx);
    svg::text(x, y, &display(size, anchor, fill), text)
}

fn label(x: f32, y: f32, text: &str, fill: &str) -> String {
    svg::text(x, y, &style(Family::Mono, 600, 100.0, LABEL_SIZE, Anchor::Start, fill, 0.3), text)
}

/// A small glass tile tinted `fill`: translucent body, depth, sheen and a lit rim.
fn tile(x: f32, y: f32, w: f32, h: f32, fill: &str) -> String {
    let shape = |f: &str, extra: &str| format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"10\" fill=\"{f}\"{extra}/>");
    format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"13\" fill=\"{fill}\" fill-opacity=\"0.14\"/>", x - 3.0, y - 3.0, w + 6.0, h + 6.0)
        + &shape(fill, " fill-opacity=\"0.5\"")
        + &shape("url(#glass-depth)", "")
        + &shape("url(#glass-sheen)", "")
        + &shape("none", " stroke=\"#ffffff\" stroke-opacity=\"0.5\" stroke-width=\"0.8\"")
}

fn pill_text(s: &Stats) -> String {
    format!("{} contribs", crate::anim::count_frac(s.commits, 1.0))
}

fn pill_w(s: &Stats) -> f32 {
    fonts::measure(&pill_text(s), Family::Mono, 600, 100.0, PILL_SIZE) + 12.0
}

/// Width (card units) the `@login` may use: the header row minus the pill and its gap.
pub fn login_box(s: &Stats) -> f32 {
    HEADER_BOX - pill_w(s) - 8.0
}

/// The header's `@login` and its size: fitted to `login_box`, but never below `LOGIN_MIN`;
/// a login too long even then is cut short with an ellipsis (the footer shows it in full).
pub fn header_login(s: &Stats) -> (String, f32) {
    let login = format!("@{}", s.login);
    let bx = login_box(s);
    let size = fonts::fit(&login, Family::Mono, 500, 100.0, LOGIN_SIZE, bx);
    if size >= LOGIN_MIN {
        return (login, size);
    }
    let mut chars: Vec<char> = login.chars().collect();
    loop {
        let cut: String = chars.iter().collect::<String>() + "\u{2026}";
        if chars.len() <= 2 || fonts::measure(&cut, Family::Mono, 500, 100.0, LOGIN_MIN) <= bx {
            return (cut, LOGIN_MIN);
        }
        chars.pop();
    }
}

fn header(s: &Stats) -> String {
    let mut out = String::new();
    let (x, y, sz) = (11.0, 11.0, 72.0);
    out += &if s.avatar.is_empty() {
        svg::rect(x, y, sz, sz, 9.0, crate::theme::INDIGO)
    } else {
        format!(
            "<clipPath id=\"sum-av\"><rect x=\"{x}\" y=\"{y}\" width=\"{sz}\" height=\"{sz}\" rx=\"9\"/></clipPath>\
             <image href=\"{}\" x=\"{x}\" y=\"{y}\" width=\"{sz}\" height=\"{sz}\" \
             preserveAspectRatio=\"xMidYMid slice\" clip-path=\"url(#sum-av)\"/>",
            svg::image_uri(&s.avatar)
        )
    };
    out += &big(94.3, 45.3, &format!("My {}", s.year), 27.0, TITLE_BOX, Anchor::Start, CREAM);
    let (login, size) = header_login(s);
    out += &svg::text(94.3, 65.3, &style(Family::Mono, 500, 100.0, size, Anchor::Start, CREAM, 0.0), &login);
    let px = 94.3 + fonts::measure(&login, Family::Mono, 500, 100.0, size) + 8.0;
    let w = pill_w(s);
    out += &svg::rect(px, 54.3, w, 16.0, 8.0, CREAM);
    let ps = style(Family::Mono, 600, 100.0, PILL_SIZE, Anchor::Middle, crate::theme::VOID, 0.0);
    out += &svg::text(px + w / 2.0, 65.3, &ps, &pill_text(s));
    out
}

fn commits_tile(s: &Stats) -> String {
    let (x, y, w, h) = (11.0, 90.3, 151.7, 121.7);
    let mut out = tile(x, y, w, h, LIME);
    out += &label(x + 10.3, 107.7, "COMMITS", INK);
    out += &big(x + 10.3, 154.3, &crate::anim::count_frac(s.commits, 1.0), 31.0, COMMITS_BOX, Anchor::Start, INK);
    // 12 mini bars scaled to the peak month; the peak bar solid black
    let peak = s.months.iter().copied().max().unwrap_or(0);
    let peak_i = s.peak_month.as_ref().map(|p| p.index);
    for (i, m) in s.months.iter().enumerate() {
        let bh = if peak == 0 { 2.5 } else { (26.7 * *m as f32 / peak as f32).max(2.5) };
        let o = if Some(i) == peak_i { 1.0 } else { 0.35 };
        out += &format!(
            "<rect class=\"bar\" fill=\"{INK}\" opacity=\"{o}\" x=\"{}\" y=\"{}\" width=\"8.7\" height=\"{bh}\" rx=\"1.5\"/>",
            x + 10.3 + i as f32 * 11.0,
            202.0 - bh
        );
    }
    out
}

fn streak_tile(s: &Stats) -> String {
    let (x, y, w, h) = (170.3, 90.3, 111.3, 121.7);
    let mut out = tile(x, y, w, h, PINK);
    out += &label(x + 10.4, 107.7, "STREAK", INK);
    out += &big(x + 10.4, 159.3, &crate::anim::count_frac(s.streak.days, 1.0), 40.0, STREAK_BOX, Anchor::Start, INK);
    out += &svg::text(x + 10.4, 173.7, &style(Family::Display, 700, 100.0, 12.0, Anchor::Start, INK, 0.0), "days in a row");
    // seven squares: solid for each streak day up to a week, faint after that
    for i in 0..7u32 {
        let o = if i < s.streak.days { 1.0 } else { 0.25 };
        out += &format!(
            "<rect class=\"sq\" fill=\"{INK}\" opacity=\"{o}\" x=\"{}\" y=\"193\" width=\"9.7\" height=\"9.7\" rx=\"2.5\"/>",
            x + 10.4 + i as f32 * 11.0
        );
    }
    out
}

fn row2(s: &Stats) -> String {
    let (y, h) = (219.3, 81.7);
    let mut out = tile(11.0, y, 93.3, h, LAVENDER);
    out += &label(21.3, 236.3, "BEST MONTH", INK);
    let month = s.peak_month.as_ref().map_or(DASH, |p| crate::slides::month::NAMES[p.index]);
    out += &big(21.3, 288.0, month, 17.3, MONTH_BOX, Anchor::Start, INK);

    out += &tile(111.7, y, 81.0, h, ORANGE);
    out += &label(122.0, 236.3, "BEST DAY", INK);
    let day = s.best_weekday.map_or(DASH, |(d, _)| DAYS[d]);
    out += &big(122.0, 287.0, day, 20.5, DAY_BOX, Anchor::Start, INK);

    out += &tile(200.0, y, 81.7, h, BLUE);
    out += &label(210.3, 236.3, "STARS", CREAM);
    out += &svg::sparkle(263.7, 237.0, 11.0, SPARKLE);
    out += &big(210.3, 287.5, &crate::anim::count_frac(s.stars, 1.0), 24.8, STARS_BOX, Anchor::Start, CREAM);
    out
}

fn languages(s: &Stats) -> String {
    let langs = &s.languages[..s.languages.len().min(5)];
    let mut out = label(12.7, 322.3, "LANGUAGES", CREAM);
    let top = langs.first().map_or(DASH, |l| l.name.as_str());
    out += &big(279.3, 323.3, top, TOP_LANG_SIZE, TOP_LANG_BOX, Anchor::End, CREAM);

    let (bx, by, bw, bh) = (12.7, 331.7, 266.6, 12.0);
    let total: f32 = langs.iter().map(|l| l.pct.max(0.0)).sum();
    let mut segs = svg::rect(bx, by, bw, bh, 0.0, BAR_BG);
    let mut x = bx;
    if total > 0.0 {
        // each segment in its GitHub (linguist) colour, then a track-coloured gap at each boundary
        let mut cuts = Vec::new();
        for (i, l) in langs.iter().enumerate() {
            let w = bw * l.pct.max(0.0) / total;
            segs += &format!("<rect class=\"seg\" x=\"{x}\" y=\"{by}\" width=\"{w}\" height=\"{bh}\" fill=\"{}\"/>", l.fill());
            x += w;
            if i + 1 < langs.len() && w > 0.0 {
                cuts.push(x);
            }
        }
        for c in cuts {
            segs += &format!(
                "<rect class=\"gap\" x=\"{}\" y=\"{by}\" width=\"{BAR_GAP}\" height=\"{bh}\" fill=\"{BAR_BG}\"/>",
                c - BAR_GAP / 2.0
            );
        }
    }
    out += &format!(
        "<clipPath id=\"sum-bar\"><rect x=\"{bx}\" y=\"{by}\" width=\"{bw}\" height=\"{bh}\" rx=\"4\"/></clipPath><g clip-path=\"url(#sum-bar)\">{segs}</g>"
    );

    // legend: dot + "{name} {pct}%", wrapping at the bar's right edge, two rows at most
    let (size, items) = legend_layout(langs);
    let ls = style(Family::Mono, 500, 100.0, size, Anchor::Start, CREAM, 0.0);
    let dot = 6.7 * size / LEGEND_SIZE;
    for (l, (x, y, txt)) in langs.iter().zip(&items) {
        out += &svg::rect(*x, y - 0.5 - dot, dot, dot, 1.6, l.fill());
        out += &svg::text(x + 10.0, *y, &ls, txt);
    }
    out
}

/// Lays out the legend items at `size`, wrapping at `LEGEND_RIGHT`: `(x, baseline, text)`
/// per item, plus whether every item fitted within two rows.
fn legend_at(langs: &[crate::stats::Lang], size: f32) -> (Vec<(f32, f32, String)>, bool) {
    let mut items = Vec::new();
    let (mut x, mut y) = (LEGEND_X, LEGEND_Y);
    for l in &langs[..langs.len().min(5)] {
        let pct = crate::slides::languages::whole_pct(l.pct);
        let mut txt = format!("{} {pct}%", l.name);
        let w = |t: &str| 10.0 + fonts::measure(t, Family::Mono, 500, 100.0, size);
        if x > LEGEND_X && x + w(&txt) > LEGEND_RIGHT {
            x = LEGEND_X;
            y += LEGEND_PITCH;
        }
        if y > LEGEND_Y + LEGEND_PITCH + 0.01 {
            return (items, false);
        }
        // a single item wider than the row is cut short
        let mut chars: Vec<char> = l.name.chars().collect();
        while x + w(&txt) > LEGEND_RIGHT && !chars.is_empty() {
            chars.pop();
            txt = format!("{}\u{2026} {pct}%", chars.iter().collect::<String>());
        }
        let iw = w(&txt);
        items.push((x, y, txt));
        x += iw + 8.5;
    }
    (items, true)
}

/// The legend's font size and items: the largest size from `LEGEND_SIZE` down to
/// `LEGEND_MIN` at which every item fits in two rows; at `LEGEND_MIN`, items that would
/// start a third row are dropped (their segments stay in the bar).
pub fn legend_layout(langs: &[crate::stats::Lang]) -> (f32, Vec<(f32, f32, String)>) {
    let mut size = LEGEND_SIZE;
    while size > LEGEND_MIN {
        let (items, all) = legend_at(langs, size);
        if all {
            return (size, items);
        }
        size = (size - 0.1).max(LEGEND_MIN);
    }
    (LEGEND_MIN, legend_at(langs, LEGEND_MIN).0)
}

fn power(s: &Stats) -> String {
    let mut out = format!(
        "<rect x=\"11.5\" y=\"{POWER_TOP}\" width=\"269.8\" height=\"29.9\" rx=\"14.95\" fill=\"none\" stroke=\"{OUTLINE}\" stroke-width=\"0.8\"/>"
    );
    out += &label(22.0, 404.3, "POWER LEVEL", CREAM);
    out += &big(270.0, 405.7, &s.power, 14.0, TIER_BOX, Anchor::End, CREAM);
    out
}

/// Contribution dots by level; cells outside the year (255) stay blank.
fn grid(s: &Stats) -> String {
    let weeks = s.grid.len().max(1) as f32;
    let pitch = (268.3 / weeks).min(5.7);
    let d = pitch * 0.76;
    let mut out = String::new();
    for (w, col) in s.grid.iter().enumerate() {
        for (r, lv) in col.iter().enumerate() {
            if *lv == 255 {
                continue;
            }
            out += &svg::rect(11.0 + w as f32 * pitch, 425.0 + r as f32 * pitch, d, d, d * 0.2, GRID[(*lv).min(4) as usize]);
        }
    }
    out
}

fn card(s: &Stats) -> String {
    let mut out = format!(
        "<rect x=\"0.4\" y=\"0.4\" width=\"{w}\" height=\"{h}\" rx=\"14\" fill=\"{CARD_FILL}\" fill-opacity=\"0.82\"/>         <rect x=\"0.4\" y=\"0.4\" width=\"{w}\" height=\"{h}\" rx=\"14\" fill=\"url(#glass-sheen)\" fill-opacity=\"0.35\"/>         <rect x=\"0.4\" y=\"0.4\" width=\"{w}\" height=\"{h}\" rx=\"14\" fill=\"none\" stroke=\"url(#aurora-bar)\" stroke-opacity=\"0.8\" stroke-width=\"0.9\"/>",
        w = CARD_W - 0.8,
        h = CARD_H - 0.8
    );
    out += &header(s);
    out += &commits_tile(s);
    out += &streak_tile(s);
    out += &row2(s);
    out += &languages(s);
    out += &power(s);
    out += &grid(s);
    let foot = format!("@{} \u{b7} {}", s.login, s.year);
    let size = fonts::fit(&foot, Family::Mono, 500, 100.0, 10.5, FOOTER_BOX);
    out += &svg::text(11.0, FOOTER_Y, &style(Family::Mono, 500, 100.0, size, Anchor::Start, CREAM, 0.0), &foot);
    out
}

/// Deterministic 0..1 noise for confetti piece `i`, draw `k`.
fn noise(i: u32, k: u32) -> f32 {
    let mut h = i.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

/// Confetti shower: pieces drop from just above the top edge with staggered starts, speeding
/// up from rest towards their own fall speed while drifting, spinning and flipping.
fn confetti(t: f32) -> String {
    const N: u32 = 80;
    const COLOURS: [&str; 7] = [LIME, GREEN, PINK, BLUE, crate::theme::LILAC, crate::theme::GOLD, "#ffffff"];
    let mut out = String::new();
    for i in 0..N {
        let r = |k| noise(i, k);
        let tau = t - CONFETTI_AT - r(0) * 0.45;
        if tau <= 0.0 {
            continue;
        }
        let vt = 1300.0 + r(1) * 1700.0;
        let fall = vt * (tau - (1.0 - (-5.0 * tau).exp()) / 5.0);
        let wob = tau * (3.0 + r(2) * 4.0) + r(3) * std::f32::consts::TAU;
        let x = r(4) * 1080.0 + (r(5) - 0.5) * 300.0 * tau + 24.0 * wob.sin();
        let y = -40.0 - r(6) * 80.0 + fall;
        if !(-40.0..=1960.0).contains(&y) || !(-40.0..=1120.0).contains(&x) {
            continue;
        }
        let w = 26.0 + r(7) * 14.0;
        let h = w * (0.6 + r(8) * 0.4);
        let rot = r(9) * 360.0 + (r(10) - 0.5) * 720.0 * tau;
        let c = (tau * (5.0 + r(11) * 6.0) + r(12) * std::f32::consts::TAU).cos();
        let flip = c.signum() * c.abs().max(0.3);
        let col = COLOURS[(r(13) * 7.0) as usize % 7];
        out += &format!(
            "<g transform=\"translate({x} {y}) rotate({rot}) scale(1 {flip})\"><rect class=\"confetti\" x=\"{}\" y=\"{}\" width=\"{w}\" height=\"{h}\" fill=\"{col}\"/></g>",
            -w / 2.0,
            -h / 2.0
        );
    }
    out
}

pub fn render(s: &Stats, t: f32) -> String {
    if t < ENTER {
        return String::new();
    }
    let o = ease_out_cubic(prog(t, ENTER, FADE_DUR));
    let dy = RISE * (1.0 - ease_out_expo(prog(t, ENTER, RISE_DUR)));
    let mut out = svg::group(&format!("translate({CARD_X} {}) scale({K})", CARD_Y + dy), o, &card(s));
    out += &confetti(t);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::{self, Family};
    use crate::svg;
    use resvg::usvg;

    fn load(name: &str) -> Stats {
        let mut s = Stats::load(format!("fixtures/{name}.json")).unwrap();
        if name != "sample" {
            s.avatar.clear();
        }
        s
    }

    fn parse(doc: &str) {
        usvg::Tree::from_str(&svg::doc(doc), &usvg::Options { fontdb: fonts::db().clone(), ..Default::default() }).unwrap();
    }

    #[test]
    fn summary_final_values() {
        let doc = render(&load("sample"), 10.0);
        for v in ["10,717", "73", "July", "Wed", "168", "TypeScript", "Supernova"] {
            assert!(doc.contains(&format!(">{v}<")), "{v}");
        }
        for v in ["My 2026", "@DFanso", "10,717 contribs", "days in a row", "@DFanso \u{b7} 2026", "TypeScript 55%", "Swift 5%"] {
            assert!(doc.contains(&format!(">{v}<")), "{v}");
        }
        for banned in ["git-wrapped", "Creem", "CREEM", "Share", "Save image", "Replay", "Top 0.5%"] {
            assert!(!doc.contains(banned), "{banned}");
        }
        parse(&doc);
    }

    #[test]
    fn summary_parses_at_beats() {
        let s = load("sample");
        for t in [0.0, 0.6, 0.9, 0.95, 1.1, 1.4, 1.6, 2.0, 2.5, 3.0, 4.0, 10.0] {
            parse(&render(&s, t));
        }
    }

    #[test]
    fn summary_card_rises_in() {
        let s = load("sample");
        // nothing before the entrance; then the whole card at once, rising and fading in
        assert!(!render(&s, ENTER - 0.05).contains("10,717"));
        let early = render(&s, ENTER + 0.03);
        assert!(early.contains(">10,717<") && early.contains(">Supernova<"), "values are final from the first frame");
        let ty = |d: &str| -> f32 { d.split("translate(60 ").nth(1).unwrap().split(')').next().unwrap().parse().unwrap() };
        assert!(ty(&early) > ty(&render(&s, ENTER + 0.1)));
        assert!(ty(&render(&s, ENTER + 0.1)) > ty(&render(&s, 10.0)));
        assert!((ty(&render(&s, ENTER + 0.6)) - ty(&render(&s, 10.0))).abs() < 0.5);
    }

    #[test]
    fn summary_confetti_falls_then_clears() {
        let s = load("sample");
        let n = |t: f32| render(&s, t).matches("class=\"confetti\"").count();
        assert_eq!(n(1.4), 0);
        assert!(n(1.8) > 20);
        assert!(n(2.6) > 0);
        assert_eq!(n(6.0), 0);
        assert_eq!(n(10.0), 0);
    }

    #[test]
    fn summary_mini_bars_peak_solid() {
        let doc = render(&load("sample"), 10.0);
        assert_eq!(doc.matches("class=\"bar\"").count(), 12);
        assert_eq!(doc.matches(&format!("class=\"bar\" fill=\"{INK}\" opacity=\"1\"")).count(), 1);
        assert_eq!(doc.matches("class=\"sq\"").count(), 7);
        assert_eq!(doc.matches("class=\"seg\"").count(), 5);
    }

    #[test]
    fn summary_languages_use_github_colours() {
        let doc = render(&load("sample"), 10.0);
        let fills: Vec<&str> = doc
            .split("class=\"seg\"")
            .skip(1)
            .map(|r| r.split("fill=\"").nth(1).unwrap().split('"').next().unwrap())
            .collect();
        assert_eq!(fills, ["#3178c6", "#dea584", "#f34b7d", "#00ADD8", "#F05138"]);
        for c in &fills {
            // the segment and its legend dot
            assert!(doc.matches(&format!("fill=\"{c}\"")).count() >= 2, "{c}");
        }
        for rank in [LIME, PINK, LAVENDER, ORANGE, BLUE] {
            assert!(!fills.contains(&rank), "{rank}");
        }
        assert_eq!(doc.matches("class=\"gap\"").count(), 4, "a separator between each pair");
        parse(&doc);
    }

    #[test]
    fn summary_invalid_language_colour_falls_back() {
        let mut s = load("sample");
        s.languages[0].color = Some("red\"/><script/>".into());
        s.languages[1].color = None;
        s.languages[2].color = Some("#12345".into());
        let doc = render(&s, 10.0);
        assert!(!doc.contains("script") && !doc.contains("#12345\""));
        let fb = format!("fill=\"{}\"", crate::stats::LANG_FALLBACK);
        assert_eq!(doc.matches(&fb).count(), 6, "three segments and three legend dots");
        parse(&doc);
    }

    #[test]
    fn summary_empty_stats() {
        let doc = render(&load("empty"), 10.0);
        assert_eq!(doc.matches(">\u{2014}<").count(), 3, "best month, best day and top language");
        assert!(doc.contains(">0 contribs<") && doc.contains(">Warming Up<"));
        assert_eq!(doc.matches("class=\"seg\"").count(), 0);
        assert_eq!(doc.matches("class=\"bar\" fill=\"#0b0b0b\" opacity=\"1\"").count(), 0);
        parse(&doc);
    }

    #[test]
    fn extreme_text_fits() {
        let s = load("extreme");
        let doc = render(&s, 10.0);
        assert!(doc.contains(">99,999 contribs<") && !doc.contains(">Dec<") && doc.contains(">December<"));
        assert!(doc.contains(">Sun<") && doc.contains(">2,500,000<") && doc.contains(">365<"));
        parse(&doc);
        let (login, size) = header_login(&s);
        assert!(size >= LOGIN_MIN && login.starts_with("@a-very-long") && login.ends_with('\u{2026}'));
        assert!(fonts::measure(&login, Family::Mono, 500, 100.0, size) <= login_box(&s) + 0.01);
        assert!(doc.contains(&format!(">{login}<")));
        assert!(doc.contains(&format!(">@{} \u{b7} 2026<", s.login)), "footer keeps the full login");
        // a short login keeps its full text at the full size
        let (l, size) = header_login(&load("sample"));
        assert_eq!((l.as_str(), size), ("@DFanso", LOGIN_SIZE));
        let top = &s.languages[0].name;
        let size = fonts::fit(top, Family::Display, DISPLAY_WEIGHT, DISPLAY_STRETCH, TOP_LANG_SIZE, TOP_LANG_BOX);
        assert!(fonts::measure(top, Family::Display, DISPLAY_WEIGHT, DISPLAY_STRETCH, size) <= TOP_LANG_BOX + 0.01);
        // earlier slides' name boxes hold the extreme strings too
        let name = format!("{}.", s.display_name);
        let size = fonts::fit(&name, Family::Display, 900, 100.0, 190.0, crate::slides::intro::NAME_BOX);
        assert!(fonts::measure(&name, Family::Display, 900, 100.0, size) <= crate::slides::intro::NAME_BOX + 0.5);
        use crate::slides::languages as l;
        let size = fonts::fit(top, Family::Display, l::NAME_WEIGHT, l::NAME_STRETCH, l::CARD_NAME_SIZE, l::CARD_NAME_BOX);
        assert!(fonts::measure(top, Family::Display, l::NAME_WEIGHT, l::NAME_STRETCH, size) <= l::CARD_NAME_BOX + 0.5);
    }

    fn long_names() -> Stats {
        let mut s = load("sample");
        s.languages = [("Common Workflow Language", 40.0), ("Jupyter Notebook", 20.0), ("Visual Basic .NET", 20.0), ("Dockerfile", 10.0), ("Vim Script", 10.0)]
            .iter()
            .map(|(n, p)| crate::stats::Lang { name: n.to_string(), pct: *p, color: None })
            .collect();
        s
    }

    #[test]
    fn summary_legend_stays_in_two_rows() {
        for s in [long_names(), load("sample"), load("extreme"), load("empty")] {
            let (size, items) = legend_layout(&s.languages);
            assert!((LEGEND_MIN..=LEGEND_SIZE).contains(&size));
            let rows: Vec<f32> = items.iter().map(|it| it.1).collect();
            assert!(rows.iter().all(|y| *y <= LEGEND_Y + LEGEND_PITCH + 0.01), "{rows:?}");
            for (x, _, txt) in &items {
                let w = 10.0 + fonts::measure(txt, Family::Mono, 500, 100.0, size);
                assert!(x + w <= LEGEND_RIGHT + 0.01, "{txt} overflows");
            }
            // the second row's descenders stay clear of the power pill
            const { assert!(LEGEND_Y + LEGEND_PITCH + 3.0 < POWER_TOP) };
        }
        let s = long_names();
        let (size, items) = legend_layout(&s.languages);
        assert_eq!(items.len(), 5, "all five fit by shrinking");
        assert!(size < LEGEND_SIZE);
        let doc = render(&s, 10.0);
        assert!(doc.contains(">Vim Script 10%<"));
        parse(&doc);
        // the sample keeps the reference look: full size, two rows (Swift wraps)
        let (size, items) = legend_layout(&load("sample").languages);
        assert_eq!(size, LEGEND_SIZE);
        assert_eq!(items.iter().filter(|it| it.1 > LEGEND_Y).count(), 1);
    }

    #[test]
    fn summary_grid_uses_level_ramp() {
        let doc = render(&load("empty"), 10.0);
        assert!(doc.contains(&format!("fill=\"{}\"", GRID[0])));
        let doc = render(&load("sample"), 10.0);
        for c in GRID {
            assert!(doc.contains(&format!("fill=\"{c}\"")), "{c}");
        }
    }

    #[test]
    fn summary_card_leaves_bottom_margin() {
        let bottom = CARD_Y + CARD_H * K;
        assert!(bottom <= 1920.0 - 40.0, "bottom at {bottom}");
        const { assert!(CARD_Y >= 150.0, "clear of the chrome") };
        const { assert!(FOOTER_Y + 10.0 < CARD_H) };
    }
}
