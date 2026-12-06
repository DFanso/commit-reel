use crate::anim::{clamp01, ease_in_out_cubic, lerp};
use crate::fonts::Family;
use crate::slides;
use crate::stats::Stats;
use crate::svg::{self, Anchor, TextStyle};
use crate::theme;
use crate::timeline::{self, Slide};

/// Rest pose of the tile each slide shows in its corner: `(x, y, w, h, rotation_deg, colour)`
/// in 1080x1920 space (rotation about the rect centre). The tile is the origin of the
/// transition into the next slide. Slides draw it (plus any shadow) at rest.
pub fn corner_tile(slide: Slide) -> (f32, f32, f32, f32, f32, &'static str) {
    match slide {
        Slide::Year => (525.0, 1245.0, 330.0, 340.0, 5.0, theme::accent(Slide::Intro)),
        Slide::Intro => (660.0, 1380.0, 480.0, 600.0, -6.0, theme::accent(Slide::Streak)),
        Slide::Streak => (744.0, 1560.0, 276.0, 270.0, -6.0, theme::accent(Slide::Commits)),
        Slide::Commits => (-120.0, 1480.0, 540.0, 500.0, -8.0, theme::accent(Slide::Month)),
        // The lavender cube on top of July's 6-square stack (the reference user's peak).
        // `corner_tile_for` moves it to the actual peak column.
        Slide::Month => (546.0, 1144.0, 68.0, 68.0, -5.0, theme::accent(Slide::Day)),
        Slide::Day => (781.0, 1591.0, 222.0, 222.0, -8.0, theme::accent(Slide::Stars)),
        Slide::Stars => (720.0, 1470.0, 420.0, 520.0, -8.0, theme::accent(Slide::Languages)),
        Slide::Languages => (-120.0, 1680.0, 360.0, 300.0, -8.0, theme::accent(Slide::Summary)),
        Slide::Summary => (0.0, 0.0, 0.0, 0.0, 0.0, theme::VOID),
    }
}

/// Rest pose of `slide`'s corner tile for these stats. Only Month depends on the data (its
/// cube rests on the peak month's column); every other slide uses `corner_tile`.
pub fn corner_tile_for(slide: Slide, s: &Stats) -> (f32, f32, f32, f32, f32, &'static str) {
    match slide {
        Slide::Month => slides::month::cube_pose(s),
        _ => corner_tile(slide),
    }
}

fn hex(c: &str) -> [f32; 3] {
    let v = u32::from_str_radix(c.trim_start_matches('#'), 16).unwrap_or(0);
    [(v >> 16 & 255) as f32, (v >> 8 & 255) as f32, (v & 255) as f32]
}

fn mix(a: &str, b: &str, t: f32) -> String {
    let (a, b) = (hex(a), hex(b));
    let c = |i: usize| lerp(a[i], b[i], t).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(0), c(1), c(2))
}

#[cfg(test)]
/// The expanding tile: scales/rotates from `from`'s rest pose (`corner_tile_for`) to cover the frame in `bg(to)`.
pub fn transition(s: &Stats, from: Slide, to: Slide, p: f32) -> String {
    let q = ease_in_out_cubic(clamp01(p));
    let (x, y, w, h, rot, rest) = corner_tile_for(from, s);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (cx, cy) = (lerp(cx, 540.0, q), lerp(cy, 960.0, q));
    let (w, h) = (lerp(w, 1080.0, q), lerp(h, 1920.0, q));
    let rx = lerp(w.min(h) * 0.12, 0.0, q);
    let rot = lerp(rot.clamp(-4.0, 4.0), 0.0, q);
    let colour = mix(rest, slides::bg(to), q);
    svg::group(
        &format!("rotate({rot} {cx} {cy})"),
        1.0,
        &svg::rect(cx - w / 2.0, cy - h / 2.0, w, h, rx, &colour),
    )
}

/// Where people can make their own reel; shown on every slide so a shared video or
/// poster leads back to the site.
pub const SITE: &str = "wrapped.dfanso.dev";

