use std::path::Path;

#[test]
fn end_to_end_simple_html_to_pdf() {
    let html = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/simple.html"),
    )
    .unwrap();

    let font_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let options = pdf2html::ConvertOptions {
        font_dirs: vec![font_dir],
        ..Default::default()
    };

    let pdf_bytes = pdf2html::convert_html_to_pdf(&html, options).unwrap();
    assert!(
        pdf_bytes.len() > 500,
        "PDF should be substantial, got {} bytes",
        pdf_bytes.len()
    );
    assert_eq!(&pdf_bytes[0..5], b"%PDF-", "should be a valid PDF");

    // Write to disk for manual inspection.
    let out_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-output.pdf");
    std::fs::create_dir_all(out_path.parent().unwrap()).ok();
    std::fs::write(&out_path, &pdf_bytes).unwrap();
    eprintln!("Test PDF written to: {}", out_path.display());
}

#[test]
fn end_to_end_inline_html() {
    let html = r#"<html><head><style>p { color: navy; font-size: 18px; }</style></head>
    <body><p>Simple test</p></body></html>"#;

    let font_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let options = pdf2html::ConvertOptions {
        font_dirs: vec![font_dir],
        ..Default::default()
    };

    let result = pdf2html::convert_html_to_pdf(html, options);
    assert!(result.is_ok(), "should not error: {:?}", result.err());
    assert_eq!(&result.unwrap()[0..5], b"%PDF-");
}

#[test]
fn end_to_end_report_with_table() {
    let html = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/report.html"),
    )
    .unwrap();

    let font_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let options = pdf2html::ConvertOptions {
        font_dirs: vec![font_dir],
        ..Default::default()
    };

    let pdf_bytes = pdf2html::convert_html_to_pdf(&html, options).unwrap();
    assert!(
        pdf_bytes.len() > 500,
        "PDF should be substantial, got {} bytes",
        pdf_bytes.len()
    );
    assert_eq!(&pdf_bytes[0..5], b"%PDF-", "should be a valid PDF");

    let out_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-report.pdf");
    std::fs::create_dir_all(out_path.parent().unwrap()).ok();
    std::fs::write(&out_path, &pdf_bytes).unwrap();
    eprintln!(
        "Report PDF written to: {} ({} bytes)",
        out_path.display(),
        pdf_bytes.len()
    );
}
