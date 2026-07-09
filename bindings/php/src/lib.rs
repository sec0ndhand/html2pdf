use ext_php_rs::binary::Binary;
use ext_php_rs::prelude::*;
use std::panic::catch_unwind;

/// Convert an HTML document to a PDF, returning the raw PDF bytes.
///
/// PHP strings are binary-safe byte buffers (not UTF-8 text), so the PDF
/// bytes are wrapped in `ext_php_rs::binary::Binary<u8>` rather than a Rust
/// `String`. `Binary<u8>` converts to a PHP string of the exact same bytes
/// without any UTF-8 validation or `unsafe` — unlike `String::from_utf8_unchecked`,
/// which would be undefined behavior if ever called on a `String` that Rust
/// itself inspects (e.g. via `Display`/`to_string`) before it reaches PHP.
#[php_function]
pub fn html2pdf_convert(
    html: &str,
    font_dirs: Option<Vec<String>>,
    base_path: Option<String>,
) -> PhpResult<Binary<u8>> {
    let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
        let options = pdf2html::ConvertOptions {
            font_dirs: font_dirs
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
            base_path: base_path.map(Into::into),
        };
        pdf2html::convert_html_to_pdf(html, options)
    }));

    match result {
        Ok(Ok(bytes)) => Ok(Binary::from(bytes)),
        Ok(Err(e)) => Err(PhpException::default(e.to_string())),
        Err(_) => Err(PhpException::default("Internal panic in html2pdf".into())),
    }
}

/// Merge multiple PDF documents (given as binary strings) into a single PDF,
/// concatenating their pages in order.
#[php_function]
pub fn html2pdf_merge_pdfs(documents: Vec<Binary<u8>>) -> PhpResult<Binary<u8>> {
    let result = catch_unwind(std::panic::AssertUnwindSafe(|| {
        let docs: Vec<Vec<u8>> = documents.into_iter().map(|d| d.to_vec()).collect();
        pdf2html::merge_pdfs(docs)
    }));

    match result {
        Ok(Ok(bytes)) => Ok(Binary::from(bytes)),
        Ok(Err(e)) => Err(PhpException::default(e.to_string())),
        Err(_) => Err(PhpException::default("Internal panic in html2pdf".into())),
    }
}

#[php_module]
pub fn get_module(module: ModuleBuilder) -> ModuleBuilder {
    module
}

#[cfg(test)]
mod tests {
    use super::*;

    // `html2pdf_convert` is a `#[php_function]`, which ext-php-rs rewrites
    // to expect an active PHP/Zend execution context, so it can't be called
    // directly from a plain `cargo test`. These tests instead exercise the
    // same conversion path the PHP function delegates to, giving fast
    // feedback ahead of the slower end-to-end PHP test suite in
    // `tests/Html2PdfTest.php`.

    #[test]
    fn converts_simple_html_to_pdf() {
        let options = pdf2html::ConvertOptions {
            font_dirs: vec![],
            ..Default::default()
        };
        let pdf = pdf2html::convert_html_to_pdf(
            "<html><body><p>Hello from PHP</p></body></html>",
            options,
        )
        .unwrap();
        assert!(
            pdf.len() > 100,
            "PDF should be non-trivial, got {} bytes",
            pdf.len()
        );
        assert_eq!(&pdf[0..5], b"%PDF-");
    }

    #[test]
    fn accepts_font_dirs_option() {
        let options = pdf2html::ConvertOptions {
            font_dirs: vec!["/nonexistent".into()],
            ..Default::default()
        };
        let pdf = pdf2html::convert_html_to_pdf("<html><body>test</body></html>", options).unwrap();
        assert_eq!(&pdf[0..5], b"%PDF-");
    }

    #[test]
    fn accepts_base_path_option() {
        let options = pdf2html::ConvertOptions {
            base_path: Some(".".into()),
            ..Default::default()
        };
        let pdf = pdf2html::convert_html_to_pdf("<html><body>test</body></html>", options).unwrap();
        assert_eq!(&pdf[0..5], b"%PDF-");
    }

    #[test]
    fn merges_two_pdfs() {
        let pdf_a = pdf2html::convert_html_to_pdf(
            "<html><body><p>Doc A</p></body></html>",
            pdf2html::ConvertOptions::default(),
        )
        .unwrap();
        let pdf_b = pdf2html::convert_html_to_pdf(
            "<html><body><p>Doc B</p></body></html>",
            pdf2html::ConvertOptions::default(),
        )
        .unwrap();
        let merged = pdf2html::merge_pdfs(vec![pdf_a, pdf_b]).unwrap();
        assert_eq!(&merged[0..5], b"%PDF-");
    }
}
