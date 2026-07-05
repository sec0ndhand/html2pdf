# pdf2html Design Spec

## 1. Project Overview

**pdf2html** is a Rust-native document format conversion library and toolkit. It converts between HTML/CSS, PDF, SVG, and Adobe Illustrator formats — with a custom CSS layout engine that supports modern specifications (Flexbox, Grid, paged media) as its core differentiator.

### Goals

- Spec-compliant CSS layout engine (block, inline, flexbox, grid, positioned, floats, paged media)
- Multi-format input: HTML+CSS, PDF, SVG, Adobe Illustrator (.ai)
- Multi-format output: PDF (primary), HTML+CSS (secondary)
- No browser dependency — runs natively with minimal dependencies
- Commercial-grade: PDF/A archival, PDF/UA accessibility, digital signatures, encryption, font subsetting
- High performance: 100+ page documents, batch processing thousands/minute, streaming output
- Multiple distribution surfaces: Rust library, C-ABI/FFI, CLI, HTTP microservice

### Non-Goals (Out of Scope)

- JavaScript execution or dynamic content
- WYSIWYG editing
- Raster image output (PNG/JPEG rendering of documents)
- Animated SVG or interactive SVG features
- Preserving Illustrator-private editing data (PGF streams)

---

## 2. Architecture Overview

The system follows a pipeline architecture with a unified intermediate representation (IR) at its center. All input formats parse into the IR; all output formats render from it.

```
                    ┌──────────────┐
                    │  HTML + CSS   │
                    └──────┬───────┘
                           │ html5ever + LightningCSS
                           ▼
┌─────────┐    ┌───────────────────────┐    ┌──────────┐
│   SVG   │───▶│                       │───▶│   PDF    │
│  (usvg) │    │   Document IR         │    │ (krilla) │
└─────────┘    │                       │    └──────────┘
               │   ┌───────────────┐   │
┌─────────┐    │   │ Style Engine  │   │    ┌──────────┐
│   PDF   │───▶│   │ Layout Engine │   │───▶│  HTML    │
│ (lopdf) │    │   │ Paint Tree    │   │    │  + CSS   │
└─────────┘    │   └───────────────┘   │    └──────────┘
               │                       │
┌─────────┐    └───────────────────────┘
│   AI    │───▶  (parsed as PDF)
│ (lopdf) │
└─────────┘
```

### Crate Architecture

The project is organized as a Cargo workspace. Start with fewer crates and split as modules grow — premature crate splitting adds friction for a solo developer. The target architecture (split when needed):

| Crate | Purpose | When to Split |
|---|---|---|
| `pdf2html-core` | Document IR, style types, computed values | From day one — everything depends on this |
| `pdf2html-css` | CSS cascade, specificity, inheritance, computed style resolution | From day one — cleanly separable |
| `pdf2html-layout` | Layout engine (block, inline, flex, grid, positioned, paged) | From day one — the core differentiator |
| `pdf2html-parse-html` | HTML+CSS → IR | From day one |
| `pdf2html-parse-svg` | SVG → IR | Phase 3 (when SVG input is added) |
| `pdf2html-parse-pdf` | PDF/AI → IR | Phase 3 (when PDF input is added) |
| `pdf2html-render-pdf` | IR → PDF output | From day one |
| `pdf2html-render-html` | IR → HTML+CSS output | Phase 3 (when HTML output is added) |
| `pdf2html-text` | Text shaping, font loading, font subsetting (wraps Allsorts) | From day one — shared by layout and rendering |
| `pdf2html` | Facade crate — re-exports everything, provides unified API | From day one |
| `pdf2html-cli` | CLI binary | From day one (thin wrapper) |
| `pdf2html-server` | HTTP microservice binary | Phase 4 |
| `pdf2html-ffi` | C-ABI shared library for foreign language bindings | Phase 4 |

**Phase 1 workspace:** `pdf2html-core`, `pdf2html-css`, `pdf2html-layout`, `pdf2html-parse-html`, `pdf2html-render-pdf`, `pdf2html-text`, `pdf2html`, `pdf2html-cli` (8 crates). Remaining crates added as their features are built.

---

## 3. Document IR (Intermediate Representation)

The IR is the architectural centerpiece. It must be rich enough to represent the semantic and visual content of all supported formats, while being format-agnostic.

### Node Types

