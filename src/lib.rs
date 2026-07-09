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
    #[error("PDF merge error: {0}")]
    MergeError(String),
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
        if let NodeKind::Element {
            tag, attributes, ..
        } = &doc.node(id).kind
        {
            match tag.as_str() {
                "img" => {
                    if let Some(src) = attributes.get("src") {
                        if image_store.get(src).is_some() {
                            continue;
                        }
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

/// Merge multiple PDF documents (given as raw bytes) into a single PDF,
/// concatenating their pages in order.
///
/// Returns an error if `documents` is empty. If exactly one document is
/// given, it is returned unchanged.
pub fn merge_pdfs(documents: Vec<Vec<u8>>) -> Result<Vec<u8>, ConvertError> {
    if documents.is_empty() {
        return Err(ConvertError::MergeError("no documents to merge".into()));
    }
    if documents.len() == 1 {
        return Ok(documents.into_iter().next().unwrap());
    }

    // Collect all pages (renumbered so IDs don't collide across documents)
    // and all other objects, keyed by their (possibly renumbered) object ID.
    let mut max_id = 1u32;
    let mut documents_pages: std::collections::BTreeMap<lopdf::ObjectId, lopdf::Object> =
        std::collections::BTreeMap::new();
    let mut documents_objects: std::collections::BTreeMap<lopdf::ObjectId, lopdf::Object> =
        std::collections::BTreeMap::new();

    for (i, bytes) in documents.iter().enumerate() {
        let mut doc = lopdf::Document::load_mem(bytes)
            .map_err(|e| ConvertError::MergeError(format!("failed to parse PDF {i}: {e}")))?;

        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        for object_id in doc.get_pages().into_values() {
            if let Ok(object) = doc.get_object(object_id) {
                documents_pages.insert(object_id, object.clone());
            }
        }

        documents_objects.extend(doc.objects);
    }

    let mut merged = lopdf::Document::with_version("1.5");

    // "Catalog" and "Pages" are mandatory root objects; every input document
    // has its own copy, so pick the first of each and merge the rest of the
    // objects straight through.
    let mut catalog_object: Option<(lopdf::ObjectId, lopdf::Object)> = None;
    let mut pages_object: Option<(lopdf::ObjectId, lopdf::Object)> = None;

    for (object_id, object) in documents_objects {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                let id = catalog_object.as_ref().map_or(object_id, |(id, _)| *id);
                catalog_object = Some((id, object));
            }
            b"Pages" => {
                if let Ok(dictionary) = object.as_dict() {
                    let mut dictionary = dictionary.clone();
                    if let Some((_, ref old_object)) = pages_object {
                        if let Ok(old_dictionary) = old_object.as_dict() {
                            dictionary.extend(old_dictionary);
                        }
                    }
                    let id = pages_object.as_ref().map_or(object_id, |(id, _)| *id);
                    pages_object = Some((id, lopdf::Object::Dictionary(dictionary)));
                }
            }
            // "Page" objects are collected separately above; skip outlines,
            // which we don't attempt to merge.
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                merged.objects.insert(object_id, object);
            }
        }
    }

    let (pages_id, pages_object) = pages_object
        .ok_or_else(|| ConvertError::MergeError("no Pages root found in input documents".into()))?;
    let (catalog_id, catalog_object) = catalog_object.ok_or_else(|| {
        ConvertError::MergeError("no Catalog root found in input documents".into())
    })?;

    // Re-parent every page under the merged "Pages" object.
    for (object_id, object) in &documents_pages {
        if let Ok(dict) = object.as_dict() {
            let mut dict = dict.clone();
            dict.set("Parent", pages_id);
            merged
                .objects
                .insert(*object_id, lopdf::Object::Dictionary(dict));
        }
    }

    if let Ok(dict) = pages_object.as_dict() {
        let mut dict = dict.clone();
        dict.set("Count", documents_pages.len() as i64);
        dict.set(
            "Kids",
            documents_pages
                .keys()
                .map(|&id| lopdf::Object::Reference(id))
                .collect::<Vec<_>>(),
        );
        merged
            .objects
            .insert(pages_id, lopdf::Object::Dictionary(dict));
    }

    if let Ok(dict) = catalog_object.as_dict() {
        let mut dict = dict.clone();
        dict.set("Pages", pages_id);
        dict.remove(b"Outlines");
        merged
            .objects
            .insert(catalog_id, lopdf::Object::Dictionary(dict));
    }

    merged.trailer.set("Root", catalog_id);
    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();

    let mut output = Vec::new();
    merged
        .save_to(&mut output)
        .map_err(|e| ConvertError::MergeError(format!("failed to write merged PDF: {e}")))?;

    Ok(output)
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
