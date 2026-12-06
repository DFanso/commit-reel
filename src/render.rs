use anyhow::{Context, Result};
use resvg::{tiny_skia, usvg};

/// Rasterise an SVG string to a pixmap using the bundled fonts.
pub fn rasterize(svg: &str) -> Result<tiny_skia::Pixmap> {
    let opt = usvg::Options {
        fontdb: crate::fonts::db().clone(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(svg, &opt).context("parsing svg")?;
    let size = tree.size().to_int_size();
    let mut pm = tiny_skia::Pixmap::new(size.width(), size.height()).context("allocating pixmap")?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pm.as_mut());
    Ok(pm)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dark(stretch: u32) -> usize {
        let svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='1080' height='1920' viewBox='0 0 1080 1920'><rect width='1080' height='1920' fill='white'/><text x='20' y='300' font-family='Archivo' font-weight='800' font-size='120' font-stretch='{stretch}%' font-variation-settings=\"'wdth' {stretch}, 'wght' 800\" fill='black'>WWWW</text></svg>"
        );
        let pm = rasterize(&svg).unwrap();
        pm.pixels().iter().filter(|p| p.red() < 128).count()
    }

    #[test]
    fn variable_axes_render() {
        let a = dark(125) as f64;
        let b = dark(100) as f64;
        assert!((a - b).abs() / b > 0.10, "125%={a} 100%={b}");
    }
}
