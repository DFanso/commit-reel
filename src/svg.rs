use crate::fonts::Family;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

impl Anchor {
    fn as_str(self) -> &'static str {
        match self {
            Anchor::Start => "start",
            Anchor::Middle => "middle",
            Anchor::End => "end",
        }
    }
}

#[derive(Clone, Debug)]
pub struct TextStyle {
    pub family: Family,
    pub weight: u16,
    pub stretch: f32,
    pub size: f32,
    pub fill: String,
    pub anchor: Anchor,
    pub letter_spacing: f32,
    /// (colour, width) for outlined text.
    pub stroke: Option<(String, f32)>,
}

pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn doc(body: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1080\" height=\"1920\" viewBox=\"0 0 1080 1920\">{body}</svg>"
    )
}

pub fn rect(x: f32, y: f32, w: f32, h: f32, rx: f32, fill: &str) -> String {
    format!(
        "<rect x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\" rx=\"{rx}\" fill=\"{}\"/>",
        esc(fill)
    )
}

pub fn text(x: f32, y: f32, st: &TextStyle, content: &str) -> String {
    let stroke = match &st.stroke {
        Some((c, w)) => format!(
            " stroke=\"{}\" stroke-width=\"{w}\" stroke-linejoin=\"round\" paint-order=\"stroke\"",
            esc(c)
        ),
        None => String::new(),
    };
    format!(
        "<text x=\"{x}\" y=\"{y}\" font-family=\"{}\" font-weight=\"{}\" font-stretch=\"{}%\" \
         font-variation-settings=\"'wdth' {}, 'wght' {}\" font-size=\"{}\" fill=\"{}\" \
         text-anchor=\"{}\" letter-spacing=\"{}\"{stroke}>{}</text>",
        st.family.css_name(),
        st.weight,
        st.stretch,
        st.stretch,
        st.weight,
        st.size,
        esc(&st.fill),
        st.anchor.as_str(),
        st.letter_spacing,
        esc(content)
    )
}

/// A 4-point sparkle centred on `(cx, cy)` with tip radius `r`: four tips joined by
/// concave curves pulled towards the centre.
pub fn sparkle(cx: f32, cy: f32, r: f32, fill: &str) -> String {
    let k = r * 0.11;
    let tip = [(0.0, -r), (r, 0.0), (0.0, r), (-r, 0.0)];
    let ctl = [(k, -k), (k, k), (-k, k), (-k, -k)];
    let mut d = format!("M{} {}", cx + tip[0].0, cy + tip[0].1);
    for i in 0..4 {
        let (c, n) = (ctl[i], tip[(i + 1) % 4]);
        d += &format!(" Q{} {} {} {}", cx + c.0, cy + c.1, cx + n.0, cy + n.1);
    }
    format!("<path d=\"{d} Z\" fill=\"{}\"/>", esc(fill))
}

pub fn group(transform: &str, opacity: f32, body: &str) -> String {
    format!("<g transform=\"{}\" opacity=\"{opacity}\">{body}</g>", esc(transform))
}

/// A `data:` URI for raster image bytes, with the MIME type sniffed from the magic
/// bytes (GitHub avatars are usually JPEG). Unknown formats are labelled PNG.
pub fn image_uri(bytes: &[u8]) -> String {
    use base64::Engine;
    let mime = match bytes {
        [0xff, 0xd8, 0xff, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => "image/png",
    };
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_uri_sniffs_format() {
        assert!(image_uri(&[0xff, 0xd8, 0xff, 0xe0]).starts_with("data:image/jpeg;base64,"));
        assert!(image_uri(b"\x89PNG\r\n\x1a\n").starts_with("data:image/png;base64,"));
        assert!(image_uri(b"GIF89a").starts_with("data:image/gif;base64,"));
        assert!(image_uri(b"RIFF\0\0\0\0WEBPVP8 ").starts_with("data:image/webp;base64,"));
    }

    #[test]
    fn sparkle_is_a_closed_four_point_path() {
        let p = sparkle(100.0, 200.0, 50.0, "#d4ff3a");
        assert!(p.starts_with("<path d=\"M100 150 Q") && p.contains(" Z\" fill=\"#d4ff3a\""));
        assert_eq!(p.matches('Q').count(), 4);
        for tip in ["150 200", "100 250", "50 200"] {
            assert!(p.contains(tip), "{tip}");
        }
    }

    #[test]
    fn escape_xml() {
        assert_eq!(esc("Tom & \"J\" <x>"), "Tom &amp; &quot;J&quot; &lt;x&gt;");
    }
}
