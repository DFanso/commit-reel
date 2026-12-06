//! Cosmic liquid-glass look shared by every slide: the palette, the deep-space backdrop
//! (nebula glow plus a twinkling starfield) and frosted glass tiles. Matches the website.

use crate::svg;
use crate::timeline::Slide;

/// Body text and chrome.
pub const TEXT: &str = "#f4f2ff";
/// Secondary text.
pub const MUTED: &str = "#b9b3dc";
pub const CYAN: &str = "#43e8ff";
pub const AQUA: &str = "#5effc8";
pub const VIOLET: &str = "#8b5cff";
pub const LILAC: &str = "#c9b8ff";
pub const MAGENTA: &str = "#ff4fd8";
pub const FLARE: &str = "#ff6b4a";
pub const GOLD: &str = "#ffd36e";
pub const INDIGO: &str = "#6a4bff";
/// The darkest space colour, used for shadows and the summary page.
pub const VOID: &str = "#05040f";

/// Vertical aurora fill for headline text and big numbers (white into lilac and cyan).
pub const AURORA_TEXT: &str = "url(#aurora-text)";
/// Horizontal cyan, violet, magenta fill for bars.
pub const AURORA_BAR: &str = "url(#aurora-bar)";

/// Gradients every frame can reference. Added once at the top of the document.
pub fn defs() -> String {
    format!(
        "<defs>\
         <linearGradient id=\"aurora-text\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">\
           <stop offset=\"0\" stop-color=\"#ffffff\"/><stop offset=\"0.55\" stop-color=\"{LILAC}\"/><stop offset=\"1\" stop-color=\"#8fefff\"/>\
         </linearGradient>\
         <linearGradient id=\"aurora-bar\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"0\">\
           <stop offset=\"0\" stop-color=\"{CYAN}\"/><stop offset=\"0.5\" stop-color=\"{VIOLET}\"/><stop offset=\"1\" stop-color=\"{MAGENTA}\"/>\
         </linearGradient>\
         <linearGradient id=\"glass-sheen\" x1=\"0\" y1=\"0\" x2=\"0.35\" y2=\"1\">\
           <stop offset=\"0\" stop-color=\"#ffffff\" stop-opacity=\"0.55\"/>\
           <stop offset=\"0.38\" stop-color=\"#ffffff\" stop-opacity=\"0.08\"/>\
           <stop offset=\"1\" stop-color=\"#ffffff\" stop-opacity=\"0\"/>\
         </linearGradient>\
         <linearGradient id=\"glass-depth\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">\
           <stop offset=\"0.5\" stop-color=\"{VOID}\" stop-opacity=\"0\"/>\
           <stop offset=\"1\" stop-color=\"{VOID}\" stop-opacity=\"0.45\"/>\
         </linearGradient>\
         <radialGradient id=\"orb-shine\" cx=\"0.32\" cy=\"0.28\" r=\"0.7\">\
           <stop offset=\"0\" stop-color=\"#ffffff\" stop-opacity=\"0.95\"/>\
           <stop offset=\"0.18\" stop-color=\"#ffffff\" stop-opacity=\"0.25\"/>\
           <stop offset=\"0.6\" stop-color=\"#ffffff\" stop-opacity=\"0\"/>\
           <stop offset=\"1\" stop-color=\"{VOID}\" stop-opacity=\"0.55\"/>\
         </radialGradient>\
         </defs>"
    )
}

/// The slide's base space colour (what a transition tile fades into).
pub fn base(slide: Slide) -> &'static str {
    match slide {
        Slide::Year => "#170b4a",
        Slide::Intro => "#08263a",
        Slide::Streak => "#0c1652",
        Slide::Commits => "#33093d",
        Slide::Month => "#3a1222",
        Slide::Day => "#21115a",
        Slide::Stars => "#07061a",
        Slide::Languages => "#0d1236",
        Slide::Summary => VOID,
    }
}

/// The slide's accent: its glow, its tiles and the tile that opens it.
pub fn accent(slide: Slide) -> &'static str {
    match slide {
        Slide::Year => VIOLET,
        Slide::Intro => AQUA,
        Slide::Streak => CYAN,
        Slide::Commits => MAGENTA,
        Slide::Month => FLARE,
        Slide::Day => LILAC,
        Slide::Stars => GOLD,
        Slide::Languages => CYAN,
        Slide::Summary => VIOLET,
    }
}