```rust
enum DocumentNode {
    Document { metadata: DocumentMetadata, children: Vec<NodeId> },

    // Structural
    Element { tag: Tag, attributes: Attributes, styles: ComputedStyles, children: Vec<NodeId> },
    Text { content: String, styles: ComputedStyles },
    Image { source: ImageData, intrinsic_size: Size, styles: ComputedStyles },

    // Vector graphics (from SVG/PDF/AI)
    Path { commands: Vec<PathCommand>, fill: Option<Paint>, stroke: Option<StrokeStyle> },
    Group { transform: Transform, opacity: f32, clip: Option<ClipPath>, children: Vec<NodeId> },
}
```

### Design Principles for the IR

1. **Resolved styles** — By the time nodes are in the IR, styling is resolved. For HTML input, this means CSS cascade and inheritance are complete. For SVG input, styles come from SVG attributes and inline styles (mapped to the same `ComputedStyles` struct). For PDF input, styles are inferred from the graphics state (font, color, transform). Each node carries its computed style values regardless of source format.
2. **Flat path representation** — All vector graphics (SVG curves, PDF content streams, AI paths) normalize to the same `PathCommand` set: `MoveTo`, `LineTo`, `CurveTo` (cubic bezier), `ClosePath`.
3. **Arena-allocated tree** — Nodes live in a typed arena (`Vec<DocumentNode>`) and reference each other via `NodeId` (index). This gives cache-friendly traversal, avoids reference-counting overhead, and simplifies the borrow checker story.
4. **Source-format metadata** — The IR preserves optional metadata about the source format for round-trip fidelity where possible, but the layout engine operates only on format-agnostic data.

---

## 4. Input Parsers

### 4.1 HTML + CSS Parser

**Crates:** `html5ever` (HTML parsing), `LightningCSS` (CSS parsing + property resolution)

**Pipeline:**
1. Parse HTML into a DOM tree via html5ever
2. Extract `<style>` blocks and `style=""` attributes
3. Parse all CSS via LightningCSS into typed property declarations
4. Run the CSS cascade: collect all rules, sort by specificity/origin/order, resolve `inherit`/`initial`/`unset`
5. Compute final values (resolve relative units like `em`/`%`, resolve `currentColor`, etc.)
6. Build IR nodes with computed styles attached

**CSS Feature Coverage (phased):**

| Phase | Features |
|---|---|
| Phase 1 | Box model, display (block/inline/inline-block), colors, backgrounds, borders, typography, `em`/`rem`/`px`/`%` units |
| Phase 2 | Flexbox, CSS Grid, positioned layout (`absolute`/`relative`/`fixed`), `z-index` |
| Phase 3 | CSS Paged Media (`@page`, `page-break-*`, named pages, margin boxes), `@media print` |
| Phase 4 | Transforms, `calc()`, custom properties (`var()`), `clamp()`/`min()`/`max()` |
| Phase 5 | Selectors level 4, `@layer`, `@container` queries, advanced pseudo-elements |

### 4.2 SVG Parser

**Crate:** `usvg`

**Pipeline:**
1. Parse SVG via usvg, which normalizes the SVG tree (resolves `<use>`, converts all paths to absolute coordinates, resolves text)
2. Walk the usvg tree and convert each node to IR:
   - `usvg::Path` → `DocumentNode::Path` with normalized `PathCommand`s
   - `usvg::Group` → `DocumentNode::Group` with transform/opacity/clip
   - `usvg::Image` → `DocumentNode::Image`
   - `usvg::Text` → Already resolved to paths by usvg, or extracted as text runs if available

**Limitations:** usvg does not support filters, markers, or `textPath` — these features are documented as unsupported.

### 4.3 PDF Parser

**Crate:** `lopdf`

**Pipeline:**
1. Load PDF via lopdf, access page tree and content streams
2. For each page, parse the content stream operators:
   - Text operators (`BT`/`ET`, `Tj`, `TJ`, `Tf`, `Tm`) → extract text runs with positions and font info
   - Graphics operators (`m`, `l`, `c`, `re`, `S`, `f`, `W`) → extract vector paths
   - Image operators (`Do` for XObject images) → extract embedded images
   - State operators (`q`/`Q`, `cm`, `gs`) → track graphics state transforms
3. Convert extracted elements to IR nodes with approximate positions
4. Attempt structural reconstruction when enabled via `PdfParseOptions::reconstruct_structure` (default: true): detect paragraphs, headings, tables from spatial analysis of text positions

