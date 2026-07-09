//! Paints an IR `Document`'s layout tree to PDF bytes using krilla.

use std::collections::HashMap;
use std::sync::Arc;

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect as KRect, Size as KSize, Transform as KTransform};
use krilla::image::Image as KrillaImage;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::surface::Surface;
use krilla::text::{Font, TextDirection};
use krilla::Document as KrillaDocument;

use pdf2html_core::node::{Document, NodeId, NodeKind};
use pdf2html_core::style::{BorderStyle, Color, ComputedStyles};
use pdf2html_layout::block::layout_document;
use pdf2html_layout::inline::layout_inline_content;
use pdf2html_layout::tree::{LayoutBox, LayoutBoxId, LayoutTree};
use pdf2html_text::{FontContext, FontId};

use crate::error::RenderError;
use crate::images::{ImageFormat, ImageStore};

/// CSS pixels are defined as 96 per inch; PDF points are 72 per inch.
const PX_TO_PT: f32 = 0.75;
/// A4 page width in PDF points.
const A4_WIDTH_PT: f32 = 595.28;
/// A4 page height in PDF points.
const A4_HEIGHT_PT: f32 = 841.89;

/// Lay out `doc` and paint the resulting layout tree across as many A4 pages
/// as needed, returning PDF bytes.
pub fn render_to_pdf(
    doc: &Document,
    fonts: &FontContext,
    images: &ImageStore,
) -> Result<Vec<u8>, RenderError> {
    let pm = doc.page_margins;
    let full_width_px = A4_WIDTH_PT / PX_TO_PT;
    let full_height_px = A4_HEIGHT_PT / PX_TO_PT;
    let content_width_px = full_width_px - pm.left - pm.right;
    let content_height_px = full_height_px - pm.top - pm.bottom;

    let layout = layout_document(doc, content_width_px, fonts, Some(content_height_px));

    let total_height_px = layout.get(layout.root).content_rect.height;
    let num_pages = ((total_height_px / content_height_px).ceil() as usize).max(1);

    let thead_boxes = find_thead_boxes(doc, &layout);

    let mut krilla_doc = KrillaDocument::new();
    let mut font_cache: HashMap<FontId, Font> = HashMap::new();

    for page_idx in 0..num_pages {
        let y_offset_px = page_idx as f32 * content_height_px - pm.top;
        let page_settings = PageSettings::from_wh(A4_WIDTH_PT, A4_HEIGHT_PT)
            .ok_or_else(|| RenderError::RenderFailed("invalid A4 page size".to_string()))?;
        let mut page = krilla_doc.start_page_with(page_settings);
        {
            let mut surface = page.surface();
            let clip_bottom = full_height_px - pm.bottom;
            paint_box(
                &mut surface,
                doc,
                &layout,
                layout.root,
                fonts,
                &mut font_cache,
                images,
                y_offset_px,
                clip_bottom,
                pm.left,
            )?;

            if page_idx > 0 {
                for &thead_id in &thead_boxes {
                    let thead = layout.get(thead_id);
                    let thead_y = thead.border_rect.y;
                    let thead_height = thead.border_rect.height;
                    let table_top_page = ((thead_y + pm.top) / content_height_px) as usize;
                    let table_bottom_y = find_table_bottom(doc, &layout, thead_id);
                    let table_bottom_page =
                        ((table_bottom_y + pm.top) / content_height_px) as usize;

                    if page_idx > table_top_page && page_idx <= table_bottom_page {
                        let thead_paint_offset = thead_y - pm.top;
                        if let Some(rect) =
                            px_rect_to_pt(0.0, 0.0, full_width_px, thead_height + pm.top)
                        {
                            fill_rect(&mut surface, rect, Color::WHITE);
                        }
                        paint_box(
                            &mut surface,
                            doc,
                            &layout,
                            thead_id,
                            fonts,
                            &mut font_cache,
                            images,
                            thead_paint_offset,
                            full_height_px,
                            pm.left,
                        )?;
                    }
                }
            }

            paint_page_number(
                &mut surface,
                page_idx + 1,
                num_pages,
                full_width_px,
                full_height_px,
                fonts,
                &mut font_cache,
            )?;

            surface.finish();
        }
        page.finish();
    }

    krilla_doc
        .finish()
        .map_err(|e| RenderError::RenderFailed(format!("{e:?}")))
}

