#[derive(Debug, thiserror::Error)]
pub enum HtmlParseError {
    #[error("failed to parse HTML: {0}")]
    ParseError(String),
}