**Adobe Illustrator (.ai) Support:** AI files since CS+ are valid PDF 1.4 documents. The PDF layer is parsed identically to any other PDF. Illustrator-private PGF data streams are ignored (they contain editing metadata not representable in other formats).

**Limitations:** PDF → IR is inherently lossy. PDFs do not carry semantic structure (no "this is a heading" — just "text at position X in font Y at size Z"). Structural reconstruction is best-effort.

### 4.4 Programmatic API (Builder)

In addition to file-based input, consumers can construct the IR directly:

```rust
let doc = Document::new()
    .page(Page::new(PageSize::A4)
        .grid(Grid::new()
            .columns(vec![Fr(1), Fr(2), Fr(1)])
            .rows(vec![Auto, Fr(1), Px(60.0)])
            .gap(Px(16.0))
            .child(Cell::new().text("Header").span_columns(3))
            .child(Cell::new().text("Sidebar"))
            .child(Cell::new().text("Main content"))
            .child(Cell::new().text("Aside"))
            .child(Cell::new().text("Footer").span_columns(3))
        )
    );

let pdf_bytes = doc.render_pdf(PdfOptions::default())?;
```

The builder API mirrors CSS concepts but is native Rust — no string parsing needed.

---

## 5. Style Engine

The style engine resolves CSS declarations into final computed values for each element. This is separate from the layout engine — it determines WHAT values apply, not WHERE things go.

### Pipeline

1. **Selector matching** — For each element, find all CSS rules whose selectors match. Uses a hash-map index on tag name, class, and ID for fast lookup (same approach as browser engines).
2. **Cascade** — Sort matching declarations by origin (user-agent → user → author), specificity, and source order. Handle `!important`.
3. **Defaulting** — Apply `initial` values for properties with no cascaded value. Apply `inherit` for inheritable properties.
4. **Value resolution** — Convert specified values to computed values:
   - Relative lengths (`em`, `rem`, `%`, `vw`, `vh`) → absolute `px` (relative to containing block, font size, or page size)
   - `currentColor` → resolved color value
   - `calc()` expressions → evaluated numeric values
   - Shorthand properties → expanded longhand values (handled by LightningCSS during parsing)

### Computed Style Representation

```rust
struct ComputedStyles {
    display: Display,           // Block, Inline, Flex, Grid, InlineBlock, None, ...
    position: Position,         // Static, Relative, Absolute, Fixed
    box_model: BoxModel,        // margin, border, padding (each side)
    size: SizeProperties,       // width, height, min-*, max-*
    flex: FlexProperties,       // flex-direction, wrap, grow, shrink, basis, align, justify
    grid: GridProperties,       // template-columns, template-rows, gap, placement
    typography: TypographyProps, // font-family, size, weight, style, line-height, letter-spacing
    color: ColorProps,          // color, background-color, background-image, gradients
    border: BorderProps,        // border-style, border-radius, border-color
    overflow: Overflow,
    z_index: Option<i32>,
    transform: Vec<Transform>,
    opacity: f32,
    // ... extensible via a property map for less common properties
}
```

---

## 6. Layout Engine

The layout engine is the core differentiator. It takes a styled IR tree and produces a layout tree with resolved positions and dimensions for every element.

### Layout Modes

Each layout mode is implemented as a separate module conforming to a common trait:

```rust
trait LayoutMode {
    fn layout(
        &self,
        node: &LayoutNode,
        children: &[LayoutNode],
        constraints: &LayoutConstraints,
        context: &mut LayoutContext,
    ) -> LayoutResult;
}
```

**Block layout** — Standard block formatting context. Elements stack vertically. Handles margin collapsing, auto margins for centering, percentage-based widths relative to containing block.

**Inline layout** — Text and inline elements flow horizontally, wrap at line boundaries. Handles line breaking (Unicode Line Breaking Algorithm via `icu_segmenter` or similar), text shaping (Allsorts), bidi text (Unicode Bidi Algorithm), inline-block elements.

**Flexbox layout** — Implements CSS Flexible Box Layout Level 1 spec. Single-axis layout with wrapping. Algorithm:
1. Collect flex items, determine main axis / cross axis
2. Resolve flex base sizes
3. Distribute free space based on `flex-grow` / `flex-shrink`
4. Handle `flex-wrap` for multi-line
5. Align items (`align-items`, `align-self`, `align-content`, `justify-content`)

