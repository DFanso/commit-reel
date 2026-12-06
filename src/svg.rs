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

pub fn group(transform: &str, opacity: f32, body: &str) -> String {
    format!("<g transform=\"{}\" opacity=\"{opacity}\">{body}</g>", esc(transform))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_xml() {
        assert_eq!(esc("Tom & \"J\" <x>"), "Tom &amp; &quot;J&quot; &lt;x&gt;");
    }
}
