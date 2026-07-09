use pdf2html_core::geometry::Rect;
use pdf2html_core::node::{Document, NodeId, NodeKind};
use pdf2html_core::style::{ComputedStyles, Dimension, Display};
use pdf2html_text::{FontContext, FontId};

use crate::inline::layout_inline_content;
use crate::tree::{LayoutBox, LayoutBoxId, LayoutTree};

/// Lay out an entire document as a block formatting context, starting from
/// the document root, within `available_width` pixels. When
/// `page_content_height` is `Some(h)`, table rows are prevented from
/// splitting across page boundaries.
pub fn layout_document(
    doc: &Document,
    available_width: f32,
    fonts: &FontContext,
    page_content_height: Option<f32>,
) -> LayoutTree {
    let mut tree = LayoutTree::new();
    let root_node = doc.root();

    let (child_ids, inner_height) = layout_block_children(
        doc,
        root_node,
        0.0,
        0.0,
        available_width,
        &mut tree,
        fonts,
        page_content_height,
    );

    let root_box = LayoutBox {
        node_id: root_node,
        content_rect: Rect::new(0.0, 0.0, available_width, inner_height),
        padding_rect: Rect::new(0.0, 0.0, available_width, inner_height),
        border_rect: Rect::new(0.0, 0.0, available_width, inner_height),
        margin_rect: Rect::new(0.0, 0.0, available_width, inner_height),
        children: child_ids,
    };
    let root_id = tree.add_box(root_box);
    tree.root = root_id;
    tree
}

