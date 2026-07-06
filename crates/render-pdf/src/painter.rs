//! Paints an IR `Document`'s layout tree to PDF bytes using krilla.

use std::collections::HashMap;
use std::sync::Arc;

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect as KRect};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};
use krilla::Document as KrillaDocument;

use pdf2html_core::node::{Document, NodeKind};
use pdf2html_core::style::{BorderStyle, Color, ComputedStyles};
use pdf2html_layout::block::layout_document;
use pdf2html_layout::inline::layout_inline_content;
use pdf2html_layout::tree::{LayoutBox, LayoutBoxId, LayoutTree};
use pdf2html_text::{FontContext, FontId};

use crate::error::RenderError;

/// CSS pixels are defined as 96 per inch; PDF points are 72 per inch.
const PX_TO_PT: f32 = 0.75;
/// A4 page width in PDF points.
const A4_WIDTH_PT: f32 = 595.28;
/// A4 page height in PDF points.
const A4_HEIGHT_PT: f32 = 841.89;

/// Lay out `doc` on a single A4 page and paint the resulting layout tree to
/// PDF bytes using krilla.
pub fn render_to_pdf(doc: &Document, fonts: &FontContext) -> Result<Vec<u8>, RenderError> {
    // 1. Lay out the document in CSS px, constrained to the A4 page width.
    let available_width_px = A4_WIDTH_PT / PX_TO_PT;
    let layout = layout_document(doc, available_width_px, fonts);

    // 2. Create the krilla document and a single A4 page.
    let mut krilla_doc = KrillaDocument::new();
    let page_settings = PageSettings::from_wh(A4_WIDTH_PT, A4_HEIGHT_PT)
        .ok_or_else(|| RenderError::RenderFailed("invalid A4 page size".to_string()))?;
    let mut page = krilla_doc.start_page_with(page_settings);

    // 3. Get the page's drawing surface and paint the layout tree onto it.
    {
        let mut surface = page.surface();
        let mut font_cache: HashMap<FontId, Font> = HashMap::new();
        paint_box(
            &mut surface,
            doc,
            &layout,
            layout.root,
            fonts,
            &mut font_cache,
        )?;
        surface.finish();
    }
    page.finish();

    // 4. Finish the document and return the PDF bytes.
    krilla_doc
        .finish()
        .map_err(|e| RenderError::RenderFailed(format!("{e:?}")))
}

/// Recursively paint a single layout box (background, border, and any inline
/// text content), then recurse into its children.
fn paint_box(
    surface: &mut Surface<'_>,
    doc: &Document,
    layout: &LayoutTree,
    box_id: LayoutBoxId,
    fonts: &FontContext,
    font_cache: &mut HashMap<FontId, Font>,
) -> Result<(), RenderError> {
    let lb = layout.get(box_id);
    let node = doc.node(lb.node_id);

    if let Some(styles) = node.kind.styles() {
        paint_background_and_border(surface, lb, styles);

        let has_text_children = doc
            .children(lb.node_id)
            .iter()
            .any(|&id| matches!(doc.node(id).kind, NodeKind::Text { .. }));

        if lb.children.is_empty() && has_text_children {
            paint_text(surface, doc, lb, fonts, font_cache)?;
        }
    }

    for &child_id in &lb.children {
        paint_box(surface, doc, layout, child_id, fonts, font_cache)?;
    }

    Ok(())
}

/// Paint the background color (over the border box) and any visible border
/// edges for a layout box.
fn paint_background_and_border(surface: &mut Surface<'_>, lb: &LayoutBox, styles: &ComputedStyles) {
    let background = styles.color.background_color;
    if background.a > 0.0 {
        if let Some(rect) = px_rect_to_pt(
            lb.border_rect.x,
            lb.border_rect.y,
            lb.border_rect.width,
            lb.border_rect.height,
        ) {
            fill_rect(surface, rect, background);
        }
    }

    let border = &styles.border;
    let bw = styles.box_model.border_width;
    let padding_rect = lb.padding_rect;
    let border_rect = lb.border_rect;

    paint_border_side(
        surface,
        border.top_style,
        border.top_color,
        border_rect.x,
        border_rect.y,
        border_rect.width,
        bw.top,
    );
    paint_border_side(
        surface,
        border.bottom_style,
        border.bottom_color,
        border_rect.x,
        border_rect.y + border_rect.height - bw.bottom,
        border_rect.width,
        bw.bottom,
    );
    paint_border_side(
        surface,
        border.left_style,
        border.left_color,
        border_rect.x,
        padding_rect.y,
        bw.left,
        padding_rect.height,
    );
    paint_border_side(
        surface,
        border.right_style,
        border.right_color,
        padding_rect.x + padding_rect.width,
        padding_rect.y,
        bw.right,
        padding_rect.height,
    );
}

/// Paint a single border edge as a filled rectangle, unless its style is
/// `None` or its box (in CSS px) has no area.
fn paint_border_side(
    surface: &mut Surface<'_>,
    style: BorderStyle,
    color: Color,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    if style == BorderStyle::None {
        return;
    }
    if let Some(rect) = px_rect_to_pt(x, y, width, height) {
        fill_rect(surface, rect, color);
    }
}

