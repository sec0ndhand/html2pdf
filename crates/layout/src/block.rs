use pdf2html_core::geometry::Rect;
use pdf2html_core::node::{Document, NodeId, NodeKind};
use pdf2html_core::style::{ComputedStyles, Dimension, Display};
use pdf2html_text::FontContext;

use crate::inline::layout_inline_content;
use crate::tree::{LayoutBox, LayoutBoxId, LayoutTree};

/// Lay out an entire document as a block formatting context, starting from
/// the document root, within `available_width` pixels.
pub fn layout_document(doc: &Document, available_width: f32, fonts: &FontContext) -> LayoutTree {
    let mut tree = LayoutTree::new();
    let root_node = doc.root();

    let (child_ids, inner_height) =
        layout_block_children(doc, root_node, 0.0, 0.0, available_width, &mut tree, fonts);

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
fn layout_block_children(
    doc: &Document,
    parent_node: NodeId,
    content_x: f32,
    start_y: f32,
    available_width: f32,
    tree: &mut LayoutTree,
    fonts: &FontContext,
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
        if styles.display != Display::Block {
            // Other inline-level boxes are handled via inline layout, not as
            // independent block boxes.
            continue;
        }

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

        let (grandchild_ids, inner_height) = layout_block_children(
            doc,
            child_node_id,
            content_box_x,
            content_y,
            content_width,
            tree,
            fonts,
        );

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

    let has_text_children = doc
        .children(parent_node)
        .iter()
        .any(|&id| matches!(doc.node(id).kind, NodeKind::Text { .. }));

    let inner_total_height = if child_ids.is_empty() && has_text_children {
        let inline_result =
            layout_inline_content(doc, parent_node, available_width, start_y, fonts);
        inline_result.total_height
    } else {
        cursor_y - start_y
    };

    (child_ids, inner_total_height)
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
        let tree = layout_document(&doc, 800.0, &FontContext::new());

        let root = tree.get(tree.root);
        assert_eq!(root.children.len(), 1);
        let child = tree.get(root.children[0]);
        assert_eq!(child.content_rect.width, 800.0);
    }

    #[test]
    fn block_with_fixed_width() {
        let doc = make_doc_with_block(Dimension::Px(400.0), Sides::default(), Sides::default());
        let tree = layout_document(&doc, 800.0, &FontContext::new());

        let root = tree.get(tree.root);
        let child = tree.get(root.children[0]);
        assert_eq!(child.content_rect.width, 400.0);
    }

    #[test]
    fn block_with_padding() {
        let doc = make_doc_with_block(Dimension::Auto, Sides::default(), Sides::all(20.0));
        let tree = layout_document(&doc, 800.0, &FontContext::new());

        let root = tree.get(tree.root);
        let child = tree.get(root.children[0]);
        assert_eq!(child.content_rect.width, 760.0);
        assert_eq!(child.padding_rect.width, 800.0);
        assert_eq!(child.content_rect.x, 20.0);
    }

    #[test]
    fn two_blocks_stack_vertically() {
        let doc =
            make_doc_with_two_blocks(50.0, Sides::default(), 50.0, Sides::default());
        let tree = layout_document(&doc, 800.0, &FontContext::new());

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
        let tree = layout_document(&doc, 800.0, &FontContext::new());

        let root = tree.get(tree.root);
        let first = tree.get(root.children[0]);
        let second = tree.get(root.children[1]);
        assert_eq!(first.content_rect.y, 0.0);
        // Margins collapse: max(20, 30) = 30, not 20 + 30 = 50.
        assert_eq!(second.content_rect.y, 80.0);
    }
}