/// Nebula clouds per slide: `(cx, cy, rx, ry, colour, opacity)` in 1080x1920 space.
fn clouds(slide: Slide) -> [(f32, f32, f32, f32, &'static str, f32); 3] {
    match slide {
        Slide::Year => [(900.0, 220.0, 700.0, 640.0, MAGENTA, 0.55), (120.0, 1700.0, 760.0, 700.0, CYAN, 0.45), (540.0, 900.0, 900.0, 900.0, VIOLET, 0.55)],
        Slide::Intro => [(950.0, 300.0, 700.0, 700.0, VIOLET, 0.5), (150.0, 1500.0, 800.0, 760.0, AQUA, 0.4), (600.0, 900.0, 900.0, 800.0, CYAN, 0.3)],
        Slide::Streak => [(540.0, 950.0, 760.0, 700.0, CYAN, 0.42), (1000.0, 1750.0, 760.0, 700.0, VIOLET, 0.6), (80.0, 200.0, 640.0, 600.0, INDIGO, 0.5)],
        Slide::Commits => [(950.0, 260.0, 760.0, 700.0, MAGENTA, 0.6), (100.0, 1700.0, 700.0, 700.0, VIOLET, 0.5), (540.0, 1000.0, 900.0, 800.0, "#ff3fa0", 0.25)],
        Slide::Month => [(880.0, 1600.0, 760.0, 700.0, FLARE, 0.6), (120.0, 300.0, 700.0, 640.0, MAGENTA, 0.4), (540.0, 900.0, 800.0, 800.0, GOLD, 0.18)],
        Slide::Day => [(950.0, 250.0, 700.0, 700.0, CYAN, 0.4), (120.0, 1650.0, 760.0, 700.0, MAGENTA, 0.38), (540.0, 900.0, 900.0, 900.0, VIOLET, 0.6)],
        Slide::Stars => [(820.0, 420.0, 640.0, 600.0, GOLD, 0.3), (150.0, 1600.0, 700.0, 640.0, VIOLET, 0.45), (540.0, 960.0, 800.0, 900.0, INDIGO, 0.25)],
        Slide::Languages => [(950.0, 300.0, 700.0, 640.0, CYAN, 0.4), (120.0, 1600.0, 760.0, 700.0, VIOLET, 0.5), (700.0, 1000.0, 700.0, 700.0, MAGENTA, 0.2)],
        Slide::Summary => [(900.0, 150.0, 700.0, 600.0, VIOLET, 0.45), (100.0, 1800.0, 700.0, 600.0, CYAN, 0.35), (540.0, 1000.0, 800.0, 800.0, MAGENTA, 0.15)],
    }
}

/// A small, stable hash in 0..1 (stars land in the same places on every frame).
fn hash(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

const STARS: u32 = 150;
/// The first `TWINKLING` stars twinkle and are drawn every frame; the rest are still and
/// live in the cached backdrop.
const TWINKLING: u32 = 40;

/// The still stars, identical on every slide so they hold steady through transitions.
fn still_stars() -> String {
    stars_in(TWINKLING..STARS, None)
}

/// The twinkling stars at reel time `t` (seconds).
pub fn twinkle(t: f32) -> String {
    stars_in(0..TWINKLING, Some(t))
}

fn stars_in(range: std::ops::Range<u32>, t: Option<f32>) -> String {
    let mut out = String::with_capacity(range.len() * 64);
    for i in range {
        let x = hash(i, 1) * 1080.0;
        let y = hash(i, 2) * 1920.0;
        let depth = hash(i, 3);
        let r = 0.8 + depth * depth * 2.6;
        let tw = match t {
            Some(t) => 0.55 + 0.45 * (t * (0.6 + hash(i, 4) * 1.8) + hash(i, 5) * std::f32::consts::TAU).sin(),
            None => 0.55 + 0.45 * (hash(i, 5) * std::f32::consts::TAU).sin(),
        };
        let a = (0.25 + depth * 0.7) * tw;
        out += &format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.2}\" fill=\"#ffffff\" fill-opacity=\"{a:.3}\"/>");
        if r > 2.6 {
            out += &format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.2}\" fill=\"#ffffff\" fill-opacity=\"{:.3}\"/>", r * 3.5, a * 0.12);
        }
    }
    out
}

