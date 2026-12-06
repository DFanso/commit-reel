use crate::slides;
use crate::stats::Stats;
use crate::svg;
use crate::timeline;

/// Full SVG document for the frame at time `t` seconds.
pub fn frame(s: &Stats, t: f32) -> String {
    let st = timeline::at(t);
    let body = format!(
        "{}{}",
        svg::rect(0.0, 0.0, 1080.0, 1920.0, 0.0, slides::bg(st.slide)),
        slides::render(st.slide, s, st.local)
    );
    svg::doc(&body)
}
