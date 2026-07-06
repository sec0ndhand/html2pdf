use pdf2html_core::geometry::Rect;
use pdf2html_core::node::NodeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutBoxId(pub usize);

#[derive(Debug, Clone)]
pub struct LayoutBox {
    pub node_id: NodeId,
    pub content_rect: Rect,
    pub padding_rect: Rect,
    pub border_rect: Rect,
    pub margin_rect: Rect,
    pub children: Vec<LayoutBoxId>,
}

#[derive(Debug)]
pub struct LayoutTree {
    pub boxes: Vec<LayoutBox>,
    pub root: LayoutBoxId,
}

impl LayoutTree {
    pub fn new() -> Self {
        Self {
            boxes: Vec::new(),
            root: LayoutBoxId(0),
        }
    }

    pub fn add_box(&mut self, layout_box: LayoutBox) -> LayoutBoxId {
        let id = LayoutBoxId(self.boxes.len());
        self.boxes.push(layout_box);
        id
    }

    pub fn get(&self, id: LayoutBoxId) -> &LayoutBox {
        &self.boxes[id.0]
    }

    pub fn get_mut(&mut self, id: LayoutBoxId) -> &mut LayoutBox {
        &mut self.boxes[id.0]
    }
}

impl Default for LayoutTree {
    fn default() -> Self {
        Self::new()
    }
}