Reference implementation: Study Taffy's flexbox algorithm (which follows the spec algorithm) and port/adapt into our tree structure.

**Grid layout** — Implements CSS Grid Layout Level 1 spec. Two-dimensional layout. Algorithm:
1. Resolve explicit grid tracks from `grid-template-columns` / `grid-template-rows`
2. Place explicitly-positioned items
3. Auto-place remaining items
4. Size tracks (resolve `fr` units, `minmax()`, `auto`, fixed sizes)
5. Align items within grid areas

Reference implementation: Study Taffy's grid algorithm.

**Positioned layout** — `position: relative` offsets from normal flow position. `position: absolute` positions relative to nearest positioned ancestor. `position: fixed` positions relative to the page.

**Float layout** — `float: left/right` with clearance. Lower priority — floats are a legacy layout mode, but required for spec compliance.

**Paged media** — CSS Paged Media Module Level 3. This is critical for PDF output:
- Fragmenting content across fixed-size pages
- `@page` rules for page size, margins, orientation
- `page-break-before`, `page-break-after`, `page-break-inside` (and the newer `break-*` properties)
- Named pages
- Page margin boxes (`@top-left`, `@bottom-center`, etc.) for headers/footers
- Running headers/footers (`position: running()`, `element()`)
- Page counters (`counter(page)`, `counter(pages)`)

### Layout Tree Output

```rust
struct LayoutBox {
    node_id: NodeId,            // back-reference to IR node
    content_rect: Rect,         // x, y, width, height in absolute page coordinates
    padding_rect: Rect,
    border_rect: Rect,
    margin_rect: Rect,
    page_index: usize,          // which page this box landed on
    children: Vec<LayoutBoxId>,
    paint_info: PaintInfo,      // resolved colors, borders, backgrounds for rendering
}
```

---

## 7. Text Engine

Text is one of the hardest parts. The text engine handles font loading, shaping, measurement, and subsetting.

**Crate:** Allsorts (from YesLogic, makers of Prince XML)

### Pipeline

1. **Font loading** — Load TrueType (.ttf), OpenType (.otf), WOFF, WOFF2 fonts. Resolve font-family stacks with fallback.
2. **Font matching** — Match CSS `font-family`, `font-weight`, `font-style`, `font-stretch` to available fonts.
3. **Text shaping** — Convert Unicode text + font into positioned glyphs. Handles ligatures, kerning, OpenType features. Allsorts provides shaping; alternatively, `rustybuzz` (a port of HarfBuzz) is another option.
4. **Text measurement** — Calculate glyph advances, line heights, ascent/descent for layout.
5. **Line breaking** — Determine break opportunities using Unicode Line Breaking Algorithm. Justify text by distributing space across word gaps.
6. **Font subsetting** — For PDF output, subset fonts to include only used glyphs. Allsorts handles CFF and TrueType subsetting. This is critical for file size — a full Noto Sans font is 500KB+, but a subset for a typical document is 20-50KB.

---

## 8. Output Renderers

### 8.1 PDF Renderer

**Crate:** krilla (built on pdf-writer, used by Typst)

krilla provides high-level PDF creation with:
- Vector drawing: fills, strokes, gradients, patterns, blend modes, clip paths
- Text rendering with OpenType font subsetting built-in
- Tagged PDF for accessibility (PDF/UA)
- PDF/A compliance (levels 1 through 4)
- Annotations and links
- Document outlines (bookmarks)

**Pipeline:**
1. Walk the layout tree page by page
2. For each page, create a krilla page with the resolved page size
3. For each layout box on the page, paint:
   - Backgrounds (solid colors, gradients, images)
   - Borders (with border-radius)
   - Text (position glyphs using shaping results)
   - Vector paths
   - Images (embed as XObject)
4. Generate document metadata, outlines, cross-reference table
5. Optionally apply encryption and digital signatures

**PDF Features Roadmap:**

| Phase | Features |
|---|---|
| Phase 1 | Basic pages, text, images, vector paths, font embedding |
| Phase 2 | Font subsetting, links, bookmarks/outlines, page numbering |
| Phase 3 | PDF/A compliance |
| Phase 4 | Tagged PDF (PDF/UA accessibility) |
| Phase 5 | Digital signatures, encryption |

### 8.2 HTML + CSS Renderer

Converts the IR back to clean, semantic HTML with modern CSS. Primary use case: PDF → HTML conversion.

