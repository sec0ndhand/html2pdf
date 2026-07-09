use std::collections::HashMap;

use crate::error::HtmlParseError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DomNodeId(pub usize);

#[derive(Debug)]
pub struct DomNode {
    pub kind: DomNodeKind,
    pub parent: Option<DomNodeId>,
    pub children: Vec<DomNodeId>,
}

#[derive(Debug)]
pub enum DomNodeKind {
    Document,
    Element {
        tag: String,
        attributes: HashMap<String, String>,
    },
    Text {
        content: String,
    },
}

#[derive(Debug)]
pub struct DomDocument {
    nodes: Vec<DomNode>,
    root: DomNodeId,
}

impl DomDocument {
    pub fn root(&self) -> DomNodeId {
        self.root
    }

    pub fn node(&self, id: DomNodeId) -> &DomNode {
        &self.nodes[id.0]
    }

    pub fn children(&self, id: DomNodeId) -> &[DomNodeId] {
        &self.nodes[id.0].children
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

#[derive(Debug)]
pub struct ParsedHtml {
    pub dom: DomDocument,
    pub stylesheets: Vec<String>,
}

pub fn parse_html(html: &str) -> Result<ParsedHtml, HtmlParseError> {
    use html5ever::parse_document;
    use html5ever::tendril::TendrilSink;
    use markup5ever_rcdom::{Handle, NodeData, RcDom};

    let dom = parse_document(RcDom::default(), Default::default())
        .from_utf8()
        .read_from(&mut html.as_bytes())
        .map_err(|e| HtmlParseError::ParseError(e.to_string()))?;

    let mut nodes: Vec<DomNode> = Vec::new();
    let mut stylesheets: Vec<String> = Vec::new();

    fn walk(
        handle: &Handle,
        parent: Option<DomNodeId>,
        nodes: &mut Vec<DomNode>,
        stylesheets: &mut Vec<String>,
    ) -> Option<DomNodeId> {
        let kind = match &handle.data {
            NodeData::Document => Some(DomNodeKind::Document),
            NodeData::Element { name, attrs, .. } => {
                let tag = name.local.to_string();
                let mut attributes = attrs
                    .borrow()
                    .iter()
                    .map(|attr| (attr.name.local.to_string(), attr.value.to_string()))
                    .collect::<HashMap<String, String>>();

                // For <svg> elements, serialize the entire subtree to an
                // SVG XML string and store it as a synthetic attribute.
                // Children will not be recursed into.
                if tag == "svg" {
                    let markup = serialize_svg_subtree(handle);
                    attributes.insert("__svg_markup".to_string(), markup);
                }

                Some(DomNodeKind::Element { tag, attributes })
            }
            NodeData::Text { contents } => Some(DomNodeKind::Text {
                content: contents.borrow().to_string(),
            }),
            // Comments, doctypes, processing instructions: skip the node
            // itself but still recurse into children.
            _ => None,
        };

        let is_style_element = matches!(
            &kind,
            Some(DomNodeKind::Element { tag, .. }) if tag == "style"
        );
        let is_svg_element = matches!(
            &kind,
            Some(DomNodeKind::Element { tag, .. }) if tag == "svg"
        );

        let current_id = kind.map(|kind| {
            let id = DomNodeId(nodes.len());
            nodes.push(DomNode {
                kind,
                parent,
                children: Vec::new(),
            });
            id
        });

        // For a <style> element, collect all text children into a single
        // string and record it as a stylesheet.
        if is_style_element {
            let mut css = String::new();
            for child in handle.children.borrow().iter() {
                if let NodeData::Text { contents } = &child.data {
                    css.push_str(&contents.borrow());
                }
            }
            stylesheets.push(css);
        }

        // For <svg> elements, skip recursing into children — they are
        // captured in the __svg_markup attribute.
        if is_svg_element {
            return current_id;
        }

        let effective_parent = current_id.or(parent);
        for child in handle.children.borrow().iter() {
            if let Some(child_id) = walk(child, effective_parent, nodes, stylesheets) {
                if let Some(id) = current_id {
                    nodes[id.0].children.push(child_id);
                }
            }
        }

        current_id
    }

    let root = walk(&dom.document, None, &mut nodes, &mut stylesheets)
        .ok_or_else(|| HtmlParseError::ParseError("failed to build DOM root".to_string()))?;

    Ok(ParsedHtml {
        dom: DomDocument { nodes, root },
        stylesheets,
    })
}

/// Escape characters that are special in XML text content and in
/// double-quoted attribute values (`"` only matters for attributes, but
/// escaping it in text content is harmless).
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Serialize an rcdom subtree rooted at an `<svg>` element back to an SVG
/// XML string, suitable for parsing by usvg / resvg.
///
/// html5ever decodes HTML entities during parsing, so attribute values and
/// text content here are the *decoded* strings (e.g. `&amp;` becomes `&`).
/// They must be re-escaped when writing them back out, or the resulting
/// markup is not valid XML and usvg will fail to parse it.
fn serialize_svg_subtree(handle: &markup5ever_rcdom::Handle) -> String {
    use markup5ever_rcdom::NodeData;

    let mut result = String::new();
    match &handle.data {
        NodeData::Element { name, attrs, .. } => {
            let tag: &str = &name.local;
            result.push('<');
            result.push_str(tag);
            for attr in attrs.borrow().iter() {
                result.push(' ');
                result.push_str(&attr.name.local);
                result.push_str("=\"");
                result.push_str(&xml_escape(&attr.value));
                result.push('"');
            }
            // Ensure the root <svg> element has an xmlns attribute.
            if tag == "svg" {
                let has_xmlns = attrs.borrow().iter().any(|a| &*a.name.local == "xmlns");
                if !has_xmlns {
                    result.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
                }
            }
            let children = handle.children.borrow();
            if children.is_empty() {
                result.push_str("/>");
            } else {
                result.push('>');
                for child in children.iter() {
                    result.push_str(&serialize_svg_subtree(child));
                }
                result.push_str("</");
                result.push_str(tag);
                result.push('>');
            }
        }
        NodeData::Text { contents } => {
            result.push_str(&xml_escape(&contents.borrow()));
        }
        _ => {}
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recursively search the DOM for the first element with the given tag
    /// name, returning its node id.
    fn find_element(dom: &DomDocument, tag_name: &str) -> Option<DomNodeId> {
        fn search(dom: &DomDocument, id: DomNodeId, tag_name: &str) -> Option<DomNodeId> {
            if let DomNodeKind::Element { tag, .. } = &dom.node(id).kind {
                if tag == tag_name {
                    return Some(id);
                }
            }
            for &child in dom.children(id) {
                if let Some(found) = search(dom, child, tag_name) {
                    return Some(found);
                }
            }
            None
        }
        search(dom, dom.root(), tag_name)
    }

    #[test]
    fn parse_simple_paragraph() {
        let parsed = parse_html("<p>Hello</p>").expect("parse should succeed");
        let p_id = find_element(&parsed.dom, "p").expect("should find <p> element");

        let children = parsed.dom.children(p_id);
        assert_eq!(children.len(), 1);

        match &parsed.dom.node(children[0]).kind {
            DomNodeKind::Text { content } => assert_eq!(content, "Hello"),
            other => panic!("expected text node, got {other:?}"),
        }
    }

    #[test]
    fn extract_style_block() {
        let html = "<html><head><style>p { color: red; }</style></head><body></body></html>";
        let parsed = parse_html(html).expect("parse should succeed");

        assert_eq!(parsed.stylesheets.len(), 1);
        assert!(parsed.stylesheets[0].contains("color: red"));
    }

    #[test]
    fn extract_inline_style() {
        let html = r#"<p style="font-size: 20px">Hi</p>"#;
        let parsed = parse_html(html).expect("parse should succeed");
        let p_id = find_element(&parsed.dom, "p").expect("should find <p> element");

        match &parsed.dom.node(p_id).kind {
            DomNodeKind::Element { attributes, .. } => {
                assert_eq!(
                    attributes.get("style").map(String::as_str),
                    Some("font-size: 20px")
                );
            }
            other => panic!("expected element node, got {other:?}"),
        }
    }

    #[test]
    fn svg_markup_escapes_text_and_attribute_content() {
        let html = r#"<svg><text data-label="Fish &amp; &quot;Chips&quot;">Fish &amp; Chips &lt;3</text></svg>"#;
        let parsed = parse_html(html).expect("parse should succeed");
        let svg_id = find_element(&parsed.dom, "svg").expect("should find <svg> element");

        let markup = match &parsed.dom.node(svg_id).kind {
            DomNodeKind::Element { attributes, .. } => attributes
                .get("__svg_markup")
                .cloned()
                .expect("svg element should have __svg_markup attribute"),
            other => panic!("expected element node, got {other:?}"),
        };

        // Raw '&' from decoded entities must be re-escaped so the markup is
        // valid XML, both in text content and in attribute values.
        assert!(
            markup.contains("Fish &amp; Chips &lt;3"),
            "text content should be XML-escaped, got: {markup}"
        );
        assert!(
            markup.contains("data-label=\"Fish &amp; &quot;Chips&quot;\""),
            "attribute value should be XML-escaped, got: {markup}"
        );
        assert!(
            !markup.contains("Fish & Chips <3"),
            "must not contain raw '&'/'<'"
        );
    }
}