fn find_thead_boxes(doc: &Document, layout: &LayoutTree) -> Vec<LayoutBoxId> {
    let mut result = Vec::new();
    collect_thead_boxes(doc, layout, layout.root, &mut result);
    result
}

fn collect_thead_boxes(
    doc: &Document,
    layout: &LayoutTree,
    box_id: LayoutBoxId,
    result: &mut Vec<LayoutBoxId>,
) {
    let lb = layout.get(box_id);
    if matches!(&doc.node(lb.node_id).kind, NodeKind::Element { tag, .. } if tag == "thead") {
        result.push(box_id);
    }
    for &child_id in &lb.children {
        collect_thead_boxes(doc, layout, child_id, result);
    }
}

fn find_table_bottom(doc: &Document, layout: &LayoutTree, thead_id: LayoutBoxId) -> f32 {
    let thead = layout.get(thead_id);
    let thead_node = thead.node_id;
    let table_node = doc.parent(thead_node);
    if let Some(table_node) = table_node {
        let root = layout.root;
        if let Some(bottom) = find_box_bottom_for_node(layout, root, table_node) {
            return bottom;
        }
    }
    thead.border_rect.y + thead.border_rect.height
}

fn find_box_bottom_for_node(
    layout: &LayoutTree,
    box_id: LayoutBoxId,
    node_id: NodeId,
) -> Option<f32> {
    let lb = layout.get(box_id);
    if lb.node_id == node_id {
        return Some(lb.border_rect.y + lb.border_rect.height);
    }
    for &child_id in &lb.children {
        if let Some(bottom) = find_box_bottom_for_node(layout, child_id, node_id) {
            return Some(bottom);
        }
    }
    None
}

fn paint_page_number(
    surface: &mut Surface<'_>,
    page_num: usize,
    total_pages: usize,
    page_width_px: f32,
    page_height_px: f32,
    fonts: &FontContext,
    font_cache: &mut HashMap<FontId, Font>,
) -> Result<(), RenderError> {
    let text = format!("Page {} of {}", page_num, total_pages);
    let font_size = 10.0_f32;
    let font_id = fonts
        .match_font("sans-serif", 400, pdf2html_core::style::FontStyle::Normal)
        .or_else(|| {
            if fonts.font_count() > 0 {
                Some(FontId(0))
            } else {
                None
            }
        });
    let font_id = match font_id {
        Some(id) => id,
        None => return Ok(()),
    };
    let font = get_or_load_font(fonts, font_id, font_cache)?;
    let text_width = fonts.measure_text(font_id, &text, font_size).width;
    let x_px = (page_width_px - text_width) / 2.0;
    let y_px = page_height_px - 20.0;

    surface.set_fill(Some(Fill {
        paint: rgb::Color::new(128, 128, 128).into(),
        opacity: NormalizedF32::new(1.0).unwrap_or(NormalizedF32::ONE),
        rule: Default::default(),
    }));
    surface.draw_text(
        Point::from_xy(x_px * PX_TO_PT, y_px * PX_TO_PT),
        font,
        font_size * PX_TO_PT,
        &text,
        false,
        TextDirection::Auto,
    );
    Ok(())
}

