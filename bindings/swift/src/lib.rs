uniffi::include_scaffolding!("html2pdf");

#[derive(Debug, thiserror::Error)]
pub enum Html2PdfError {
    #[error("{0}")]
    ConversionFailed(String),
}

pub fn convert(
    html: String,
    font_dirs: Vec<String>,
    base_path: Option<String>,
) -> Result<Vec<u8>, Html2PdfError> {
    let options = pdf2html::ConvertOptions {
        font_dirs: font_dirs.into_iter().map(Into::into).collect(),
        base_path: base_path.map(Into::into),
    };
    pdf2html::convert_html_to_pdf(&html, options)
        .map_err(|e| Html2PdfError::ConversionFailed(e.to_string()))
}

pub fn merge_pdfs(documents: Vec<Vec<u8>>) -> Result<Vec<u8>, Html2PdfError> {
    pdf2html::merge_pdfs(documents).map_err(|e| Html2PdfError::ConversionFailed(e.to_string()))
}