/// The slide's backdrop with the twinkling stars at reel time `t`.
pub fn cosmos(slide: Slide, t: f32) -> String {
    backdrop(slide) + &twinkle(t)
}

/// The still part of a slide's backdrop: base colour, nebula clouds and the still stars.
/// It doesn't change over time, so the video renders it once per slide and draws each
/// frame on top of it.
pub fn backdrop(slide: Slide) -> String {
    let id = slide as usize;
    let mut defs = String::new();
    let mut body = svg::rect(0.0, 0.0, 1080.0, 1920.0, 0.0, base(slide));
    for (i, (cx, cy, rx, ry, col, op)) in clouds(slide).into_iter().enumerate() {
        defs += &format!(
            "<radialGradient id=\"neb{id}-{i}\"><stop offset=\"0\" stop-color=\"{col}\" stop-opacity=\"{op}\"/>\
             <stop offset=\"0.45\" stop-color=\"{col}\" stop-opacity=\"{:.3}\"/>\
             <stop offset=\"1\" stop-color=\"{col}\" stop-opacity=\"0\"/></radialGradient>",
            op * 0.35
        );
        body += &format!("<ellipse cx=\"{cx}\" cy=\"{cy}\" rx=\"{rx}\" ry=\"{ry}\" fill=\"url(#neb{id}-{i})\"/>");
    }
    body += &still_stars();
    format!("<defs>{defs}</defs>{body}")
}

/// A frosted glass tile tinted `accent`: a soft glow, a translucent body, a white sheen
/// from the top-left, a darker bottom for depth and a lit rim.
pub fn glass_tile(x: f32, y: f32, w: f32, h: f32, rx: f32, accent: &str) -> String {
    let glow = |g: f32, a: f32| {
        format!(
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\" fill=\"{accent}\" fill-opacity=\"{a}\"/>",
            x - g,
            y - g,
            w + 2.0 * g,
            h + 2.0 * g,
            rx + g
        )
    };
    let shape = |fill: &str, extra: &str| {
        format!("<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{rx}\" fill=\"{fill}\"{extra}/>")
    };
    glow(34.0, 0.06)
        + &glow(18.0, 0.10)
        + &glow(7.0, 0.16)
        + &shape(accent, " fill-opacity=\"0.78\"")
        + &shape("url(#glass-depth)", "")
        + &shape("url(#glass-sheen)", "")
        + &shape("none", " stroke=\"#ffffff\" stroke-opacity=\"0.6\" stroke-width=\"3\"")
}

/// A glowing glass orb of radius `r` tinted `accent`.
pub fn orb(cx: f32, cy: f32, r: f32, accent: &str) -> String {
    format!(
        "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{}\" fill=\"{accent}\" fill-opacity=\"0.12\"/>\
         <circle cx=\"{cx}\" cy=\"{cy}\" r=\"{}\" fill=\"{accent}\" fill-opacity=\"0.18\"/>\
         <circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"{accent}\"/>\
         <circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"url(#orb-shine)\"/>",
        r * 2.0,
        r * 1.4
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_are_stable_between_frames() {
        let a = twinkle(1.0);
        let b = twinkle(2.0);
        let pos = |s: &str| s.split("cx=\"").skip(1).map(|p| p.split('"').next().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(pos(&a), pos(&b), "stars move between frames");
        assert_ne!(a, b, "stars should twinkle");
    }

    #[test]
    fn cosmos_ids_are_unique_per_slide() {
        let a = cosmos(Slide::Year, 0.0);
        let b = cosmos(Slide::Intro, 0.0);
        assert!(a.contains("id=\"neb0-0\"") && b.contains("id=\"neb1-0\""));
    }

    #[test]
    fn palette_is_hex() {
        for s in Slide::ALL {
            for c in [base(s), accent(s)] {
                assert!(c.len() == 7 && c.starts_with('#'), "{c}");
            }
        }
    }
}