/// Lay out the block-level children of `parent_node` in a vertical block
/// formatting context, starting at `(content_x, start_y)` and constrained to
/// `available_width`. Returns the ids of the created child boxes and the
/// total content height consumed (not including any trailing margin that
/// would collapse through to an ancestor).
#[allow(clippy::too_many_arguments)]
fn layout_block_children(
    doc: &Document,
    parent_node: NodeId,
    content_x: f32,
    start_y: f32,
    available_width: f32,
    tree: &mut LayoutTree,
    fonts: &FontContext,
    page_content_height: Option<f32>,
) -> (Vec<LayoutBoxId>, f32) {
    let mut child_ids = Vec::new();
    let mut cursor_y = start_y;
    let mut prev_margin_bottom = 0.0_f32;

    for &child_node_id in doc.children(parent_node) {
        let node = doc.node(child_node_id);

        if matches!(node.kind, NodeKind::Text { .. }) {
            // Text nodes are not laid out as independent block boxes; they
            // contribute to their parent's inline content instead (handled
            // below, once we know whether the parent had any block children).
            continue;
        }

        let styles = match node.kind.styles() {
            Some(styles) => styles,
            None => continue,
        };

        if styles.display == Display::None {
            continue;
        }

        // Replaced elements: <img> and <svg> are laid out as fixed-size
        // blocks without recursing into their children.
        let is_replaced =
            matches!(&node.kind, NodeKind::Element { tag, .. } if tag == "img" || tag == "svg");
        if is_replaced {
            let intrinsic_w = match styles.size.width {
                Dimension::Px(w) => w,
                _ => 300.0,
            };
            let intrinsic_h = match styles.size.height {
                Dimension::Px(h) => h,
                _ => 150.0,
            };

            let margin = &styles.box_model.margin;
            let padding = &styles.box_model.padding;
            let border = &styles.box_model.border_width;

            // Scale to fit available width if necessary.
            let max_content_w = (available_width
                - margin.horizontal()
                - padding.horizontal()
                - border.horizontal())
            .max(0.0);
            let display_w = intrinsic_w.min(max_content_w);
            let scale = if intrinsic_w > 0.0 {
                display_w / intrinsic_w
            } else {
                1.0
            };
            let display_h = intrinsic_h * scale;

            // Collapse this box's margin-top with the previous sibling's margin-bottom.
            let collapsed_margin_top = prev_margin_bottom.max(margin.top);

            let border_y = cursor_y + collapsed_margin_top;
            let margin_rect_y = border_y - margin.top;

            let content_box_x = content_x + margin.left + border.left + padding.left;
            let padding_y = border_y + border.top;
            let content_y = padding_y + padding.top;

            let content_rect = Rect::new(content_box_x, content_y, display_w, display_h);
            let padding_rect = Rect::new(
                content_rect.x - padding.left,
                padding_y,
                display_w + padding.horizontal(),
                display_h + padding.vertical(),
            );
            let border_rect = Rect::new(
                padding_rect.x - border.left,
                border_y,
                padding_rect.width + border.horizontal(),
                padding_rect.height + border.vertical(),
            );
            let margin_rect = Rect::new(
                border_rect.x - margin.left,
                margin_rect_y,
                border_rect.width + margin.horizontal(),
                border_rect.height + margin.vertical(),
            );

            let box_id = tree.add_box(LayoutBox {
                node_id: child_node_id,
                content_rect,
                padding_rect,
                border_rect,
                margin_rect,
                children: vec![],
            });
            child_ids.push(box_id);
            cursor_y = border_rect.y + border_rect.height;
            prev_margin_bottom = margin.bottom;
            continue;
        }

        let is_table_row = matches!(&node.kind, NodeKind::Element { tag, .. } if tag == "tr");
        if is_table_row {
            let collapsed_margin_top = prev_margin_bottom.max(0.0_f32);
            let row_y = cursor_y + collapsed_margin_top;

            let cells = get_row_cells(doc, child_node_id);
            let num_cols = cells.len().max(1);
            let col_widths: Vec<f32> = vec![available_width / num_cols as f32; num_cols];
            let (cell_ids, row_height) = layout_table_row_collapsed(
                doc,
                child_node_id,
                content_x,
                row_y,
                &col_widths,
                tree,
                fonts,
                false,
            );

            let row_box = LayoutBox {
                node_id: child_node_id,
                content_rect: Rect::new(content_x, row_y, available_width, row_height),
                padding_rect: Rect::new(content_x, row_y, available_width, row_height),
                border_rect: Rect::new(content_x, row_y, available_width, row_height),
                margin_rect: Rect::new(content_x, row_y, available_width, row_height),
                children: cell_ids,
            };
            let box_id = tree.add_box(row_box);
            child_ids.push(box_id);

            cursor_y = row_y + row_height;
            prev_margin_bottom = 0.0;
            continue;
        }

        if styles.display != Display::Block {
            continue;
        }

        let is_table = matches!(&node.kind, NodeKind::Element { tag, .. } if tag == "table");

        let box_model = &styles.box_model;
        let margin = box_model.margin;
        let border = box_model.border_width;
        let padding = box_model.padding;

        // Collapse this box's margin-top with the previous sibling's margin-bottom.
        let collapsed_margin_top = prev_margin_bottom.max(margin.top);

        let border_y = cursor_y + collapsed_margin_top;
        let margin_rect_y = border_y - margin.top;

        let content_box_x = content_x + margin.left + border.left + padding.left;
        let content_available =
            (available_width - margin.horizontal() - border.horizontal() - padding.horizontal())
                .max(0.0);
        let content_width = resolve_width(styles, content_available);

        let padding_y = border_y + border.top;
        let content_y = padding_y + padding.top;

        let (grandchild_ids, inner_height) = if is_table {
            layout_table(
                doc,
                child_node_id,
                content_box_x,
                content_y,
                content_width,
                tree,
                fonts,
                page_content_height,
            )
        } else {
            layout_block_children(
                doc,
                child_node_id,
                content_box_x,
                content_y,
                content_width,
                tree,
                fonts,
                page_content_height,
            )
        };

        let content_height = match styles.size.height {
            Dimension::Px(h) => h,
            _ => inner_height,
        };

        let content_rect = Rect::new(content_box_x, content_y, content_width, content_height);
        let padding_rect = Rect::new(
            content_rect.x - padding.left,
            padding_y,
            content_rect.width + padding.horizontal(),
            content_rect.height + padding.vertical(),
        );
        let border_rect = Rect::new(
            padding_rect.x - border.left,
            border_y,
            padding_rect.width + border.horizontal(),
            padding_rect.height + border.vertical(),
        );
        let margin_rect = Rect::new(
            border_rect.x - margin.left,
            margin_rect_y,
            border_rect.width + margin.horizontal(),
            border_rect.height + margin.vertical(),
        );

        let box_id = tree.add_box(LayoutBox {
            node_id: child_node_id,
            content_rect,
            padding_rect,
            border_rect,
            margin_rect,
            children: grandchild_ids,
        });
        child_ids.push(box_id);

        cursor_y = border_rect.y + border_rect.height;
        prev_margin_bottom = margin.bottom;
    }

    let has_inline_content = doc.children(parent_node).iter().any(|&id| {
        let node = doc.node(id);
        matches!(node.kind, NodeKind::Text { .. })
            || node
                .kind
                .styles()
                .map(|s| s.display == Display::Inline || s.display == Display::InlineBlock)
                .unwrap_or(false)
    });

    let inner_total_height = if child_ids.is_empty() && has_inline_content {
        let inline_result =
            layout_inline_content(doc, parent_node, available_width, start_y, fonts);
        inline_result.total_height
    } else {
        cursor_y - start_y
    };

    (child_ids, inner_total_height)
}