/// Paint the inline text content of a layout box's element. Runs inline
/// layout again (the block layout pass only used it to size the box) to get
/// concrete line/run positions, then draws each run with krilla's text API.
fn paint_text(
    surface: &mut Surface<'_>,
    doc: &Document,
    lb: &LayoutBox,
    fonts: &FontContext,
    font_cache: &mut HashMap<FontId, Font>,
) -> Result<(), RenderError> {
    let inline = layout_inline_content(doc, lb.node_id, lb.content_rect.width, 0.0, fonts);

    for line in &inline.lines {
        for run in &line.runs {
            let font = get_or_load_font(fonts, run.font_id, font_cache)?;

            let color = doc
                .node(run.node_id)
                .kind
                .styles()
                .map(|s| s.typography.color)
                .unwrap_or(Color::BLACK);

            // Approximate baseline position using the font's ascent.
            let ascent = fonts.line_metrics(run.font_id, run.font_size).ascent;
            let x_px = lb.content_rect.x + run.x;
            let y_px = lb.content_rect.y + line.y + ascent;

            surface.set_fill(Some(Fill {
                paint: rgb::Color::new(color.r, color.g, color.b).into(),
                opacity: NormalizedF32::new(color.a.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE),
                rule: Default::default(),
            }));

            surface.draw_text(
                Point::from_xy(x_px * PX_TO_PT, y_px * PX_TO_PT),
                font,
                run.font_size * PX_TO_PT,
                &run.text,
                false,
                TextDirection::Auto,
            );
        }
    }

    Ok(())
}

/// Fetch a krilla `Font` for `font_id` from the cache, loading and inserting
/// it on first use.
fn get_or_load_font(
    fonts: &FontContext,
    font_id: FontId,
    cache: &mut HashMap<FontId, Font>,
) -> Result<Font, RenderError> {
    if let Some(font) = cache.get(&font_id) {
        return Ok(font.clone());
    }

    let data = fonts.font_data(font_id).to_vec();
    let font = Font::new(Arc::new(data).into(), 0).ok_or(RenderError::FontNotAvailable(font_id))?;
    cache.insert(font_id, font.clone());
    Ok(font)
}

/// Fill an already-converted (PDF pt) rectangle with a solid color.
fn fill_rect(surface: &mut Surface<'_>, rect: KRect, color: Color) {
    let mut builder = PathBuilder::new();
    builder.push_rect(rect);
    if let Some(path) = builder.finish() {
        surface.set_fill(Some(Fill {
            paint: rgb::Color::new(color.r, color.g, color.b).into(),
            opacity: NormalizedF32::new(color.a.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE),
            rule: Default::default(),
        }));
        surface.draw_path(&path);
    }
}

/// Convert a CSS px rectangle (x, y, width, height) to PDF points, returning
/// `None` if the resulting rectangle would have no area.
fn px_rect_to_pt(x: f32, y: f32, width: f32, height: f32) -> Option<KRect> {
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    KRect::from_xywh(
        x * PX_TO_PT,
        y * PX_TO_PT,
        width * PX_TO_PT,
        height * PX_TO_PT,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf2html_core::geometry::Sides;
    use pdf2html_core::style::Display;
    use std::path::Path;

    fn setup() -> (Document, FontContext) {
        let mut doc = Document::new();
        let root = doc.root();

        // Create a div with background color and padding.
        let mut styles = ComputedStyles::default();
        styles.display = Display::Block;
        styles.color.background_color = Color::rgb(240, 240, 240);
        styles.box_model.padding = Sides::all(20.0);
        let div = doc.add_node(
            NodeKind::Element {
                tag: "div".into(),
                attributes: Default::default(),
                styles: styles.clone(),
            },
            Some(root),
        );

        // Add text child.
        let mut text_styles = styles.clone();
        text_styles.typography.font_size = 16.0;
        text_styles.typography.color = Color::BLACK;
        doc.add_node(
            NodeKind::Text {
                content: "Hello, PDF!".into(),
                styles: text_styles,
            },
            Some(div),
        );

        // Load font.
        let mut fonts = FontContext::new();
        let font_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/Roboto-Regular.ttf");
        fonts.load_font_file(&font_path).ok();

        (doc, fonts)
    }

    #[test]
    fn renders_valid_pdf() {
        let (doc, fonts) = setup();
        let bytes = render_to_pdf(&doc, &fonts).expect("rendering should succeed");

        assert!(bytes.len() > 100, "PDF output should be more than 100 bytes");
        assert!(
            bytes.starts_with(b"%PDF-"),
            "PDF output should start with the %PDF- header"
        );
    }

    #[test]
    fn renders_nonempty_with_text() {
        let (doc, fonts) = setup();
        let bytes = render_to_pdf(&doc, &fonts).expect("rendering should succeed");

        assert!(
            bytes.len() > 1000,
            "PDF output with embedded font should be more than 1000 bytes, got {}",
            bytes.len()
        );
    }
}
