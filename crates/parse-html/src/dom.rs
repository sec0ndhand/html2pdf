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
                let attributes = attrs
                    .borrow()
                    .iter()
                    .map(|attr| (attr.name.local.to_string(), attr.value.to_string()))
                    .collect::<HashMap<String, String>>();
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
}
