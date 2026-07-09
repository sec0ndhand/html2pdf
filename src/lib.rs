pub use pdf2html_core as core;
pub use pdf2html_css as css;
pub use pdf2html_layout as layout;
pub use pdf2html_parse_html as parse_html;
pub use pdf2html_render_pdf as render_pdf;
pub use pdf2html_text as text;

use std::path::Path;

/// Options controlling an HTML→PDF conversion.
#[derive(Debug, Clone, Default)]
pub struct ConvertOptions {
    /// Additional directories to search for `.ttf`/`.otf` font files, in
    /// addition to the platform's standard system font directories.
    pub font_dirs: Vec<std::path::PathBuf>,
    /// Base directory used to resolve relative image paths (e.g. `<img
    /// src="...">`) referenced by the HTML document being converted.
    pub base_path: Option<std::path::PathBuf>,
}

/// Errors that can occur while converting HTML to PDF.
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    #[error("HTML parse error: {0}")]
    HtmlParse(#[from] parse_html::HtmlParseError),
    #[error("CSS error: {0}")]
    Css(#[from] css::CssError),
    #[error("Text error: {0}")]
    Text(#[from] text::TextError),
    #[error("Render error: {0}")]
    Render(#[from] render_pdf::RenderError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Convert an HTML document (with any embedded `<style>` stylesheets) into a
/// rendered PDF document, returning the raw PDF bytes.
pub fn convert_html_to_pdf(html: &str, options: ConvertOptions) -> Result<Vec<u8>, ConvertError> {
    use core::node::{NodeId, NodeKind};
    use core::style::Dimension;

    // 1. Parse HTML.
    let parsed = parse_html::parse_html(html)?;

    // 2. CSS cascade → IR Document. `resolve` already folds in the author
    // stylesheets found on `parsed` (from <style> blocks), so no additional
    // stylesheets need to be registered here.
    let resolver = css::StyleResolver::new();
    let mut doc = resolver.resolve(&parsed)?;

    // 3. Load fonts from specified directories, plus platform system font
    // directories.
    let mut fonts = text::FontContext::new();
    for dir in &options.font_dirs {
        load_fonts_from_dir(&mut fonts, dir);
    }
    for dir in system_font_dirs() {
        load_fonts_from_dir(&mut fonts, Path::new(dir));
    }

    // 4. Load images and set intrinsic dimensions on <img>/<svg> elements.
    let mut image_store = render_pdf::ImageStore::new();
    let mut image_dims: Vec<(NodeId, f32, f32)> = Vec::new();

    for i in 0..doc.node_count() {
        let id = NodeId(i);
        if let NodeKind::Element { tag, attributes, .. } = &doc.node(id).kind {
            match tag.as_str() {
                "img" => {
                    if let Some(src) = attributes.get("src") {
                        match render_pdf::load_from_src(src, options.base_path.as_deref()) {
                            Ok(loaded) => {
                                image_dims.push((id, loaded.width, loaded.height));
                                image_store.insert(src.clone(), loaded);
                            }
                            Err(_) => {
                                // If the image cannot be loaded, skip it silently.
                            }
                        }
                    }
                }
                "svg" => {
                    if let Some(markup) = attributes.get("__svg_markup") {
                        let loaded = render_pdf::LoadedImage {
                            data: markup.as_bytes().to_vec(),
                            format: render_pdf::ImageFormat::Svg,
                            width: attributes
                                .get("width")
                                .and_then(|w| w.trim_end_matches("px").parse().ok())
                                .unwrap_or(300.0),
                            height: attributes
                                .get("height")
                                .and_then(|h| h.trim_end_matches("px").parse().ok())
                                .unwrap_or(150.0),
                        };
                        image_dims.push((id, loaded.width, loaded.height));
                        image_store.insert(format!("__svg_{}", i), loaded);
                    }
                }
                _ => {}
            }
        }
    }

    // Set intrinsic dimensions as explicit Px sizes so the layout engine
    // uses them for replaced-element sizing.
    for (id, w, h) in image_dims {
        let node = doc.node_mut(id);
        if let Some(styles) = node.kind.styles_mut() {
            if matches!(styles.size.width, Dimension::Auto) {
                styles.size.width = Dimension::Px(w);
            }
            if matches!(styles.size.height, Dimension::Auto) {
                styles.size.height = Dimension::Px(h);
            }
        }
    }

    // 5. Render to PDF.
    let pdf_bytes = render_pdf::render_to_pdf(&doc, &fonts, &image_store)?;
    Ok(pdf_bytes)
}

fn load_fonts_from_dir(fonts: &mut text::FontContext, dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            load_fonts_from_dir(fonts, &path);
            continue;
        }
        if let Some(ext) = path.extension() {
            let ext_lower = ext.to_string_lossy().to_lowercase();
            if ext_lower == "ttf" || ext_lower == "otf" {
                let _ = fonts.load_font_file(&path);
            }
        }
    }
}

fn system_font_dirs() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["/System/Library/Fonts", "/Library/Fonts"]
    } else if cfg!(target_os = "linux") {
        &["/usr/share/fonts", "/usr/local/share/fonts"]
    } else if cfg!(target_os = "windows") {
        &["C:\\Windows\\Fonts"]
    } else {
        &[]
    }
}
