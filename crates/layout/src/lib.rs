pub mod block;
pub mod error;
pub mod tree;

pub use block::layout_document;
pub use error::LayoutError;
pub use tree::{LayoutBox, LayoutBoxId, LayoutTree};

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
