# html2pdf

A Rust-native HTML-to-PDF converter with a custom CSS layout engine. Converts HTML documents with embedded stylesheets into multi-page PDF files — no browser, no WebKit, no external dependencies.

## Features

- **Full pipeline** — HTML parsing, CSS cascade, block/inline layout, and PDF rendering
- **Table support** — content-proportional column widths, border-collapse, word wrap, uniform row heights
- **Multi-page** — automatic pagination with `@page` margin support, page numbers, and repeated `<thead>` on continuation pages
- **Page-aware tables** — rows are never split across page boundaries
- **Font matching** — loads system fonts automatically, resolves generic families (`sans-serif`, `serif`, `monospace`), closest-weight fallback

## Quick start

```bash
# Build the CLI
cargo build -p pdf2html-cli --release

# Convert an HTML file to PDF
cargo run -p pdf2html-cli --release -- convert input.html -o output.pdf

# With extra fonts
cargo run -p pdf2html-cli --release -- convert input.html -o output.pdf --font-dir ./fonts
```

On macOS, system fonts are loaded automatically from `/System/Library/Fonts` and `/Library/Fonts`. On Linux, from `/usr/share/fonts` and `/usr/local/share/fonts`.

## Library usage

Add to your `Cargo.toml`:

```toml
[dependencies]
pdf2html = { path = "." }  # or from your registry
```

```rust
use pdf2html::{convert_html_to_pdf, ConvertOptions};

let html = r#"
<html>
<head>
  <style>
    @page { margin: 60px 40px; }
    body { font-family: sans-serif; font-size: 12px; }
    table { width: 100%; border-collapse: collapse; }
    th, td { border: 1px solid #ccc; padding: 8px; }
  </style>
</head>
<body>
  <h1>Report</h1>
  <table>
    <thead><tr><th>Name</th><th>Value</th></tr></thead>
    <tbody><tr><td>Alpha</td><td>100</td></tr></tbody>
  </table>
</body>
</html>
"#;

let options = ConvertOptions::default();
let pdf_bytes = convert_html_to_pdf(html, options).unwrap();
std::fs::write("output.pdf", &pdf_bytes).unwrap();
```

## CSS support

Currently supported:

| Category | Properties |
|----------|-----------|
| Box model | `margin`, `padding`, `border`, `width`, `height` |
| Typography | `font-family`, `font-size`, `font-weight`, `font-style`, `color`, `line-height` |
| Layout | `display` (block, inline, inline-block, none) |
| Color | `background-color`, `color` (hex, named, rgb) |
| Table | `border-collapse`, `<thead>` repetition, `<tfoot>` |
| Page | `@page { margin }`, page numbers via `@bottom-center` |
| Selectors | tag, class, id, inline styles, specificity-based cascade |

## Architecture

```
html2pdf
├── crates/
│   ├── core/          # IR document tree + style types
│   ├── parse-html/    # HTML → DOM (html5ever)
│   ├── css/           # CSS parsing, selector matching, cascade (lightningcss)
│   ├── text/          # Font loading, shaping, measurement (ttf-parser)
│   ├── layout/        # Block/inline formatting, table layout
│   └── render-pdf/    # Paint layout tree → PDF pages (krilla)
├── cli/               # CLI binary (`convert` subcommand)
├── src/               # Facade crate with public API
└── tests/             # Integration tests + fixtures
```

## Running tests

```bash
cargo test --workspace
```

## Status

Early-stage / under active development. The converter handles structured reports and documents well, but complex CSS (flexbox, grid, floats, positioned elements) is not yet implemented.

## License

MIT OR Apache-2.0