/// Progress segments, the `YEAR IN CODE` label and the site address, drawn in `fg(slide)`.
pub fn chrome(slide: Slide, index: usize, progress: f32) -> String {
    const N: usize = 9;
    const X0: f32 = 51.0;
    const GAP: f32 = 8.0;
    const Y: f32 = 36.0;
    const H: f32 = 6.0;
    let fg = slides::fg(slide);
    let w = (1080.0 - 2.0 * X0 - GAP * (N as f32 - 1.0)) / N as f32;
    let mut out = String::new();
    for i in 0..N {
        let x = X0 + i as f32 * (w + GAP);
        out += &svg::group("", 0.35, &svg::rect(x, Y, w, H, H / 2.0, fg));
        let fill = if i < index {
            1.0
        } else if i == index {
            clamp01(progress)
        } else {
            0.0
        };
        if fill > 0.0 {
            out += &svg::rect(x, Y, w * fill, H, H / 2.0, theme::AURORA_BAR);
        }
    }
    out += &theme::orb(83.0, 121.0, 15.0, theme::VIOLET);
    let st = TextStyle {
        family: Family::Mono,
        weight: 600,
        stretch: 100.0,
        size: 27.0,
        fill: fg.to_string(),
        anchor: Anchor::Start,
        letter_spacing: 5.4,
        stroke: None,
    };
    out += &svg::text(120.0, 130.0, &st, "YEAR IN CODE");
    let site = TextStyle { anchor: Anchor::End, letter_spacing: 1.2, ..st };
    // Right edge lines up with the progress bar's (1080 - X0).
    out += &svg::text(1080.0 - X0, 130.0, &site, SITE);
    out
}

/// How far the chrome has handed over from the previous slide's look to the current one
/// (0..1), as a function of eased transition progress. Only starts once the tile covers
/// the header region, so the chrome never flashes in the wrong colour.
fn chrome_handoff(q: f32) -> f32 {
    clamp01((q - 0.97) / 0.03)
}

/// Full SVG document for the frame at time `t` seconds.
pub fn frame(s: &Stats, t: f32) -> String {
    let (back, over) = layers(s, t);
    svg::doc(&(theme::defs() + &theme::backdrop(back) + &over))
}

/// The frame at `t` as two layers: the slide whose still backdrop (`theme::backdrop`) goes
/// underneath, and the SVG body drawn over it. The video caches the backdrops.
pub fn layers(s: &Stats, t: f32) -> (Slide, String) {
    let st = timeline::at(t);
    let mut body = theme::twinkle(t);
    let back;
    match st.transition {
        Some((prev, p)) => {
            back = prev;
            body += &slides::render(prev, s, prev.duration());
            body += &transition_glass(s, prev, st.slide, p, t);
            let c = chrome_handoff(ease_in_out_cubic(p));
            body += &svg::group("", 1.0 - c, &chrome(prev, st.index - 1, 1.0));
            if c > 0.0 {
                body += &svg::group("", c, &chrome(st.slide, st.index, st.progress));
            }
        }
        None => {
            back = st.slide;
            body += &slides::render(st.slide, s, st.local);
            body += &chrome(st.slide, st.index, st.progress);
        }
    }
    (back, body)
}

/// `layers`' body as a standalone document (transparent where the backdrop shows).
pub fn overlay(s: &Stats, t: f32) -> (Slide, String) {
    let (back, over) = layers(s, t);
    (back, svg::doc(&(theme::defs() + &over)))
}

/// Pose of the expanding tile at progress `p`: `(x, y, w, h, rx, rot, cx, cy, colour)`.
fn tile_pose(s: &Stats, from: Slide, to: Slide, p: f32) -> (f32, f32, f32, f32, f32, f32, f32, f32, String) {
    let q = ease_in_out_cubic(clamp01(p));
    let (x, y, w, h, rot, rest) = corner_tile_for(from, s);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (cx, cy) = (lerp(cx, 540.0, q), lerp(cy, 960.0, q));
    let (w, h) = (lerp(w, 1080.0, q), lerp(h, 1920.0, q));
    let rx = lerp(w.min(h) * 0.12, 0.0, q);
    let rot = lerp(rot.clamp(-4.0, 4.0), 0.0, q);
    (cx - w / 2.0, cy - h / 2.0, w, h, rx, rot, cx, cy, mix(rest, slides::bg(to), q))
}

