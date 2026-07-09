use std::path::Path;

#[test]
fn border_radius_renders() {
    let html = r#"<html><head><style>
        .rounded { border-radius: 20px; background-color: #3498db; padding: 20px; margin: 10px; }
        .pill { border-radius: 50%; background-color: #e74c3c; width: 100px; height: 100px; }
        .mixed { border-top-left-radius: 30px; border-bottom-right-radius: 10px;
                 border: 2px solid #2c3e50; background-color: #ecf0f1; padding: 15px; margin: 10px; }
    </style></head><body>
        <div class="rounded">Rounded corners</div>
        <div class="pill"></div>
        <div class="mixed">Mixed radii with border</div>
    </body></html>"#;

    let options = pdf2html::ConvertOptions::default();
    let pdf_bytes = pdf2html::convert_html_to_pdf(html, options).unwrap();
    assert!(
        pdf_bytes.len() > 500,
        "PDF should be non-trivial, got {} bytes",
        pdf_bytes.len()
    );
    assert_eq!(&pdf_bytes[0..5], b"%PDF-");

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-border-radius.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &pdf_bytes).unwrap();
    eprintln!("Border-radius PDF written to: {}", out.display());
}
