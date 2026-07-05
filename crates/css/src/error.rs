use thiserror::Error;

/// Errors that can occur while parsing or resolving CSS.
#[derive(Debug, Error)]
pub enum CssError {
    /// A CSS stylesheet (or inline style attribute) failed to parse.
    #[error("CSS parse error: {0}")]
    ParseError(String),
}