/// The transition as the website shows it: the corner glass tile grows to fill the frame
/// while `to`'s nebula and stars fade in through it, so the new slide is already there
/// when the tile lands.
fn transition_glass(s: &Stats, from: Slide, to: Slide, p: f32, t: f32) -> String {
    let q = ease_in_out_cubic(clamp01(p));
    let (x, y, w, h, rx, rot, cx, cy, colour) = tile_pose(s, from, to, p);
    // the glass look fades out as the tile fills the frame
    let glass = svg::group("", 1.0 - q, &theme::glass_tile(x, y, w, h, rx, &colour));
    let solid = svg::group("", q, &svg::rect(x, y, w, h, rx, &colour));
    let sky = if q > 0.0 {
        format!(
            "<clipPath id=\"tsky\"><rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{rx}\"/></clipPath>             <g clip-path=\"url(#tsky)\" opacity=\"{q}\">{}</g>",
            theme::cosmos(to, t)
        )
    } else {
        String::new()
    };
    svg::group(&format!("rotate({rot} {cx} {cy})"), 1.0, &(glass + &solid + &sky))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::rasterize;
    use crate::timeline::Slide;

    fn px(pm: &resvg::tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 4] {
        let p = pm.pixel(x, y).unwrap();
        [p.red(), p.green(), p.blue(), p.alpha()]
    }

    #[test]
    fn transition_covers_frame() {
        let s = crate::stats::Stats::load("fixtures/sample.json").unwrap();
        let pm = rasterize(&svg::doc(&transition(&s, Slide::Intro, Slide::Streak, 1.0))).unwrap();
        let base = hex(slides::bg(Slide::Streak));
        for (x, y) in [(0, 0), (1079, 0), (0, 1919), (1079, 1919), (540, 960)] {
            let p = px(&pm, x, y);
            assert_eq!([p[0] as f32, p[1] as f32, p[2] as f32], base, "at {x},{y}");
        }
        // the glass version: fully opaque over the whole frame at the end, empty mid-frame at the start
        let doc = |p| svg::doc(&(theme::defs() + &transition_glass(&s, Slide::Intro, Slide::Streak, p, 11.0)));
        let end = rasterize(&doc(1.0)).unwrap();
        for (x, y) in [(0, 0), (1079, 0), (0, 1919), (1079, 1919), (540, 960)] {
            assert_eq!(px(&end, x, y)[3], 255, "at {x},{y}");
        }
        let start = rasterize(&doc(0.0)).unwrap();
        assert_eq!(px(&start, 540, 960)[3], 0);
    }

    #[test]
    fn chrome_has_nine_segments_and_label() {
        let c = chrome(Slide::Streak, 2, 0.5);
        assert_eq!(c.matches("<rect").count(), 12); // 9 tracks + 3 fills
        assert_eq!(c.matches("<circle").count(), 4, "the brand orb");
        assert!(c.contains("YEAR IN CODE"));
        assert!(c.contains(">wrapped.dfanso.dev<"), "site address on every slide");
        assert!(c.contains("text-anchor=\"end\""));
        assert!(!c.contains("Music"));
    }

    #[test]
    fn transition_reveals_next_nebula() {
        let s = Stats::load("fixtures/sample.json").unwrap();
        // Intro -> Streak starts at 10.4 s: the streak backdrop fades in through the tile
        let t0 = 10.4;
        assert!(!frame(&s, t0 - 0.1).contains("id=\"neb2-0\""));
        assert!(frame(&s, t0 + 0.3).contains("id=\"neb2-0\""));
        assert_eq!(chrome_handoff(0.5), 0.0);
        assert!(chrome_handoff(1.0) > 0.999);
    }

    #[test]
    fn month_transition_starts_at_cube() {
        let mut s = crate::stats::Stats::load("fixtures/extreme.json").unwrap();
        s.avatar.clear();
        let (x, y, w, h, ..) = corner_tile_for(Slide::Month, &s);
        let t = transition(&s, Slide::Month, Slide::Day, 0.0);
        assert!(t.contains(&format!("x=\"{}\" y=\"{}\"", x + w / 2.0 - w / 2.0, y + h / 2.0 - h / 2.0)), "{t}");
        assert!(x > 900.0);
    }

    /// Every 0.5 s across the whole reel: the frame parses and holds no NaN/inf numbers.
    fn sweep(fixture: &str) {
        let mut s = Stats::load(format!("fixtures/{fixture}.json")).unwrap();
        s.avatar.clear();
        let opt = resvg::usvg::Options { fontdb: crate::fonts::db().clone(), ..Default::default() };
        let mut seen = Vec::new();
        let mut t = 0.0;
        while t < timeline::total() {
            let doc = frame(&s, t);
            assert!(!doc.contains("NaN") && !doc.contains("inf"), "{fixture}: bad number at {t}");
            resvg::usvg::Tree::from_str(&doc, &opt).unwrap_or_else(|e| panic!("{fixture}: parse at {t}: {e}"));
            let slide = timeline::at(t).slide;
            if !seen.contains(&slide) {
                seen.push(slide);
            }
            t += 0.5;
        }
        assert_eq!(seen.len(), Slide::ALL.len(), "{fixture}: every slide covered");
        // the summary is a real card, not the placeholder
        assert!(!frame(&s, timeline::total() - 0.001).contains(">Summary<"));
    }

    #[test]
    fn all_slides_parse_for_empty_stats() {
        sweep("empty");
    }

    #[test]
    fn all_slides_parse_for_extreme_stats() {
        sweep("extreme");
    }

    #[test]
    fn tile_colour_is_next_accent() {
        for (i, s) in Slide::ALL.iter().enumerate().take(8) {
            let next = Slide::ALL[i + 1];
            assert_eq!(corner_tile(*s).5, theme::accent(next), "{s:?}");
        }
    }
}
