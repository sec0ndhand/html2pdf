# Advanced Rendering: border-radius, images, SVG, PDF merge

Expand the HTML-to-PDF converter with border-radius CSS support, image/SVG rendering, and a standalone PDF merge API.

## API Changes

### ConvertOptions

```rust
#[derive(Debug, Clone, Default)]
pub struct ConvertOptions {
    pub font_dirs: Vec<PathBuf>,
    pub base_path: Option<PathBuf>,  // NEW
}
```

`base_path` controls how `<img src="...">` paths are resolved. When `Some`, paths resolve relative to it. When `None`, paths resolve relative to the process CWD. Data URIs (`data:image/png;base64,...`) always work regardless.

### New function: merge_pdfs

```rust
pub fn merge_pdfs(documents: Vec<Vec<u8>>) -> Result<Vec<u8>, ConvertError>;
```

Concatenates multiple complete PDF documents into one. All pages from each document are appended in order. No page-level selection. Pages can have different dimensions.

### Binding updates

All 10 language bindings gain:
- `base_path` / `basePath` option on the convert function
- A new `merge_pdfs` / `mergePdfs` / `merge` function accepting a list of PDF byte arrays and returning merged PDF bytes

## Feature 1: border-radius

### CSS parsing

Add `border-radius` shorthand and four longhands to the CSS cascade:
- `border-top-left-radius`
- `border-top-right-radius`
- `border-bottom-right-radius`
- `border-bottom-left-radius`

Values: `px` and `%` (percentage resolves against the smaller of box width/height). Only uniform (circular) corner radii — no elliptical (`10px / 20px`) syntax.

### Style types

Add to `ComputedStyles` in `crates/core/src/style.rs`:

```rust
pub border_top_left_radius: f32,
pub border_top_right_radius: f32,
pub border_bottom_right_radius: f32,
pub border_bottom_left_radius: f32,
```

All default to `0.0`. Stored as resolved px values after cascade.

### Layout

No layout changes needed. Border-radius is purely visual — it doesn't affect box dimensions or flow.

### Rendering

Replace the current rectangle-based border/background painting with path-based rendering when any corner radius is non-zero:

1. **Background fill**: Build a rounded-rect path using arc segments at each corner, fill with background color.
2. **Border stroke**: For each side, build the outer and inner rounded-rect edges, fill the region between them with the border color. When border-radius is 0, fall back to the existing rectangle fill for that side.

Use `krilla::geom::PathBuilder` with `quad_to` or `cubic_to` for the arcs. Each corner's radius is clamped so it doesn't exceed half the box dimension (per CSS spec).

## Feature 2: Images and SVG

### HTML parsing

Detect two new element types in the DOM:

- `<img>` elements — extract `src`, `width`, `height` attributes
- `<svg>` elements — capture the entire SVG subtree as raw markup

### Image resolution

`<img src="...">` resolution order:
1. If `src` starts with `data:`, decode the data URI inline (base64 or raw)
2. If `base_path` is set in `ConvertOptions`, resolve `src` relative to `base_path`
3. Otherwise resolve `src` relative to CWD

Supported formats: PNG, JPEG, WebP, SVG. Determined by content sniffing (magic bytes), not file extension.

### Sizing

| Element | Size source | Fallback |
|---------|------------|----------|
| `<svg>` | `width`/`height` attributes | `viewBox` dimensions |
| `<img>` (raster) | Intrinsic image dimensions | Error if unreadable |
| `<img>` (SVG) | Explicit `width`/`height` attrs on `<img>`, else SVG's own dimensions | 300x150 default |

All images are capped to available width (scaled proportionally if intrinsic width exceeds container). CSS `width`/`height` properties on the element override intrinsic dimensions.

### Layout

Images and SVGs are treated as block-level replaced elements:
- They participate in normal block flow (stack vertically)
- They have a fixed width and height determined at layout time
- Standard margin/padding/border applies around them

### Rendering

- **Raster images (PNG/JPEG/WebP)**: Load via krilla's image API, draw at the computed position and size.
- **Inline `<svg>`**: Serialize the SVG subtree back to a string, pass to krilla's SVG rendering API.
- **`<img src="*.svg">`**: Read the file, pass contents to krilla's SVG rendering API.

### Image loading

Add an image loading module in `crates/render-pdf` that:
- Reads files from disk (respecting `base_path`)
- Decodes data URIs
- Detects format via magic bytes
- Returns an enum: `LoadedImage::Raster(krilla::image::Image)` or `LoadedImage::Svg(String)`

Errors (missing file, unsupported format, corrupt data) produce `ConvertError` and abort conversion — no silent fallback.

## Feature 3: PDF Merge

### Implementation

Use `lopdf` (pure Rust PDF library) for structural PDF merging:
1. Parse each input `Vec<u8>` as a `lopdf::Document`
2. Copy each page's object tree into a combined document
3. Build a merged page tree
4. Serialize the combined document to `Vec<u8>`

### Characteristics

- Preserves original page dimensions (mixed sizes allowed)
- Copies page content streams and resources (fonts, images) structurally — no re-rendering
- Does not merge metadata, bookmarks, or annotations (pages only)
- Empty input list returns an error
- Single-document input returns it unchanged (no unnecessary round-trip)

### Error handling

New error variant:

```rust
pub enum ConvertError {
    // ... existing variants ...
    #[error("PDF merge error: {0}")]
    MergeError(String),
}
```

## Integration Test

A new test file `tests/advanced_rendering.rs` with fixtures:

### Page 1 — border-radius

HTML with:
- A box with uniform `border-radius: 20px` and colored background
- A box with per-corner radii (`border-top-left-radius: 30px`, etc.)
- A box with `border-radius: 50%` (circle/pill shape)
- Nested rounded containers with borders

### Page 2 — PDF merge

- Convert page-1 HTML to PDF bytes
- Load a fixture PDF (`tests/fixtures/sample.pdf` — a simple 1-page PDF)
- Call `merge_pdfs(vec![page1_pdf, fixture_pdf])` and verify the result has 2+ pages

### Page 3 — images and SVG

HTML with:
- Inline `<svg>` containing `<circle>`, `<rect>`, `<path>`, and `<text>` elements
- `<img src="logo.png">` referencing a fixture PNG
- `<img src="data:image/png;base64,...">` with an inline data URI

### Assertions

- All outputs start with `%PDF-`
- Byte sizes are non-trivial (> 500 bytes)
- Merged PDF page count matches expected (via lopdf parse of output)
- Test outputs written to `target/` for manual inspection

## Dependencies

| Crate | Purpose | Used by |
|-------|---------|---------|
| `lopdf` | PDF parsing and structural merge | `src/lib.rs` (merge_pdfs) |
| `base64` | Data URI decoding | image loading module |

krilla already provides PNG/JPEG/WebP/SVG support — no new image crates needed.

## Out of scope

- Elliptical border-radius (`border-radius: 10px / 20px`)
- `background-image`, `background-clip`, `overflow: hidden` clipping to border-radius
- Page-level PDF operations (extract, reorder, delete pages)
- Remote image URLs (`http://...`)
- Animated GIF/WebP
- `<video>`, `<canvas>`, `<iframe>` elements
