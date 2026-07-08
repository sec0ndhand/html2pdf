use crate::style::{ComputedStyles, PageMargins};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);

#[derive(Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
}

#[derive(Debug)]
pub enum NodeKind {
    Document,
    Element {
        tag: String,
        attributes: HashMap<String, String>,
        styles: ComputedStyles,
    },
    Text {
        content: String,
        styles: ComputedStyles,
    },
}

impl NodeKind {
    pub fn styles(&self) -> Option<&ComputedStyles> {
        match self {
            NodeKind::Element { styles, .. } => Some(styles),
            NodeKind::Text { styles, .. } => Some(styles),
            NodeKind::Document => None,
        }
    }

    pub fn styles_mut(&mut self) -> Option<&mut ComputedStyles> {
        match self {
            NodeKind::Element { styles, .. } => Some(styles),
            NodeKind::Text { styles, .. } => Some(styles),
            NodeKind::Document => None,
        }
    }
}

#[derive(Debug)]
pub struct Document {
    nodes: Vec<Node>,
    root: NodeId,
    pub page_margins: PageMargins,
}

impl Document {
    pub fn new() -> Self {
        let mut doc = Self {
            nodes: Vec::new(),
            root: NodeId(0),
            page_margins: PageMargins::default(),
        };
        doc.nodes.push(Node {
            kind: NodeKind::Document,
            parent: None,
            children: Vec::new(),
        });
        doc
    }

    pub fn root(&self) -> NodeId {
        self.root
    }

    pub fn add_node(&mut self, kind: NodeKind, parent: Option<NodeId>) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            kind,
            parent,
            children: Vec::new(),
        });
        if let Some(parent_id) = parent {
            self.nodes[parent_id.0].children.push(id);
        }
        id
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0]
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.nodes[id.0].children
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes[id.0].parent
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::ComputedStyles;

    #[test]
    fn document_add_and_retrieve_nodes() {
        let mut doc = Document::new();
        let root = doc.root();

        let p = doc.add_node(
            NodeKind::Element {
                tag: "p".to_string(),
                attributes: Default::default(),
                styles: ComputedStyles::default(),
            },
            Some(root),
        );

        let text = doc.add_node(
            NodeKind::Text {
                content: "Hello".to_string(),
                styles: ComputedStyles::default(),
            },
            Some(p),
        );

        assert_eq!(doc.children(root), &[p]);
        assert_eq!(doc.children(p), &[text]);
        assert_eq!(doc.node(p).parent, Some(root));
        assert_eq!(doc.node(text).parent, Some(p));
    }

    #[test]
    fn node_kind_is_text() {
        let kind = NodeKind::Text {
            content: "hi".to_string(),
            styles: ComputedStyles::default(),
        };
        assert!(matches!(kind, NodeKind::Text { .. }));
    }
}