/// Recursively paint a single layout box (background, border, and any inline
/// text content), then recurse into its children. `y_offset_px` shifts the
/// document coordinate space so that only the current page's slice is visible.
/// `clip_bottom_px` is the page-coordinate y below which content is not painted
/// (typically `full_height - bottom_margin`).
#[allow(clippy::too_many_arguments)]
fn paint_box(
    surface: &mut Surface<'_>,
    doc: &Document,
    layout: &LayoutTree,
    box_id: LayoutBoxId,
    fonts: &FontContext,
    font_cache: &mut HashMap<FontId, Font>,
    images: &ImageStore,
    y_offset_px: f32,
    clip_bottom_px: f32,
    x_offset_px: f32,
) -> Result<(), RenderError> {
    let lb = layout.get(box_id);

    let box_top = lb.border_rect.y - y_offset_px;
    let box_bottom = box_top + lb.border_rect.height;
    if box_bottom < 0.0 || box_top > clip_bottom_px {
        return Ok(());
    }

    let node = doc.node(lb.node_id);

    if let Some(styles) = node.kind.styles() {
        paint_background_and_border(surface, lb, styles, y_offset_px, x_offset_px);

        let has_inline_content = doc.children(lb.node_id).iter().any(|&id| {
            let n = doc.node(id);
            matches!(n.kind, NodeKind::Text { .. })
                || n.kind
                    .styles()
                    .map(|s| {
                        s.display == pdf2html_core::style::Display::Inline
                            || s.display == pdf2html_core::style::Display::InlineBlock
                    })
                    .unwrap_or(false)
        });

        if lb.children.is_empty() && has_inline_content {
            paint_text(
                surface,
                doc,
                lb,
                fonts,
                font_cache,
                y_offset_px,
                x_offset_px,
            )?;
        }
    }

    // Draw images and SVGs for replaced elements.
    if let NodeKind::Element {
        tag, attributes, ..
    } = &doc.node(lb.node_id).kind
    {
        let image_key = match tag.as_str() {
            "img" => attributes.get("src").cloned(),
            "svg" => Some(format!("__svg_{}", lb.node_id.0)),
            _ => None,
        };

        if let Some(key) = image_key {
            if let Some(loaded) = images.get(&key) {
                let x_pt = (lb.content_rect.x + x_offset_px) * PX_TO_PT;
                let y_pt = (lb.content_rect.y - y_offset_px) * PX_TO_PT;
                let w_pt = lb.content_rect.width * PX_TO_PT;
                let h_pt = lb.content_rect.height * PX_TO_PT;

                draw_loaded_image(surface, loaded, x_pt, y_pt, w_pt, h_pt);
            }
        }
    }

    for &child_id in &lb.children {
        paint_box(
            surface,
            doc,
            layout,
            child_id,
            fonts,
            font_cache,
            images,
            y_offset_px,
            clip_bottom_px,
            x_offset_px,
        )?;
    }

    Ok(())
}