/// Lay out a `<table>` element: scan all rows to compute content-proportional
/// column widths, then lay out each section (thead/tbody/tfoot) and its rows
/// using those widths. Returns the section layout box ids and total height.
#[allow(clippy::too_many_arguments)]
fn layout_table(
    doc: &Document,
    table_node: NodeId,
    table_x: f32,
    table_y: f32,
    available_width: f32,
    tree: &mut LayoutTree,
    fonts: &FontContext,
    page_content_height: Option<f32>,
) -> (Vec<LayoutBoxId>, f32) {
    let all_rows = collect_table_rows(doc, table_node);
    let num_cols = all_rows
        .iter()
        .map(|&r| get_row_cells(doc, r).len())
        .max()
        .unwrap_or(0);

    let col_widths = compute_column_widths(doc, &all_rows, num_cols, available_width, fonts);

    let mut section_ids = Vec::new();
    let mut cursor_y = table_y;
    let mut is_first_row = true;
    let mut thead_height = 0.0_f32;

    for &child_id in doc.children(table_node) {
        let node = doc.node(child_id);
        if matches!(node.kind, NodeKind::Text { .. }) {
            continue;
        }
        let styles = match node.kind.styles() {
            Some(s) => s,
            None => continue,
        };
        if styles.display == Display::None {
            continue;
        }
        let tag = match &node.kind {
            NodeKind::Element { tag, .. } => tag.as_str(),
            _ => continue,
        };

        match tag {
            "tr" => {
                let collapse_top = !is_first_row;
                cursor_y = avoid_page_break(
                    cursor_y,
                    doc,
                    child_id,
                    &col_widths,
                    fonts,
                    collapse_top,
                    thead_height,
                    page_content_height,
                );
                let (cell_ids, row_height) = layout_table_row_collapsed(
                    doc,
                    child_id,
                    table_x,
                    cursor_y,
                    &col_widths,
                    tree,
                    fonts,
                    collapse_top,
                );
                let row_box = LayoutBox {
                    node_id: child_id,
                    content_rect: Rect::new(table_x, cursor_y, available_width, row_height),
                    padding_rect: Rect::new(table_x, cursor_y, available_width, row_height),
                    border_rect: Rect::new(table_x, cursor_y, available_width, row_height),
                    margin_rect: Rect::new(table_x, cursor_y, available_width, row_height),
                    children: cell_ids,
                };
                section_ids.push(tree.add_box(row_box));
                cursor_y += row_height;
                is_first_row = false;
            }
            "thead" | "tbody" | "tfoot" => {
                let is_thead = tag == "thead";
                let section_start = cursor_y;
                let mut row_ids = Vec::new();
                for &sc_child in doc.children(child_id) {
                    if !matches!(&doc.node(sc_child).kind, NodeKind::Element { tag, .. } if tag == "tr")
                    {
                        continue;
                    }
                    let collapse_top = !is_first_row;
                    if !is_thead {
                        cursor_y = avoid_page_break(
                            cursor_y,
                            doc,
                            sc_child,
                            &col_widths,
                            fonts,
                            collapse_top,
                            thead_height,
                            page_content_height,
                        );
                    }
                    let (cell_ids, row_height) = layout_table_row_collapsed(
                        doc,
                        sc_child,
                        table_x,
                        cursor_y,
                        &col_widths,
                        tree,
                        fonts,
                        collapse_top,
                    );
                    let row_box = LayoutBox {
                        node_id: sc_child,
                        content_rect: Rect::new(table_x, cursor_y, available_width, row_height),
                        padding_rect: Rect::new(table_x, cursor_y, available_width, row_height),
                        border_rect: Rect::new(table_x, cursor_y, available_width, row_height),
                        margin_rect: Rect::new(table_x, cursor_y, available_width, row_height),
                        children: cell_ids,
                    };
                    row_ids.push(tree.add_box(row_box));
                    cursor_y += row_height;
                    is_first_row = false;
                }
                let section_height = cursor_y - section_start;
                if is_thead {
                    thead_height = section_height;
                }
                let section_box = LayoutBox {
                    node_id: child_id,
                    content_rect: Rect::new(
                        table_x,
                        section_start,
                        available_width,
                        section_height,
                    ),
                    padding_rect: Rect::new(
                        table_x,
                        section_start,
                        available_width,
                        section_height,
                    ),
                    border_rect: Rect::new(table_x, section_start, available_width, section_height),
                    margin_rect: Rect::new(table_x, section_start, available_width, section_height),
                    children: row_ids,
                };
                section_ids.push(tree.add_box(section_box));
            }
            _ => {}
        }
    }

    (section_ids, cursor_y - table_y)
}

