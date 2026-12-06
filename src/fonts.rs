use std::sync::{Arc, OnceLock};

use resvg::usvg::fontdb;

static ARCHIVO: &[u8] = include_bytes!("../assets/fonts/Archivo[wdth,wght].ttf");
static INTER: &[u8] = include_bytes!("../assets/fonts/Inter[opsz,wght].ttf");
static MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono[wght].ttf");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Display,
    Body,
    Mono,
}

impl Family {
    pub fn css_name(self) -> &'static str {
        match self {
            Family::Display => "Archivo",
            Family::Body => "Inter",
            Family::Mono => "JetBrains Mono",
        }
    }

    fn data(self) -> &'static [u8] {
        match self {
            Family::Display => ARCHIVO,
            Family::Body => INTER,
            Family::Mono => MONO,
        }
    }
}

/// Font database with the three bundled families, built once.
pub fn db() -> &'static Arc<fontdb::Database> {
    static DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = fontdb::Database::new();
        db.load_font_data(ARCHIVO.to_vec());
        db.load_font_data(INTER.to_vec());
        db.load_font_data(MONO.to_vec());
        Arc::new(db)
    })
}

/// Whether the bundled face for `fam` has a glyph for `c`.
pub fn has_glyph(c: char, fam: Family) -> bool {
    ttf_parser::Face::parse(fam.data(), 0).is_ok_and(|f| f.glyph_index(c).is_some())
}

const ALL: [Family; 3] = [Family::Display, Family::Body, Family::Mono];

/// Whether any bundled face has a glyph for `c`: resvg falls back across them.
pub fn has_any_glyph(c: char) -> bool {
    ALL.iter().any(|f| has_glyph(c, *f))
}

/// Advance width in px of `text`, with the `wght` and `wdth` axes applied.
pub fn measure(text: &str, fam: Family, weight: u16, stretch_pct: f32, size: f32) -> f32 {
    let Ok(mut face) = ttf_parser::Face::parse(fam.data(), 0) else {
        return 0.0;
    };
    let _ = face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), weight as f32);
    let _ = face.set_variation(ttf_parser::Tag::from_bytes(b"wdth"), stretch_pct);
    let scale = size / face.units_per_em() as f32;
    // A missing glyph renders as .notdef (glyph 0): count its advance, not zero.
    let notdef = face.glyph_hor_advance(ttf_parser::GlyphId(0)).unwrap_or(0);
    text.chars()
        .map(|c| match face.glyph_index(c) {
            Some(g) => face.glyph_hor_advance(g).unwrap_or(notdef) as f32 * scale,
            None => fallback_advance(c, fam, weight, stretch_pct, size).unwrap_or(notdef as f32 * scale),
        })
        .sum()
}

/// Advance in px of `c` in the first other bundled face that has it, as resvg would fall back.
fn fallback_advance(c: char, skip: Family, weight: u16, stretch_pct: f32, size: f32) -> Option<f32> {
    ALL.iter().filter(|f| **f != skip).find_map(|f| {
        let mut face = ttf_parser::Face::parse(f.data(), 0).ok()?;
        let g = face.glyph_index(c)?;
        let _ = face.set_variation(ttf_parser::Tag::from_bytes(b"wght"), weight as f32);
        let _ = face.set_variation(ttf_parser::Tag::from_bytes(b"wdth"), stretch_pct);
        let adv = face.glyph_hor_advance(g)?;
        Some(adv as f32 * size / face.units_per_em() as f32)
    })
}

/// Largest size <= `max_size` at which `text` fits within `max_width`.
pub fn fit(
    text: &str,
    fam: Family,
    weight: u16,
    stretch_pct: f32,
    max_size: f32,
    max_width: f32,
) -> f32 {
    let w = measure(text, fam, weight, stretch_pct, max_size);
    if w <= max_width || w <= 0.0 {
        return max_size;
    }
    let mut size = max_size * max_width / w;
    // Guard against float rounding leaving the result a hair too wide.
    while size > 0.0 && measure(text, fam, weight, stretch_pct, size) > max_width {
        size *= 0.9999;
    }
    size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_font_size_shrinks() {
        let s = fit("Common Workflow Language", Family::Display, 800, 125.0, 120.0, 600.0);
        assert!(s < 120.0);
        assert!(measure("Common Workflow Language", Family::Display, 800, 125.0, s) <= 600.0);
    }

    #[test]
    fn missing_glyph_has_width() {
        assert!(!has_glyph('\u{738b}', Family::Display));
        assert!(has_glyph('W', Family::Display));
        assert!(measure("\u{738b}", Family::Display, 800, 100.0, 100.0) > 0.0);
    }

    #[test]
    fn cyrillic_measured_with_fallback_face() {
        let w = measure("\u{41f}\u{451}\u{442}\u{440}", Family::Display, 800, 100.0, 100.0);
        let inter = measure("\u{41f}\u{451}\u{442}\u{440}", Family::Body, 800, 100.0, 100.0);
        assert!(w > 0.0);
        assert!((w - inter).abs() / inter < 0.4, "{w} vs {inter}");
        assert!(has_any_glyph('\u{41f}') && !has_any_glyph('\u{738b}') && !has_any_glyph('\u{1f680}'));
    }

    #[test]
    fn wide_is_wider() {
        assert!(
            measure("Wed", Family::Display, 800, 125.0, 100.0)
                > measure("Wed", Family::Display, 800, 100.0, 100.0)
        );
    }
}