/// Paint the background color (over the border box) and any visible border
/// edges for a layout box.
fn paint_background_and_border(
    surface: &mut Surface<'_>,
    lb: &LayoutBox,
    styles: &ComputedStyles,
    y_offset_px: f32,
    x_offset_px: f32,
) {
    let background = styles.color.background_color;
    let (tl, tr, br, bl) =
        resolve_border_radii(styles, lb.border_rect.width, lb.border_rect.height);
    let has_radius = tl > 0.0 || tr > 0.0 || br > 0.0 || bl > 0.0;

    if background.a > 0.0 {
        let bx = (lb.border_rect.x + x_offset_px) * PX_TO_PT;
        let by = (lb.border_rect.y - y_offset_px) * PX_TO_PT;
        let bw = lb.border_rect.width * PX_TO_PT;
        let bh = lb.border_rect.height * PX_TO_PT;

        let path = if has_radius {
            if lb.border_rect.width <= 0.0 || lb.border_rect.height <= 0.0 {
                None
            } else {
                rounded_rect_path(
                    bx,
                    by,
                    bw,
                    bh,
                    tl * PX_TO_PT,
                    tr * PX_TO_PT,
                    br * PX_TO_PT,
                    bl * PX_TO_PT,
                )
            }
        } else {
            px_rect_to_pt(
                lb.border_rect.x + x_offset_px,
                lb.border_rect.y - y_offset_px,
                lb.border_rect.width,
                lb.border_rect.height,
            )
            .and_then(|rect| {
                let mut builder = PathBuilder::new();
                builder.push_rect(rect);
                builder.finish()
            })
        };

        if let Some(path) = path {
            surface.set_fill(Some(Fill {
                paint: rgb::Color::new(background.r, background.g, background.b).into(),
                opacity: NormalizedF32::new(background.a.clamp(0.0, 1.0))
                    .unwrap_or(NormalizedF32::ONE),
                rule: Default::default(),
            }));
            surface.draw_path(&path);
        }
    }

    let border = &styles.border;
    let bw = styles.box_model.border_width;

    if has_radius {
        // Stroke the rounded rect path for borders instead of drawing
        // 4 separate rectangular sides.
        let has_border = (border.top_style != BorderStyle::None && bw.top > 0.0)
            || (border.right_style != BorderStyle::None && bw.right > 0.0)
            || (border.bottom_style != BorderStyle::None && bw.bottom > 0.0)
            || (border.left_style != BorderStyle::None && bw.left > 0.0);

        if has_border {
            let stroke_width = bw.top.max(bw.right).max(bw.bottom).max(bw.left);
            let color = if border.top_style != BorderStyle::None {
                border.top_color
            } else if border.right_style != BorderStyle::None {
                border.right_color
            } else if border.bottom_style != BorderStyle::None {
                border.bottom_color
            } else {
                border.left_color
            };

            // Inset the stroke path by half the stroke width so the
            // stroke aligns with the outer edge of the border box.
            let inset = stroke_width / 2.0;
            let sx = (lb.border_rect.x + x_offset_px + inset) * PX_TO_PT;
            let sy = (lb.border_rect.y - y_offset_px + inset) * PX_TO_PT;
            let sw = (lb.border_rect.width - stroke_width).max(0.0) * PX_TO_PT;
            let sh = (lb.border_rect.height - stroke_width).max(0.0) * PX_TO_PT;

            let inset_tl = (tl - inset).max(0.0) * PX_TO_PT;
            let inset_tr = (tr - inset).max(0.0) * PX_TO_PT;
            let inset_br = (br - inset).max(0.0) * PX_TO_PT;
            let inset_bl = (bl - inset).max(0.0) * PX_TO_PT;

            if let Some(path) =
                rounded_rect_path(sx, sy, sw, sh, inset_tl, inset_tr, inset_br, inset_bl)
            {
                surface.set_fill(None);
                surface.set_stroke(Some(Stroke {
                    paint: rgb::Color::new(color.r, color.g, color.b).into(),
                    width: stroke_width * PX_TO_PT,
                    opacity: NormalizedF32::new(color.a.clamp(0.0, 1.0))
                        .unwrap_or(NormalizedF32::ONE),
                    ..Default::default()
                }));
                surface.draw_path(&path);
                surface.set_stroke(None);
            }
        }
    } else {
        let padding_rect = lb.padding_rect;
        let border_rect = lb.border_rect;

        paint_border_side(
            surface,
            border.top_style,
            border.top_color,
            border_rect.x + x_offset_px,
            border_rect.y - y_offset_px,
            border_rect.width,
            bw.top,
        );
        paint_border_side(
            surface,
            border.bottom_style,
            border.bottom_color,
            border_rect.x + x_offset_px,
            border_rect.y + border_rect.height - bw.bottom - y_offset_px,
            border_rect.width,
            bw.bottom,
        );
        paint_border_side(
            surface,
            border.left_style,
            border.left_color,
            border_rect.x + x_offset_px,
            padding_rect.y - y_offset_px,
            bw.left,
            padding_rect.height,
        );
        paint_border_side(
            surface,
            border.right_style,
            border.right_color,
            padding_rect.x + padding_rect.width + x_offset_px,
            padding_rect.y - y_offset_px,
            bw.right,
            padding_rect.height,
        );
    }
}

