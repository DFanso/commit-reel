//! Intro slide: tilted avatar, "Hey, {name}.", three body lines, blue tile, handle/edition.
// beats (reference offset from slide start 7.7 s; ours start content at local 0.8 s after
// the transition window):
//   0.8 s  avatar pops in, rotating to -6 deg (ref ~1.0 s)
//   1.5 s  "Hey," / "{name}." slides up (ref ~1.5 s)
//   2.0 s  "You pushed a lot of / code this year." (ref ~2.0 s)
//   2.7 s  "Let's rewind it." + blue tile slides in (ref ~2.7 s)
//   0.8 s  handle and edition fade in with the avatar
//   3.5 s  at rest until 5.9 s


use crate::anim::{ease_out_back, ease_out_cubic, lerp, prog};
use crate::fonts::{self, Family};
use crate::scene::corner_tile;
use crate::stats::Stats;
use crate::svg::{self, Anchor, TextStyle};
use crate::timeline::Slide;

/// Width available to the "Hey," / "{name}." headline.
pub const NAME_BOX: f32 = 900.0;

fn style(fam: Family, weight: u16, stretch: f32, size: f32, anchor: Anchor, fill: &str, ls: f32) -> TextStyle {
    TextStyle { family: fam, weight, stretch, size, fill: fill.into(), anchor, letter_spacing: ls, stroke: None }
}

fn rise(t: f32, start: f32, body: String) -> String {
    let p = ease_out_cubic(prog(t, start, 0.5));
    crate::slides::rise(p, 40.0, body)
}

fn avatar(s: &Stats) -> String {
    const SZ: f32 = 440.0;
    const B: f32 = 12.0;
    let (x, y) = (80.0, 245.0);
    // a glass frame with a soft glow around the avatar
    let border = crate::theme::glass_tile(x - B, y - B, SZ + 2.0 * B, SZ + 2.0 * B, 60.0, crate::theme::LILAC);
    let inner = if s.avatar.is_empty() {
        svg::rect(x, y, SZ, SZ, 48.0, crate::theme::INDIGO)
    } else {
        format!(
            "<clipPath id=\"av\"><rect x=\"{x}\" y=\"{y}\" width=\"{SZ}\" height=\"{SZ}\" rx=\"48\"/></clipPath>\
             <image href=\"{}\" x=\"{x}\" y=\"{y}\" width=\"{SZ}\" height=\"{SZ}\" \
             preserveAspectRatio=\"xMidYMid slice\" clip-path=\"url(#av)\"/>",
            svg::image_uri(&s.avatar)
        )
    };
    format!("{border}{inner}")
}

