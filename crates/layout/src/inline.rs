use pdf2html_core::node::{Document, NodeId, NodeKind};
use pdf2html_core::style::Display;
use pdf2html_text::{FontContext, FontId};

/// A single line of laid-out inline text, positioned within its containing
/// block at `y` (relative to the block's content box).
#[derive(Debug)]
pub struct LineBox {
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub runs: Vec<TextRun>,
}

/// A contiguous run of text (currently always a single word) placed on a
/// `LineBox` at horizontal offset `x`.
#[derive(Debug)]
pub struct TextRun {
    pub node_id: NodeId,
    pub text: String,
    pub x: f32,
    pub width: f32,
    pub font_id: FontId,
    pub font_size: f32,
}

/// The result of laying out the inline (text) content of a single block
/// container.
#[derive(Debug)]
pub struct InlineResult {
    pub lines: Vec<LineBox>,
    pub total_height: f32,
}

impl InlineResult {
    fn empty() -> Self {
        Self {
            lines: Vec::new(),
            total_height: 0.0,
        }
    }
}

/// Lay out the inline (text) children of `parent_id` using greedy
/// word-by-word line-breaking, wrapping at `available_width`. Lines are
/// stacked starting at `start_y` (relative to the containing block).
pub fn layout_inline_content(
    doc: &Document,
    parent_id: NodeId,
    available_width: f32,
    start_y: f32,
    fonts: &FontContext,
) -> InlineResult {
    let styles = match doc.node(parent_id).kind.styles() {
        Some(styles) => styles,
        None => return InlineResult::empty(),
    };

    let font_size = styles.typography.font_size;
    let line_height = styles.typography.line_height;
    let weight = styles.typography.font_weight;
    let style = styles.typography.font_style;

    let font_id = styles
        .typography
        .font_family
        .iter()
        .find_map(|family| fonts.match_font(family, weight, style))
        .or_else(|| {
            if fonts.font_count() > 0 {
                Some(FontId(0))
            } else {
                None
            }
        });

    let font_id = match font_id {
        Some(id) => id,
        None => return InlineResult::empty(),
    };

    let mut words: Vec<(NodeId, &str)> = Vec::new();
    collect_inline_words(doc, parent_id, &mut words);

    if words.is_empty() {
        return InlineResult::empty();
    }

    let space_width = fonts.measure_char(font_id, ' ', font_size);

    let mut lines: Vec<LineBox> = Vec::new();
    let mut current_runs: Vec<TextRun> = Vec::new();
    let mut current_x = 0.0_f32;
    let mut current_line_width = 0.0_f32;

    for (node_id, word) in words {
        let word_width = fonts.measure_text(font_id, word, font_size).width;

        if current_x + word_width > available_width && !current_runs.is_empty() {
            lines.push(LineBox {
                y: start_y + lines.len() as f32 * line_height,
                width: current_line_width,
                height: line_height,
                runs: std::mem::take(&mut current_runs),
            });
            current_x = 0.0;
        }

        current_runs.push(TextRun {
            node_id,
            text: word.to_string(),
            x: current_x,
            width: word_width,
            font_id,
            font_size,
        });

        current_x += word_width + space_width;
        current_line_width = current_x - space_width;
    }

    if !current_runs.is_empty() {
        lines.push(LineBox {
            y: start_y + lines.len() as f32 * line_height,
            width: current_line_width,
            height: line_height,
            runs: current_runs,
        });
    }

    let total_height = lines.len() as f32 * line_height;

    InlineResult {
        lines,
        total_height,
    }
}

fn collect_inline_words<'a>(
    doc: &'a Document,
    parent_id: NodeId,
    words: &mut Vec<(NodeId, &'a str)>,
) {
    for &child_id in doc.children(parent_id) {
        let node = doc.node(child_id);
        match &node.kind {
            NodeKind::Text { content, .. } => {
                for word in content.split_whitespace() {
                    words.push((child_id, word));
                }
            }
            NodeKind::Element { .. } => {
                if let Some(styles) = node.kind.styles() {
                    if styles.display == Display::Inline || styles.display == Display::InlineBlock {
                        collect_inline_words(doc, child_id, words);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf2html_core::style::{ComputedStyles, FontStyle};
    use std::path::Path;

    fn test_font_ctx() -> (FontContext, FontId) {
        let mut ctx = FontContext::new();
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/Roboto-Regular.ttf");
        let id = ctx.load_font_file(&path).expect("test font should load");
        (ctx, id)
    }

    /// Build a `Document` whose root has a single element child (with the
    /// given typography) containing one text node with `content`.
    fn make_doc_with_text(content: &str) -> (Document, NodeId) {
        let mut doc = Document::new();
        let root = doc.root();

        let styles = ComputedStyles {
            typography: pdf2html_core::style::TypographyProps {
                font_family: vec!["Roboto".to_string()],
                font_size: 16.0,
                font_weight: 400,
                font_style: FontStyle::Normal,
                ..Default::default()
            },
            ..Default::default()
        };

        let parent = doc.add_node(
            NodeKind::Element {
                tag: "p".to_string(),
                attributes: Default::default(),
                styles,
            },
            Some(root),
        );

        doc.add_node(
            NodeKind::Text {
                content: content.to_string(),
                styles: ComputedStyles::default(),
            },
            Some(parent),
        );

        (doc, parent)
    }

    #[test]
    fn single_word_fits_on_one_line() {
        let (ctx, _id) = test_font_ctx();
        let (doc, parent) = make_doc_with_text("Hello");

        let result = layout_inline_content(&doc, parent, 800.0, 0.0, &ctx);

        assert_eq!(result.lines.len(), 1);
        let line = &result.lines[0];
        assert!(line.width > 0.0);
        assert!(line.width < 800.0);
    }

    #[test]
    fn long_text_wraps_to_multiple_lines() {
        let (ctx, _id) = test_font_ctx();
        let sentence = "The quick brown fox jumps over the lazy dog while the sun sets slowly behind the distant mountains";
        let (doc, parent) = make_doc_with_text(sentence);

        let result = layout_inline_content(&doc, parent, 100.0, 0.0, &ctx);

        assert!(result.lines.len() > 1);
    }

    #[test]
    fn total_height_is_sum_of_line_heights() {
        let (ctx, _id) = test_font_ctx();
        let words: Vec<String> = (0..100).map(|i| format!("word{i}")).collect();
        let text = words.join(" ");
        let (doc, parent) = make_doc_with_text(&text);

        let result = layout_inline_content(&doc, parent, 200.0, 0.0, &ctx);

        let expected = result.lines.len() as f32 * 19.2;
        assert!(
            (result.total_height - expected).abs() < 1.0,
            "total_height {} should be within 1.0 of {}",
            result.total_height,
            expected
        );
    }
}