**Pipeline:**
1. Walk the IR tree
2. Map IR nodes back to HTML elements (or `<div>` with appropriate roles)
3. Generate CSS using modern layout (Grid/Flexbox) based on detected layout patterns
4. For vector content from PDF/SVG/AI: embed as inline SVG or extract as separate SVG files
5. For images: extract and reference as separate files or inline as data URIs

**Limitations:** PDF → HTML is inherently imperfect because PDFs lack semantic structure. The renderer uses heuristics (spatial analysis, font size changes, whitespace patterns) to reconstruct structure, but results will vary.

---

## 9. API Layers

### 9.1 Rust Library API

The primary API surface. Consumers import `pdf2html` and use the builder or parser APIs:

```rust
use pdf2html::{Document, HtmlParser, PdfParser, SvgParser, PdfOptions};

// HTML/CSS → PDF
let doc = HtmlParser::parse_file("input.html")?;
let pdf = doc.render_pdf(PdfOptions {
    conformance: PdfConformance::PdfA2b,
    ..Default::default()
})?;
std::fs::write("output.pdf", pdf)?;

// PDF → HTML
let doc = PdfParser::parse_file("input.pdf")?;
let html = doc.render_html(HtmlOptions::default())?;
std::fs::write("output.html", html.to_string())?;

// Programmatic
let doc = Document::builder()
    .page(PageSize::A4, |page| {
        page.flex(FlexDirection::Column, |flex| {
            flex.text("Hello", TextStyle::heading(1));
            flex.text("World", TextStyle::body());
        })
    })
    .build();
```

### 9.2 C-ABI / FFI

Expose a C-compatible API via `pdf2html-ffi`:

```c
// Opaque handle
typedef struct Pdf2HtmlDocument Pdf2HtmlDocument;

Pdf2HtmlDocument* pdf2html_parse_html(const char* html, size_t len, const char* css, size_t css_len);
int pdf2html_render_pdf(const Pdf2HtmlDocument* doc, const char* output_path);
void pdf2html_free(Pdf2HtmlDocument* doc);
```

Language bindings generated for: Python (via PyO3 or cffi), Node.js (via napi-rs), Ruby (via FFI), PHP (via FFI), C# (via P/Invoke), Java (via JNI or Panama).

Binding generation is a separate effort per language — the C-ABI layer is the stable contract.

### 9.3 CLI

```
pdf2html convert input.html -o output.pdf
pdf2html convert input.pdf -o output.html
pdf2html convert input.svg -o output.pdf
pdf2html convert input.ai -o output.pdf

# Options
  --format pdf|html           Output format (inferred from extension if omitted)
  --page-size A4|Letter|...   Page size for PDF output
  --conformance pdf-a2b       PDF/A conformance level
  --accessible                Enable PDF/UA tagging
  --font-dir ./fonts          Additional font search directory
  --css ./style.css           Additional CSS to apply (for HTML input)
  --streaming                 Stream output for large documents (lower memory)
```

### 9.4 HTTP Microservice

A standalone binary that serves an HTTP API:

```
POST /convert
Content-Type: multipart/form-data

Fields:
  file: <input file>
  output_format: pdf|html
  options: { "page_size": "A4", "conformance": "pdf-a2b" }

Response:
  200 OK
  Content-Type: application/pdf
  Body: <pdf bytes>
```

Includes health check, metrics (Prometheus), and configurable concurrency limits. Built with `axum` or `hyper`.

---

## 10. Performance Design

### Streaming Pipeline

For large documents, the pipeline operates in a streaming fashion:
- Pages are laid out and rendered incrementally
- PDF output is written page-by-page rather than buffering the entire document
- Memory usage scales with page complexity, not document length

### Parallelism

- **Page-level parallelism** — Once layout determines page breaks, individual pages can be rendered to PDF in parallel (via `rayon`). krilla supports optional rayon threading.
- **Font subsetting** — Can run in parallel per font family
- **Batch processing** — The HTTP service handles concurrent requests with shared font caches

### Memory

- Arena-allocated IR avoids per-node heap allocations
- Image data lazily loaded and decoded only when needed for rendering
- Font data shared across documents in the HTTP service (LRU cache)

### Targets

| Scenario | Target |
|---|---|
| Single-page invoice | < 50ms |
| 10-page report with images | < 200ms |
| 100-page document | < 2s |
| Batch of 1000 single-page invoices | < 30s (parallel) |

---

## 11. Dependency Summary

