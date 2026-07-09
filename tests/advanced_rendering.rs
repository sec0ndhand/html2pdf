use std::path::Path;

#[test]
fn inline_svg_renders() {
    let html = r##"<html><body>
        <svg width="200" height="200" xmlns="http://www.w3.org/2000/svg">
            <circle cx="100" cy="100" r="80" fill="#e74c3c"/>
            <rect x="60" y="60" width="80" height="80" fill="#3498db" opacity="0.7"/>
            <text x="100" y="185" text-anchor="middle" fill="white" font-size="16">SVG Test</text>
        </svg>
    </body></html>"##;

    let options = pdf2html::ConvertOptions::default();
    let pdf_bytes = pdf2html::convert_html_to_pdf(html, options).unwrap();
    assert_eq!(&pdf_bytes[0..5], b"%PDF-");
    assert!(pdf_bytes.len() > 500);

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-svg.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &pdf_bytes).unwrap();
    eprintln!("SVG PDF written to: {}", out.display());
}

#[test]
fn img_tag_renders() {
    let font_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let html = r#"<html><body>
        <p>Image below:</p>
        <img src="logo.png" />
    </body></html>"#;

    let options = pdf2html::ConvertOptions {
        base_path: Some(font_dir),
        ..Default::default()
    };
    let pdf_bytes = pdf2html::convert_html_to_pdf(html, options).unwrap();
    assert_eq!(&pdf_bytes[0..5], b"%PDF-");

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-img.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &pdf_bytes).unwrap();
    eprintln!("Img PDF written to: {}", out.display());
}

#[test]
fn border_radius_renders() {
    let html = r##"<html><head><style>
        .rounded { border-radius: 20px; background-color: #3498db; padding: 20px; margin: 10px; }
        .pill { border-radius: 50%; background-color: #e74c3c; width: 100px; height: 100px; }
        .mixed { border-top-left-radius: 30px; border-bottom-right-radius: 10px;
                 border: 2px solid #2c3e50; background-color: #ecf0f1; padding: 15px; margin: 10px; }
    </style></head><body>
        <div class="rounded">Rounded corners</div>
        <div class="pill"></div>
        <div class="mixed">Mixed radii with border</div>
    </body></html>"##;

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

#[test]
fn merge_two_pdfs() {
    let html1 = "<html><body><p>Page from first PDF</p></body></html>";
    let html2 = "<html><body><p>Page from second PDF</p></body></html>";

    let pdf1 = pdf2html::convert_html_to_pdf(html1, Default::default()).unwrap();
    let pdf2 = pdf2html::convert_html_to_pdf(html2, Default::default()).unwrap();

    let merged = pdf2html::merge_pdfs(vec![pdf1, pdf2]).unwrap();
    assert_eq!(&merged[0..5], b"%PDF-");
    assert!(merged.len() > 1000, "merged PDF should be substantial");

    // Verify page count using lopdf
    let doc = lopdf::Document::load_mem(&merged).unwrap();
    let pages = doc.get_pages();
    assert!(
        pages.len() >= 2,
        "merged PDF should have at least 2 pages, got {}",
        pages.len()
    );

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-merged.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &merged).unwrap();
    eprintln!("Merged PDF written to: {}", out.display());
}

#[test]
fn merge_empty_list_errors() {
    let result = pdf2html::merge_pdfs(vec![]);
    assert!(result.is_err());
}

#[test]
fn merge_single_pdf_returns_unchanged() {
    let html = "<html><body><p>Single document</p></body></html>";
    let pdf = pdf2html::convert_html_to_pdf(html, Default::default()).unwrap();
    let original_len = pdf.len();

    let merged = pdf2html::merge_pdfs(vec![pdf]).unwrap();
    assert_eq!(&merged[0..5], b"%PDF-");
    // Should be roughly the same size (not exactly, due to re-serialization)
    assert!(merged.len() > original_len / 2);
}

#[test]
fn comprehensive_three_feature_test() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");

    // --- Part 1: border-radius HTML → PDF ---
    let border_radius_html = r#"<html><head><style>
        body { margin: 40px; }
        .card {
            border-radius: 15px;
            background-color: #3498db;
            color: white;
            padding: 30px;
            margin-bottom: 20px;
        }
        .circle {
            border-radius: 50%;
            background-color: #e74c3c;
            width: 80px;
            height: 80px;
            margin-bottom: 20px;
        }
        .mixed {
            border-top-left-radius: 30px;
            border-bottom-right-radius: 30px;
            background-color: #2ecc71;
            padding: 20px;
            border: 3px solid #27ae60;
        }
    </style></head><body>
        <div class="card">Rounded card with uniform 15px radius</div>
        <div class="circle"></div>
        <div class="mixed">Asymmetric corners with border</div>
    </body></html>"#;

    let page1_pdf = pdf2html::convert_html_to_pdf(border_radius_html, Default::default()).unwrap();
    assert_eq!(&page1_pdf[0..5], b"%PDF-");

    // --- Part 2: merge with fixture PDF ---
    let fixture_pdf = std::fs::read(fixtures.join("sample.pdf")).unwrap();
    let merged = pdf2html::merge_pdfs(vec![page1_pdf, fixture_pdf]).unwrap();

    let merged_doc = lopdf::Document::load_mem(&merged).unwrap();
    let page_count = merged_doc.get_pages().len();
    assert!(
        page_count >= 2,
        "merged should have >= 2 pages, got {}",
        page_count
    );

    // --- Part 3: SVG + image HTML → PDF ---
    // 1x1 red PNG as data URI
    let data_uri = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/5+hHgAHggJ/PchI7wAAAABJRU5ErkJggg==";
    let svg_html = format!(
        r##"<html><body>
        <svg width="200" height="150" xmlns="http://www.w3.org/2000/svg">
            <rect width="200" height="150" fill="#ecf0f1"/>
            <circle cx="100" cy="75" r="50" fill="#9b59b6"/>
            <text x="100" y="80" text-anchor="middle" fill="white" font-size="14">SVG</text>
        </svg>
        <img src="logo.png" />
        <img src="{data_uri}" />
    </body></html>"##
    );

    let svg_options = pdf2html::ConvertOptions {
        base_path: Some(fixtures.clone()),
        ..Default::default()
    };
    let page3_pdf = pdf2html::convert_html_to_pdf(&svg_html, svg_options).unwrap();
    assert_eq!(&page3_pdf[0..5], b"%PDF-");

    // --- Final merge: all three ---
    let final_pdf = pdf2html::merge_pdfs(vec![merged, page3_pdf]).unwrap();
    assert_eq!(&final_pdf[0..5], b"%PDF-");

    let final_doc = lopdf::Document::load_mem(&final_pdf).unwrap();
    let final_pages = final_doc.get_pages().len();
    assert!(
        final_pages >= 3,
        "final should have >= 3 pages, got {}",
        final_pages
    );

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-comprehensive.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &final_pdf).unwrap();
    eprintln!(
        "Comprehensive PDF: {} pages, {} bytes → {}",
        final_pages,
        final_pdf.len(),
        out.display()
    );
}
