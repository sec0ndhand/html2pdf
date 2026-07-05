pub mod dom;
pub mod error;

pub use dom::{parse_html, DomDocument, DomNode, DomNodeId, DomNodeKind, ParsedHtml};
pub use error::HtmlParseError;
