uniffi::include_scaffolding!("html2pdf");

#[derive(Debug, thiserror::Error)]
pub enum Html2PdfError {
    #[error("{0}")]
    ConversionFailed(String),
}

pub fn convert(html: String, font_dirs: Vec<String>) -> Result<Vec<u8>, Html2PdfError> {
    let options = pdf2html::ConvertOptions {
        font_dirs: font_dirs.into_iter().map(Into::into).collect(),
        ..Default::default()
    };
    pdf2html::convert_html_to_pdf(&html, options)
        .map_err(|e| Html2PdfError::ConversionFailed(e.to_string()))
}