/// Resolve the four `border-radius` corners (top-left, top-right,
/// bottom-right, bottom-left) to PDF-space px values, clamped so that
/// opposite radii never overlap (mirroring the CSS spec's clamping rule via a
/// simple per-corner cap at half of the box's shorter side).
fn resolve_border_radii(
    styles: &ComputedStyles,
    box_width: f32,
    box_height: f32,
) -> (f32, f32, f32, f32) {
    let basis = box_width.min(box_height);
    let max_r = basis / 2.0;

    let tl = styles
        .border_radius
        .top_left
        .resolve(basis)
        .unwrap_or(0.0)
        .clamp(0.0, max_r.max(0.0));
    let tr = styles
        .border_radius
        .top_right
        .resolve(basis)
        .unwrap_or(0.0)
        .clamp(0.0, max_r.max(0.0));
    let br = styles
        .border_radius
        .bottom_right
        .resolve(basis)
        .unwrap_or(0.0)
        .clamp(0.0, max_r.max(0.0));
    let bl = styles
        .border_radius
        .bottom_left
        .resolve(basis)
        .unwrap_or(0.0)
        .clamp(0.0, max_r.max(0.0));

    (tl, tr, br, bl)
}

/// Build a rounded-rectangle path (in PDF points) with independently
/// specified corner radii, approximating each quarter-circle arc with a
/// single cubic Bézier curve (the standard `k ≈ 0.5523` constant).
#[allow(clippy::too_many_arguments)]
fn rounded_rect_path(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    tl: f32,
    tr: f32,
    br: f32,
    bl: f32,
) -> Option<krilla::geom::Path> {
    const K: f32 = 0.552_284_8;

    let mut pb = PathBuilder::new();
    pb.move_to(x + tl, y);

    // Top edge → top-right corner.
    pb.line_to(x + w - tr, y);
    if tr > 0.0 {
        pb.cubic_to(
            x + w - tr * (1.0 - K),
            y,
            x + w,
            y + tr * (1.0 - K),
            x + w,
            y + tr,
        );
    }

    // Right edge → bottom-right corner.
    pb.line_to(x + w, y + h - br);
    if br > 0.0 {
        pb.cubic_to(
            x + w,
            y + h - br * (1.0 - K),
            x + w - br * (1.0 - K),
            y + h,
            x + w - br,
            y + h,
        );
    }

    // Bottom edge → bottom-left corner.
    pb.line_to(x + bl, y + h);
    if bl > 0.0 {
        pb.cubic_to(
            x + bl * (1.0 - K),
            y + h,
            x,
            y + h - bl * (1.0 - K),
            x,
            y + h - bl,
        );
    }

    // Left edge → top-left corner.
    pb.line_to(x, y + tl);
    if tl > 0.0 {
        pb.cubic_to(x, y + tl * (1.0 - K), x + tl * (1.0 - K), y, x + tl, y);
    }

    pb.close();
    pb.finish()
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
    y_offset_px: f32,
    x_offset_px: f32,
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

            let ascent = fonts.line_metrics(run.font_id, run.font_size).ascent;
            let x_px = lb.content_rect.x + run.x + x_offset_px;
            let y_px = lb.content_rect.y + line.y + ascent - y_offset_px;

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

/// Draw a loaded image (raster or SVG) at the given position and size in PDF
/// points. SVGs are rasterized via resvg first.
fn draw_loaded_image(
    surface: &mut Surface<'_>,
    loaded: &crate::images::LoadedImage,
    x_pt: f32,
    y_pt: f32,
    w_pt: f32,
    h_pt: f32,
) {
    match loaded.format {
        ImageFormat::Svg => {
            draw_svg_image(surface, &loaded.data, x_pt, y_pt, w_pt, h_pt);
        }
        ImageFormat::Png => {
            if let Ok(image) = KrillaImage::from_png(loaded.data.clone().into(), false) {
                draw_krilla_image(surface, image, x_pt, y_pt, w_pt, h_pt);
            }
        }
        ImageFormat::Jpeg => {
            if let Ok(image) = KrillaImage::from_jpeg(loaded.data.clone().into(), false) {
                draw_krilla_image(surface, image, x_pt, y_pt, w_pt, h_pt);
            }
        }
        ImageFormat::WebP => {
            if let Ok(image) = KrillaImage::from_webp(loaded.data.clone().into(), false) {
                draw_krilla_image(surface, image, x_pt, y_pt, w_pt, h_pt);
            }
        }
    }
}

/// Draw a krilla `Image` on the surface at the given position and size (in
/// PDF points). A push_transform positions the image, then draw_image renders
/// it.
fn draw_krilla_image(
    surface: &mut Surface<'_>,
    image: KrillaImage,
    x_pt: f32,
    y_pt: f32,
    w_pt: f32,
    h_pt: f32,
) {
    if let Some(size) = KSize::from_wh(w_pt, h_pt) {
        let transform = KTransform::from_translate(x_pt, y_pt);
        surface.push_transform(&transform);
        surface.draw_image(image, size);
        surface.pop();
    }
}

/// Rasterize an SVG string via resvg/tiny-skia and draw it as a PNG image.
fn draw_svg_image(
    surface: &mut Surface<'_>,
    svg_data: &[u8],
    x_pt: f32,
    y_pt: f32,
    w_pt: f32,
    h_pt: f32,
) {
    let svg_str = match std::str::from_utf8(svg_data) {
        Ok(s) => s,
        Err(_) => return,
    };

    let opt = resvg::usvg::Options::default();
    let tree = match resvg::usvg::Tree::from_str(svg_str, &opt) {
        Ok(t) => t,
        Err(_) => return,
    };

    let svg_size = tree.size();
    let pixel_w = svg_size.width().ceil() as u32;
    let pixel_h = svg_size.height().ceil() as u32;
    if pixel_w == 0 || pixel_h == 0 {
        return;
    }

    let mut pixmap = match tiny_skia::Pixmap::new(pixel_w, pixel_h) {
        Some(p) => p,
        None => return,
    };

    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());

    let rgba_data = pixmap.data().to_vec();
    // Premultiplied alpha from tiny-skia needs to be un-premultiplied for
    // krilla's from_rgba8 which expects straight alpha.
    let unpremultiplied = unpremultiply_rgba(&rgba_data);
    let image = KrillaImage::from_rgba8(unpremultiplied, pixel_w, pixel_h);
    draw_krilla_image(surface, image, x_pt, y_pt, w_pt, h_pt);
}

