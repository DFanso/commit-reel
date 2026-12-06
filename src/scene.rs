use crate::anim::{clamp01, ease_in_out_cubic, lerp};
use crate::fonts::Family;
use crate::slides;
use crate::stats::Stats;
use crate::svg::{self, Anchor, TextStyle};
use crate::timeline::{self, Slide};

/// Rest pose of the tile each slide shows in its corner: `(x, y, w, h, rotation_deg, colour)`
/// in 1080x1920 space (rotation about the rect centre). The tile is the origin of the
/// transition into the next slide. Slides draw it (plus any shadow) at rest.
pub fn corner_tile(slide: Slide) -> (f32, f32, f32, f32, f32, &'static str) {
    match slide {
        Slide::Year => (525.0, 1245.0, 330.0, 340.0, 5.0, "#39d353"),
        Slide::Intro => (660.0, 1380.0, 480.0, 600.0, -6.0, "#2f3bff"),
        Slide::Streak => (744.0, 1560.0, 276.0, 270.0, -6.0, "#ff4fb0"),
        Slide::Commits => (-120.0, 1480.0, 540.0, 500.0, -8.0, "#ff6a1f"),
        // The lavender cube on top of July's 6-square stack (the reference user's peak).
        // `corner_tile_for` moves it to the actual peak column.
        Slide::Month => (546.0, 1144.0, 68.0, 68.0, -5.0, "#c9b8ff"),
        Slide::Day => (781.0, 1591.0, 222.0, 222.0, -8.0, "#0b0b0b"),
        Slide::Stars => (720.0, 1470.0, 420.0, 520.0, -8.0, "#f3f1ec"),
        // Languages' tile is white in the recording (the summary page is black behind it).
        Slide::Languages => (-120.0, 1680.0, 360.0, 300.0, -8.0, "#ffffff"),
        Slide::Summary => (0.0, 0.0, 0.0, 0.0, 0.0, "#0b0b0b"),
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
            out += &svg::rect(x, Y, w * fill, H, H / 2.0, fg);
        }
    }
    out += &svg::rect(66.0, 104.0, 34.0, 34.0, 6.0, fg);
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
    let st = timeline::at(t);
    let mut body;
    match st.transition {
        Some((prev, p)) => {
            body = svg::rect(0.0, 0.0, 1080.0, 1920.0, 0.0, slides::bg(prev));
            body += &slides::render(prev, s, prev.duration());
            body += &transition(s, prev, st.slide, p);
            let c = chrome_handoff(ease_in_out_cubic(p));
            body += &svg::group("", 1.0 - c, &chrome(prev, st.index - 1, 1.0));
            if c > 0.0 {
                body += &svg::group("", c, &chrome(st.slide, st.index, st.progress));
            }
        }
        None => {
            body = svg::rect(0.0, 0.0, 1080.0, 1920.0, 0.0, slides::bg(st.slide));
            body += &slides::render(st.slide, s, st.local);
            body += &chrome(st.slide, st.index, st.progress);
        }
    }
    svg::doc(&body)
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
        let pm = rasterize(&svg::doc(&transition(&crate::stats::Stats::load("fixtures/sample.json").unwrap(), Slide::Intro, Slide::Streak, 1.0))).unwrap();
        for (x, y) in [(0, 0), (1079, 0), (0, 1919), (1079, 1919), (540, 960)] {
            assert_eq!(px(&pm, x, y), [0x2f, 0x3b, 0xff, 255], "at {x},{y}");
        }
        let pm = rasterize(&svg::doc(&transition(&crate::stats::Stats::load("fixtures/sample.json").unwrap(), Slide::Intro, Slide::Streak, 0.0))).unwrap();
        assert_ne!(px(&pm, 540, 960), [0x2f, 0x3b, 0xff, 255]);
    }

    #[test]
    fn chrome_has_nine_segments_and_label() {
        let c = chrome(Slide::Streak, 2, 0.5);
        assert_eq!(c.matches("<rect").count(), 13); // 9 tracks + 3 fills + square
        assert!(c.contains("YEAR IN CODE"));
        assert!(c.contains(">wrapped.dfanso.dev<"), "site address on every slide");
        assert!(c.contains("text-anchor=\"end\""));
        assert!(!c.contains("Music"));
    }

    #[test]
    fn chrome_keeps_previous_fg_until_covered() {
        let s = Stats::load("fixtures/sample.json").unwrap();
        // Intro (dark chrome) -> Streak (white chrome), early in the transition.
        let t0 = 10.4;
        let early = frame(&s, t0 + 0.2);
        // The intro slide itself legitimately draws white (avatar border); compare counts.
        let body_white = slides::render(Slide::Intro, &s, Slide::Intro.duration())
            .matches("#ffffff")
            .count();
        assert_eq!(early.matches("#ffffff").count(), body_white, "white chrome while tile is partial");
        assert_eq!(chrome_handoff(0.5), 0.0);
        assert!(chrome_handoff(1.0) > 0.999);
        let done = frame(&s, t0 + 0.7);
        assert!(done.contains("#ffffff"));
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
    fn tile_colour_is_next_bg() {
        for (i, s) in Slide::ALL.iter().enumerate().take(8) {
            let next = Slide::ALL[i + 1];
            if *s != Slide::Languages {
                assert_eq!(corner_tile(*s).5, slides::bg(next), "{s:?}");
            }
        }
    }
}