fn collect_table_rows(doc: &Document, table_node: NodeId) -> Vec<NodeId> {
    let mut rows = Vec::new();
    for &child_id in doc.children(table_node) {
        if let NodeKind::Element { tag, .. } = &doc.node(child_id).kind {
            match tag.as_str() {
                "tr" => rows.push(child_id),
                "thead" | "tbody" | "tfoot" => {
                    for &gc in doc.children(child_id) {
                        if matches!(&doc.node(gc).kind, NodeKind::Element { tag, .. } if tag == "tr")
                        {
                            rows.push(gc);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    rows
}

fn get_row_cells(doc: &Document, row_node: NodeId) -> Vec<NodeId> {
    doc.children(row_node)
        .iter()
        .copied()
        .filter(|&id| {
            let node = doc.node(id);
            !matches!(node.kind, NodeKind::Text { .. })
                && node
                    .kind
                    .styles()
                    .map(|s| s.display != Display::None)
                    .unwrap_or(false)
        })
        .collect()
}

fn collect_text_content(doc: &Document, node_id: NodeId, out: &mut String) {
    for &child_id in doc.children(node_id) {
        match &doc.node(child_id).kind {
            NodeKind::Text { content, .. } => {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(content.trim());
            }
            NodeKind::Element { .. } => collect_text_content(doc, child_id, out),
            _ => {}
        }
    }
}

fn measure_cell_natural_width(doc: &Document, cell_node: NodeId, fonts: &FontContext) -> f32 {
    let mut text = String::new();
    collect_text_content(doc, cell_node, &mut text);

    let styles = match doc.node(cell_node).kind.styles() {
        Some(s) => s,
        None => return 0.0,
    };
    let font_size = styles.typography.font_size;
    let weight = styles.typography.font_weight;
    let style = styles.typography.font_style;

    let font_id = styles
        .typography
        .font_family
        .iter()
        .find_map(|f| fonts.match_font(f, weight, style))
        .or_else(|| {
            if fonts.font_count() > 0 {
                Some(FontId(0))
            } else {
                None
            }
        });

    let text_width = match font_id {
        Some(id) => fonts.measure_text(id, text.trim(), font_size).width,
        None => text.len() as f32 * font_size * 0.5,
    };
    let extra = styles.box_model.padding.horizontal() + styles.box_model.border_width.horizontal();
    text_width + extra
}

fn compute_column_widths(
    doc: &Document,
    rows: &[NodeId],
    num_cols: usize,
    available_width: f32,
    fonts: &FontContext,
) -> Vec<f32> {
    if num_cols == 0 {
        return Vec::new();
    }
    let mut max_widths = vec![0.0_f32; num_cols];
    for &row in rows {
        for (i, &cell) in get_row_cells(doc, row).iter().enumerate() {
            if i >= num_cols {
                break;
            }
            max_widths[i] = max_widths[i].max(measure_cell_natural_width(doc, cell, fonts));
        }
    }

    let total_natural: f32 = max_widths.iter().sum();
    if total_natural <= 0.0 {
        return vec![available_width / num_cols as f32; num_cols];
    }
    if total_natural <= available_width {
        let surplus = available_width - total_natural;
        let per_col = surplus / num_cols as f32;
        max_widths.iter().map(|w| w + per_col).collect()
    } else {
        let scale = available_width / total_natural;
        max_widths.iter().map(|w| w * scale).collect()
    }
}

fn measure_row_height(
    doc: &Document,
    row_node: NodeId,
    col_widths: &[f32],
    fonts: &FontContext,
    collapse_top: bool,
) -> f32 {
    let cells = get_row_cells(doc, row_node);
    let mut max_height = 0.0_f32;

    for (i, &cell_node_id) in cells.iter().enumerate() {
        let col_width = col_widths.get(i).copied().unwrap_or(0.0);
        let styles = match doc.node(cell_node_id).kind.styles() {
            Some(s) => s,
            None => continue,
        };

        let padding = styles.box_model.padding;
        let border = styles.box_model.border_width;
        let top_overlap = if collapse_top { border.top } else { 0.0 };
        let left_overlap = if i > 0 { border.left } else { 0.0 };
        let cell_content_width =
            (col_width - border.horizontal() - padding.horizontal() + left_overlap).max(0.0);

        let has_inline = doc.children(cell_node_id).iter().any(|&id| {
            let n = doc.node(id);
            matches!(n.kind, NodeKind::Text { .. })
                || n.kind
                    .styles()
                    .map(|s| s.display == Display::Inline || s.display == Display::InlineBlock)
                    .unwrap_or(false)
        });

        let inner_height = if has_inline {
            layout_inline_content(doc, cell_node_id, cell_content_width, 0.0, fonts).total_height
        } else {
            0.0
        };

        let content_height = match styles.size.height {
            Dimension::Px(h) => h,
            _ => inner_height,
        };

        let visible_height = content_height + padding.vertical() + border.vertical() - top_overlap;
        max_height = max_height.max(visible_height);
    }

    max_height
}

#[allow(clippy::too_many_arguments)]
fn avoid_page_break(
    cursor_y: f32,
    doc: &Document,
    row_node: NodeId,
    col_widths: &[f32],
    fonts: &FontContext,
    collapse_top: bool,
    thead_height: f32,
    page_content_height: Option<f32>,
) -> f32 {
    let ch = match page_content_height {
        Some(h) => h,
        None => return cursor_y,
    };
    let row_height = measure_row_height(doc, row_node, col_widths, fonts, collapse_top);
    if row_height >= ch {
        return cursor_y;
    }
    let current_page = (cursor_y / ch) as usize;
    let page_end = (current_page + 1) as f32 * ch;
    if cursor_y + row_height > page_end {
        page_end + thead_height
    } else {
        cursor_y
    }
}

#[allow(clippy::too_many_arguments)]
fn layout_table_row_collapsed(
    doc: &Document,
    row_node: NodeId,
    row_x: f32,
    row_y: f32,
    col_widths: &[f32],
    tree: &mut LayoutTree,
    fonts: &FontContext,
    collapse_top: bool,
) -> (Vec<LayoutBoxId>, f32) {
    let cells = get_row_cells(doc, row_node);

    // First pass: measure each cell's natural content height to find the row's
    // uniform height.
    let mut cell_content_heights: Vec<f32> = Vec::with_capacity(cells.len());
    let mut max_visible_height = 0.0_f32;

    for (i, &cell_node_id) in cells.iter().enumerate() {
        let col_width = col_widths.get(i).copied().unwrap_or(0.0);
        let styles = match doc.node(cell_node_id).kind.styles() {
            Some(s) => s,
            None => {
                cell_content_heights.push(0.0);
                continue;
            }
        };

        let padding = styles.box_model.padding;
        let border = styles.box_model.border_width;
        let top_overlap = if collapse_top { border.top } else { 0.0 };
        let left_overlap = if i > 0 { border.left } else { 0.0 };
        let cell_content_width =
            (col_width - border.horizontal() - padding.horizontal() + left_overlap).max(0.0);

        let has_inline = doc.children(cell_node_id).iter().any(|&id| {
            let n = doc.node(id);
            matches!(n.kind, NodeKind::Text { .. })
                || n.kind
                    .styles()
                    .map(|s| s.display == Display::Inline || s.display == Display::InlineBlock)
                    .unwrap_or(false)
        });

        let inner_height = if has_inline {
            layout_inline_content(doc, cell_node_id, cell_content_width, 0.0, fonts).total_height
        } else {
            let (_, h) = layout_block_children(
                doc,
                cell_node_id,
                0.0,
                0.0,
                cell_content_width,
                tree,
                fonts,
                None,
            );
            h
        };

        let content_height = match styles.size.height {
            Dimension::Px(h) => h,
            _ => inner_height,
        };

        let natural_border_height = content_height + padding.vertical() + border.vertical();
        let visible_height = natural_border_height - top_overlap;
        max_visible_height = max_visible_height.max(visible_height);
        cell_content_heights.push(content_height);
    }

    // Second pass: create layout boxes with uniform row height.
    let mut cell_ids = Vec::new();
    let mut x_offset = 0.0_f32;

    for (i, &cell_node_id) in cells.iter().enumerate() {
        let col_width = col_widths.get(i).copied().unwrap_or(0.0);
        let styles = match doc.node(cell_node_id).kind.styles() {
            Some(s) => s,
            None => {
                x_offset += col_width;
                continue;
            }
        };

        let padding = styles.box_model.padding;
        let border = styles.box_model.border_width;
        let top_overlap = if collapse_top { border.top } else { 0.0 };
        let left_overlap = if i > 0 { border.left } else { 0.0 };

        let cell_border_x = row_x + x_offset - left_overlap;
        let cell_border_y = row_y - top_overlap;
        let cell_padding_x = cell_border_x + border.left;
        let cell_padding_y = cell_border_y + border.top;
        let cell_content_x = cell_padding_x + padding.left;
        let cell_content_y = cell_padding_y + padding.top;
        let cell_content_width =
            (col_width - border.horizontal() - padding.horizontal() + left_overlap).max(0.0);

        let content_height = cell_content_heights[i];
        let uniform_border_height = max_visible_height + top_overlap;
        let uniform_padding_height = uniform_border_height - border.vertical();

        let content_rect = Rect::new(
            cell_content_x,
            cell_content_y,
            cell_content_width,
            content_height,
        );
        let padding_rect = Rect::new(
            cell_padding_x,
            cell_padding_y,
            cell_content_width + padding.horizontal(),
            uniform_padding_height,
        );
        let border_rect = Rect::new(
            cell_border_x,
            cell_border_y,
            col_width + left_overlap,
            uniform_border_height,
        );

        cell_ids.push(tree.add_box(LayoutBox {
            node_id: cell_node_id,
            content_rect,
            padding_rect,
            border_rect,
            margin_rect: border_rect,
            children: Vec::new(),
        }));

        x_offset += col_width;
    }

    (cell_ids, max_visible_height)
}

/// Resolve a block's content-box width against the width available from its
/// containing block, per the CSS block-width algorithm (simplified):
/// `Auto` fills the available space, `Px` is clamped to the available space,
/// and `Percent` is a fraction of the available space.
fn resolve_width(styles: &ComputedStyles, available: f32) -> f32 {
    match styles.size.width {
        Dimension::Auto => available,
        Dimension::Px(w) => w.min(available),
        Dimension::Percent(p) => available * p / 100.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf2html_core::geometry::Sides;
    use pdf2html_core::node::NodeKind;

    /// Build a `Document` whose root has a single `div` child with the given
    /// width, margin, and padding (border defaults to zero, height auto).
    fn make_doc_with_block(width: Dimension, margin: Sides, padding: Sides) -> Document {
        let mut doc = Document::new();
        let root = doc.root();
        let styles = ComputedStyles {
            display: Display::Block,
            size: pdf2html_core::style::SizeProps {
                width,
                height: Dimension::Auto,
            },
            box_model: pdf2html_core::style::BoxModel {
                margin,
                padding,
                border_width: Sides::default(),
            },
            ..Default::default()
        };
        doc.add_node(
            NodeKind::Element {
                tag: "div".to_string(),
                attributes: Default::default(),
                styles,
            },
            Some(root),
        );
        doc
    }

    /// Build a `Document` whose root has two `div` children, each with a
    /// fixed height and the given margins.
    fn make_doc_with_two_blocks(
        first_height: f32,
        first_margin: Sides,
        second_height: f32,
        second_margin: Sides,
    ) -> Document {
        let mut doc = Document::new();
        let root = doc.root();

        for (height, margin) in [(first_height, first_margin), (second_height, second_margin)] {
            let styles = ComputedStyles {
                display: Display::Block,
                size: pdf2html_core::style::SizeProps {
                    width: Dimension::Auto,
                    height: Dimension::Px(height),
                },
                box_model: pdf2html_core::style::BoxModel {
                    margin,
                    padding: Sides::default(),
                    border_width: Sides::default(),
                },
                ..Default::default()
            };
            doc.add_node(
                NodeKind::Element {
                    tag: "div".to_string(),
                    attributes: Default::default(),
                    styles,
                },
                Some(root),
            );
        }
        doc
    }

    #[test]
    fn single_block_fills_available_width() {
        let doc = make_doc_with_block(Dimension::Auto, Sides::default(), Sides::default());
        let tree = layout_document(&doc, 800.0, &FontContext::new(), None);

        let root = tree.get(tree.root);
        assert_eq!(root.children.len(), 1);
        let child = tree.get(root.children[0]);
        assert_eq!(child.content_rect.width, 800.0);
    }

    #[test]
    fn block_with_fixed_width() {
        let doc = make_doc_with_block(Dimension::Px(400.0), Sides::default(), Sides::default());
        let tree = layout_document(&doc, 800.0, &FontContext::new(), None);

        let root = tree.get(tree.root);
        let child = tree.get(root.children[0]);
        assert_eq!(child.content_rect.width, 400.0);
    }

    #[test]
    fn block_with_padding() {
        let doc = make_doc_with_block(Dimension::Auto, Sides::default(), Sides::all(20.0));
        let tree = layout_document(&doc, 800.0, &FontContext::new(), None);

        let root = tree.get(tree.root);
        let child = tree.get(root.children[0]);
        assert_eq!(child.content_rect.width, 760.0);
        assert_eq!(child.padding_rect.width, 800.0);
        assert_eq!(child.content_rect.x, 20.0);
    }

    #[test]
    fn two_blocks_stack_vertically() {
        let doc = make_doc_with_two_blocks(50.0, Sides::default(), 50.0, Sides::default());
        let tree = layout_document(&doc, 800.0, &FontContext::new(), None);

        let root = tree.get(tree.root);
        assert_eq!(root.children.len(), 2);
        let first = tree.get(root.children[0]);
        let second = tree.get(root.children[1]);
        assert_eq!(first.content_rect.y, 0.0);
        assert_eq!(second.content_rect.y, 50.0);
    }

    #[test]
    fn margin_collapsing_adjacent_blocks() {
        let first_margin = Sides {
            top: 0.0,
            right: 0.0,
            bottom: 20.0,
            left: 0.0,
        };
        let second_margin = Sides {
            top: 30.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        };
        let doc = make_doc_with_two_blocks(50.0, first_margin, 50.0, second_margin);
        let tree = layout_document(&doc, 800.0, &FontContext::new(), None);

        let root = tree.get(tree.root);
        let first = tree.get(root.children[0]);
        let second = tree.get(root.children[1]);
        assert_eq!(first.content_rect.y, 0.0);
        // Margins collapse: max(20, 30) = 30, not 20 + 30 = 50.
        assert_eq!(second.content_rect.y, 80.0);
    }
}
