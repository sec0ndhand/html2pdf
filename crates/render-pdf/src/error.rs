use pdf2html_text::FontId;

/// Errors that can occur while rendering a document to PDF.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("PDF rendering failed: {0}")]
    RenderFailed(String),
    #[error("font not available: {0:?}")]
    FontNotAvailable(FontId),
}