/// Convert premultiplied-alpha RGBA pixels to straight-alpha RGBA.
fn unpremultiply_rgba(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks_exact(4) {
        let (r, g, b, a) = (chunk[0], chunk[1], chunk[2], chunk[3]);
        if a == 0 {
            out.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let af = a as f32 / 255.0;
            out.push((r as f32 / af).round().min(255.0) as u8);
            out.push((g as f32 / af).round().min(255.0) as u8);
            out.push((b as f32 / af).round().min(255.0) as u8);
            out.push(a);
        }
    }
    out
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
        let bytes = render_to_pdf(&doc, &fonts, &crate::images::ImageStore::new())
            .expect("rendering should succeed");

        assert!(
            bytes.len() > 100,
            "PDF output should be more than 100 bytes"
        );
        assert!(
            bytes.starts_with(b"%PDF-"),
            "PDF output should start with the %PDF- header"
        );
    }

    #[test]
    fn renders_nonempty_with_text() {
        let (doc, fonts) = setup();
        let bytes = render_to_pdf(&doc, &fonts, &crate::images::ImageStore::new())
            .expect("rendering should succeed");

        assert!(
            bytes.len() > 1000,
            "PDF output with embedded font should be more than 1000 bytes, got {}",
            bytes.len()
        );
    }
}