pub fn render(s: &Stats, t: f32) -> String {
    let mut out = String::new();

    // avatar
    let p = prog(t, 0.8, 0.6);
    let sc = ease_out_back(p).max(0.0);
    let rot = lerp(-24.0, -6.0, ease_out_cubic(p));
    let (cx, cy) = (300.0, 465.0);
    out += &svg::group(
        &format!("translate({cx} {cy}) rotate({rot}) scale({sc}) translate({} {})", -cx, -cy),
        p.min(1.0),
        &avatar(s),
    );

    // headline
    let name = format!("{}.", s.display_name);
    let size = fonts::fit("Hey,", Family::Display, 900, 100.0, 190.0, NAME_BOX)
        .min(fonts::fit(&name, Family::Display, 900, 100.0, 190.0, NAME_BOX));
    let hs = style(Family::Display, 900, 100.0, size, Anchor::Start, crate::theme::AURORA_TEXT, 0.0);
    out += &rise(t, 1.5, svg::text(78.0, 923.0, &hs, "Hey,") + &svg::text(78.0, 923.0 + size * 0.88, &hs, &name));

    // body
    let bs = style(Family::Body, 650, 100.0, 76.0, Anchor::Start, crate::theme::TEXT, 0.0);
    out += &rise(
        t,
        2.0,
        svg::text(78.0, 1235.0, &bs, "You pushed a lot of") + &svg::text(78.0, 1319.0, &bs, "code this year."),
    );
    out += &rise(t, 2.7, svg::text(78.0, 1403.0, &bs, "Let's rewind it."));

    // blue tile slides in from bottom-right
    let (x, y, w, h, rot, col) = corner_tile(Slide::Intro);
    let p = ease_out_cubic(prog(t, 2.7, 0.6));
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    out += &svg::group(
        &format!("translate({} {}) rotate({rot} {cx} {cy})", lerp(520.0, 0.0, p), lerp(620.0, 0.0, p)),
        1.0,
        &crate::theme::glass_tile(x, y, w, h, 64.0, col),
    );

    // handle + edition
    let p = ease_out_cubic(prog(t, 0.8, 0.5));
    let handle = format!("@{}", s.login);
    let hls = 2.4;
    let hsize = fonts::fit(&handle, Family::Mono, 700, 100.0, 32.0, 560.0 - hls * handle.chars().count() as f32);
    let ms = style(Family::Mono, 700, 100.0, hsize, Anchor::Start, crate::theme::TEXT, hls);
    let ed = style(Family::Mono, 600, 100.0, 26.0, Anchor::Start, crate::theme::TEXT, 6.0);
    out += &svg::group(
        "",
        p,
        &(svg::text(84.0, 1733.0, &ms, &handle)
            + &svg::group("", 0.6, &svg::text(84.0, 1789.0, &ed, &format!("{} EDITION", s.year)))),
    );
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
    fn intro_parses_at_beats() {
        let s = sample();
        for t in [0.0, 0.8, 1.5, 2.0, 2.7, 6.0] {
            let doc = svg::doc(&render(&s, t));
            usvg::Tree::from_str(&doc, &usvg::Options { fontdb: fonts::db().clone(), ..Default::default() }).unwrap();
        }
    }

    #[test]
    fn intro_shows_value() {
        let mut s = sample();
        s.display_name = "A <b> & Co".into();
        let doc = render(&s, 6.0);
        assert!(doc.contains(">Hey,<"));
        assert!(doc.contains(&svg::esc("A <b> & Co.")));
        assert!(doc.contains(&format!("@{}", s.login)) && doc.contains("EDITION"));
    }

    #[test]
    fn intro_tile_hidden_before_beat() {
        let s = sample();
        let (x, y, w, h, ..) = corner_tile(Slide::Intro);
        let _ = (w, h);
        let doc = render(&s, 2.5);
        // translate offset must push the tile fully off the 1080x1920 frame
        let tr = doc.rsplit("translate(").next().unwrap();
        let mut it = tr.split([' ', ')']).take(2).map(|v| v.parse::<f32>().unwrap());
        let (dx, dy) = (it.next().unwrap(), it.next().unwrap());
        assert!(x + dx >= 1080.0 || y + dy >= 1920.0);
    }

    #[test]
    fn intro_long_name_and_login_fit() {
        let mut s = Stats::load("fixtures/extreme.json").unwrap();
        s.avatar.clear();
        let name = format!("{}.", s.display_name);
        let size = fonts::fit(&name, Family::Display, 900, 100.0, 190.0, NAME_BOX);
        assert!(fonts::measure(&name, Family::Display, 900, 100.0, size) <= NAME_BOX + 0.5);
        let doc = svg::doc(&render(&s, 6.0));
        usvg::Tree::from_str(&doc, &usvg::Options { fontdb: fonts::db().clone(), ..Default::default() }).unwrap();
    }

    #[test]
    fn intro_empty_avatar_no_panic() {
        let mut s = sample();
        s.avatar.clear();
        let doc = svg::doc(&render(&s, 6.0));
        assert!(!doc.contains("<image"));
        usvg::Tree::from_str(&doc, &usvg::Options { fontdb: fonts::db().clone(), ..Default::default() }).unwrap();
    }

    /// GitHub serves JPEG avatars: they must render, not only PNGs.
    #[test]
    fn jpeg_avatar_renders() {
        let mut s = sample();
        s.avatar = std::fs::read("fixtures/avatar.jpg").unwrap(); // solid red
        let pm = crate::render::rasterize(&svg::doc(&render(&s, 6.0))).unwrap();
        let p = pm.pixel(80 + 220, 245 + 220).unwrap();
        assert!(p.red() > 200 && p.green() < 60 && p.blue() < 60, "{p:?}");
    }
}
