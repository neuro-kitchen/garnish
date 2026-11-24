//! Figures to PDF and PNG, from their SVG, in pure Rust: PDF through svg2pdf (text and shapes stay
//! vectors, for journals), PNG through resvg (pixels, for slides and the web). The system's fonts
//! are loaded, so text is drawn in the theme's font where the machine has it.

use crate::error::{PlotError, PlotResult};

/// `svg` as a PDF document, one page the figure's size.
#[cfg(feature = "pdf")]
pub fn svg_to_pdf(svg: &str) -> PlotResult<Vec<u8>> {
    use svg2pdf::usvg;
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(svg, &options).map_err(|e| PlotError::Export(e.to_string()))?;
    svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions::default())
        .map_err(|e| PlotError::Export(e.to_string()))
}

/// `svg` as a PNG image, `scale` pixels per SVG pixel (2: sharp on high-density screens and in
/// print at the figure's size).
#[cfg(feature = "png")]
pub fn svg_to_png(svg: &str, scale: f32) -> PlotResult<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(svg, &options).map_err(|e| PlotError::Export(e.to_string()))?;
    let size = tree.size().to_int_size().scale_by(scale).ok_or_else(|| PlotError::Export(format!("scale {scale}")))?;
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| PlotError::Export(format!("an image of {} × {} pixels", size.width(), size.height())))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.encode_png().map_err(|e| PlotError::Export(e.to_string()))
}

/// What a path's extension asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Svg,
    Pdf,
    Png,
}

impl Format {
    pub fn of(path: &std::path::Path) -> PlotResult<Self> {
        match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("svg") => Ok(Self::Svg),
            Some("pdf") => Ok(Self::Pdf),
            Some("png") => Ok(Self::Png),
            _ => Err(PlotError::Export(format!("{}: a figure is .svg, .pdf or .png", path.display()))),
        }
    }
}

/// Writes `svg` to `path` as the format its extension names.
pub fn write(svg: &str, path: &std::path::Path) -> PlotResult<()> {
    let bytes = match Format::of(path)? {
        Format::Svg => svg.as_bytes().to_vec(),
        #[cfg(feature = "pdf")]
        Format::Pdf => svg_to_pdf(svg)?,
        #[cfg(feature = "png")]
        Format::Png => svg_to_png(svg, 2.0)?,
        #[allow(unreachable_patterns)]
        other => {
            return Err(PlotError::Export(format!(
                "{other:?} needs garnish-plot's `{}` feature",
                format!("{other:?}").to_lowercase()
            )));
        }
    };
    std::fs::write(path, bytes).map_err(|e| PlotError::Export(format!("{}: {e}", path.display())))
}