| Dependency | Purpose | Maturity |
|---|---|---|
| `html5ever` | HTML parsing | Very high (Servo project, since 2015) |
| `lightningcss` | CSS parsing + typed properties | High (powers Parcel, 1.0-alpha but widely deployed) |
| `usvg` | SVG parsing + normalization | High (powers resvg, actively maintained) |
| `lopdf` | PDF reading/parsing | High (10M+ downloads) |
| `krilla` | PDF writing (high-level) | Medium-high (powers Typst, active development) |
| `allsorts` | Font loading, shaping, subsetting | High (from YesLogic/Prince) |
| `image` | Image decoding (PNG, JPEG, etc.) | Very high |
| `rayon` | Parallelism | Very high |
| `axum` | HTTP server (for microservice) | Very high |

---

## 12. Phasing / Roadmap

### Phase 1: Foundation (Months 1-3)

- Workspace setup, CI, testing infrastructure
- Core IR types and arena allocator
- HTML parsing (html5ever) → DOM tree
- CSS parsing (LightningCSS) → property values
- Basic style cascade (tag, class, ID selectors; specificity; inheritance)
- Block layout (vertical stacking, box model, margin collapsing)
- Inline/text layout (single font, left-aligned, line wrapping)
- Font loading and shaping (Allsorts)
- Basic PDF output via krilla (pages, text, backgrounds, borders)
- CLI skeleton (`pdf2html convert input.html -o output.pdf`)
- **Milestone:** Render a styled HTML page with paragraphs, headings, and block elements to PDF

### Phase 2: Modern Layout (Months 4-6)

- Flexbox layout (full Level 1 spec)
- CSS Grid layout (full Level 1 spec)
- Positioned layout (relative, absolute, fixed)
- Multi-page support and page breaks
- Image embedding (inline images, background images)
- `@page` rules (page size, margins)
- More CSS selectors (combinators, pseudo-classes)
- Font subsetting for PDF output
- Builder/programmatic API
- **Milestone:** Complex multi-page layouts with Flexbox and Grid render correctly to PDF

### Phase 3: Input Formats + HTML Output (Months 7-9)

- SVG input parser (usvg → IR)
- PDF input parser (lopdf → IR with text/path/image extraction)
- AI input parser (as PDF)
- HTML output renderer (IR → HTML+CSS)
- PDF → HTML conversion pipeline
- Vector path rendering in PDF output (gradients, clip paths)
- **Milestone:** Convert between HTML, PDF, SVG, and AI formats

### Phase 4: Commercial Features (Months 10-12)

- PDF/A compliance (archival)
- Tagged PDF / PDF/UA (accessibility)
- Links, bookmarks, outlines
- Table of contents generation
- Page headers/footers (CSS running elements)
- C-ABI/FFI layer
- HTTP microservice
- Performance optimization (streaming, parallelism)
- **Milestone:** Production-ready for commercial use

### Phase 5: Polish + Advanced (Months 13+)

- Digital signatures
- PDF encryption
- Float layout
- CSS transforms
- `calc()`, `var()`, `clamp()`, `min()`, `max()`
- `@container` queries
- Advanced selectors (Level 4)
- Language bindings (Python, Node.js, etc.)
- **Milestone:** Broad CSS spec coverage, full PDF feature set

---

## 13. Testing Strategy

### CSS Layout Tests

Use the official **CSS Working Group test suites** (web-platform-tests) as the ground truth. For each layout mode:
1. Port relevant WPT test cases
2. Compare our layout output against expected positions/dimensions
3. Track pass rate as a spec-compliance metric

### Visual Regression Tests

For each input format, maintain a set of reference documents with expected PDF output:
1. Render the document
2. Compare output (rasterized at 150dpi) against a reference image
3. Flag pixel differences above a threshold

### Unit Tests

Each crate has focused unit tests:
- Style engine: cascade resolution, specificity, value computation
- Layout engine: per-mode layout with known constraints → expected box positions
- Parsers: known input → expected IR structure
- PDF renderer: known IR → valid PDF structure (validate with external PDF tools)

### Fuzzing

- Fuzz HTML/CSS input to the parser/layout pipeline
- Fuzz PDF input to the PDF parser
- Use `cargo-fuzz` with `libfuzzer`

### Benchmarks

- Track render time per document complexity tier
- Track memory usage for large documents
- Compare against WeasyPrint and wkhtmltopdf as baselines
