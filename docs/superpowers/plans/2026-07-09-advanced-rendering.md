# Advanced Rendering Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add border-radius CSS, image/SVG rendering, and PDF merge to the html2pdf converter.

**Architecture:** Extend the existing 5-crate pipeline (parse-html → css → layout → render-pdf) with new CSS properties, an image loading module, and a standalone merge function. Images are loaded in the facade before layout, and drawn during rendering via krilla's built-in image/SVG support.

**Tech Stack:** Rust, krilla 0.7 (SVG + image rendering), lopdf (PDF merging), lightningcss (CSS parsing), base64 (data URI decoding)

## Global Constraints

- MSRV 1.75
- All new public API goes in the facade crate (`src/lib.rs`)
- Images/SVGs are block-level replaced elements only
- No elliptical border-radius
- No remote URLs for `<img src>`
- All `extern "C"` FFI functions must use `catch_unwind`
- `cargo clippy -- -D warnings` must pass (excluding python/php/ruby crates)

## File Map

| File | Action | Purpose |
|------|--------|---------|
| `crates/core/src/style.rs` | Modify | Add `BorderRadiusProps` struct + field in `ComputedStyles` |
| `crates/css/src/cascade.rs` | Modify | Add 4 `OwnedProperty` radius variants, handle in collect + apply |
| `crates/css/src/resolve.rs` | Modify | Add `length_percentage_to_dimension` helper |
| `crates/render-pdf/src/painter.rs` | Modify | Rounded-rect paths, image/SVG drawing |
| `crates/render-pdf/src/images.rs` | Create | Image loading module (files, data URIs, format detection) |
| `crates/render-pdf/src/lib.rs` | Modify | Re-export image types, update `render_to_pdf` signature |
| `crates/render-pdf/Cargo.toml` | Modify | Add `base64` dependency |
| `crates/parse-html/src/dom.rs` | Modify | SVG subtree serialization |
| `crates/layout/src/block.rs` | Modify | Replaced-element handling for img/svg |
| `src/lib.rs` | Modify | `base_path` in `ConvertOptions`, `merge_pdfs` function, image loading step |
| `Cargo.toml` (root) | Modify | Add `lopdf` dependency |
| `tests/advanced_rendering.rs` | Create | Integration tests for all 3 features |
| `tests/fixtures/sample.pdf` | Create | 1-page fixture PDF for merge test |
| `tests/fixtures/logo.png` | Create | Small PNG fixture for image test |
| `bindings/*/` | Modify | Add `base_path` + `merge_pdfs` to all 10 bindings |

---

### Task 1: border-radius CSS parsing + style types

**Files:**
- Modify: `crates/core/src/style.rs`
- Modify: `crates/css/src/cascade.rs`
- Modify: `crates/css/src/resolve.rs`
- Test: `crates/css/src/cascade.rs` (add inline test)

**Interfaces:**
- Consumes: Existing `ComputedStyles`, `OwnedProperty`, lightningcss `Property` enum
- Produces: `BorderRadiusProps` struct, 4 new `OwnedProperty` variants, `styles.border_radius` populated from CSS

- [ ] **Step 1: Write failing test in cascade.rs**

Add to the `#[cfg(test)]` module in `crates/css/src/cascade.rs`:

```rust
#[test]
fn border_radius_shorthand_parses() {
    let html = r#"<html><head><style>
        div { border-radius: 10px; }
    </style></head><body><div>test</div></body></html>"#;
    let parsed = crate::parse_html::parse_html(html).unwrap();
    let resolver = StyleResolver::new();
    let doc = resolver.resolve(&parsed).unwrap();

    // Find the div node (skip Document and body ancestors)
    for i in 0..doc.node_count() {
        let node = doc.node(pdf2html_core::node::NodeId(i));
        if let pdf2html_core::node::NodeKind::Element { tag, styles, .. } = &node.kind {
            if tag == "div" {
                assert_eq!(styles.border_radius.top_left, pdf2html_core::style::Dimension::Px(10.0));
                assert_eq!(styles.border_radius.top_right, pdf2html_core::style::Dimension::Px(10.0));
                assert_eq!(styles.border_radius.bottom_right, pdf2html_core::style::Dimension::Px(10.0));
                assert_eq!(styles.border_radius.bottom_left, pdf2html_core::style::Dimension::Px(10.0));
                return;
            }
        }
    }
    panic!("div not found");
}

#[test]
fn border_radius_longhands_parse() {
    let html = r#"<html><head><style>
        div { border-top-left-radius: 5px; border-bottom-right-radius: 50%; }
    </style></head><body><div>test</div></body></html>"#;
    let parsed = crate::parse_html::parse_html(html).unwrap();
    let resolver = StyleResolver::new();
    let doc = resolver.resolve(&parsed).unwrap();

    for i in 0..doc.node_count() {
        let node = doc.node(pdf2html_core::node::NodeId(i));
        if let pdf2html_core::node::NodeKind::Element { tag, styles, .. } = &node.kind {
            if tag == "div" {
                assert_eq!(styles.border_radius.top_left, pdf2html_core::style::Dimension::Px(5.0));
                assert_eq!(styles.border_radius.top_right, pdf2html_core::style::Dimension::Px(0.0));
                assert_eq!(styles.border_radius.bottom_right, pdf2html_core::style::Dimension::Percent(50.0));
                assert_eq!(styles.border_radius.bottom_left, pdf2html_core::style::Dimension::Px(0.0));
                return;
            }
        }
    }
    panic!("div not found");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p pdf2html-css border_radius -- --nocapture`
Expected: compilation error — `ComputedStyles` has no field `border_radius`

- [ ] **Step 3: Add `BorderRadiusProps` to style.rs**

In `crates/core/src/style.rs`, add after the `BorderProps` struct:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct BorderRadiusProps {
    pub top_left: Dimension,
    pub top_right: Dimension,
    pub bottom_right: Dimension,
    pub bottom_left: Dimension,
}

impl Default for BorderRadiusProps {
    fn default() -> Self {
        Self {
            top_left: Dimension::Px(0.0),
            top_right: Dimension::Px(0.0),
            bottom_right: Dimension::Px(0.0),
            bottom_left: Dimension::Px(0.0),
        }
    }
}
```

Add `PartialEq` derive to `Dimension` so tests can use `assert_eq!`:

```rust
#[derive(Debug, Clone, PartialEq)]  // was: #[derive(Debug, Clone, Default)]
pub enum Dimension {
```

Add the field to `ComputedStyles`:

```rust
pub struct ComputedStyles {
    pub display: Display,
    pub box_model: BoxModel,
    pub size: SizeProps,
    pub typography: TypographyProps,
    pub color: ColorProps,
    pub border: BorderProps,
    pub border_radius: BorderRadiusProps,
}
```

- [ ] **Step 4: Add `OwnedProperty` variants in cascade.rs**

Add to the `OwnedProperty` enum in `crates/css/src/cascade.rs`:

```rust
pub enum OwnedProperty {
    // ... existing variants ...
    LineHeight(CssLineHeight),
    BorderTopLeftRadius(LengthPercentage),
    BorderTopRightRadius(LengthPercentage),
    BorderBottomRightRadius(LengthPercentage),
    BorderBottomLeftRadius(LengthPercentage),
}
```

Import `LengthPercentage` from lightningcss at the top of the file (check exact path — likely `lightningcss::values::length::LengthPercentage`).

- [ ] **Step 5: Handle in `collect_owned_properties`**

Add to the match in `collect_owned_properties` in cascade.rs, before the `_ => vec![]` arm:

```rust
// Border radius longhands
Property::BorderTopLeftRadius(size, _) => {
    vec![OwnedProperty::BorderTopLeftRadius(size.0.clone())]
}
Property::BorderTopRightRadius(size, _) => {
    vec![OwnedProperty::BorderTopRightRadius(size.0.clone())]
}
Property::BorderBottomLeftRadius(size, _) => {
    vec![OwnedProperty::BorderBottomLeftRadius(size.0.clone())]
}
Property::BorderBottomRightRadius(size, _) => {
    vec![OwnedProperty::BorderBottomRightRadius(size.0.clone())]
}
// Border radius shorthand
Property::BorderRadius(br, _) => {
    vec![
        OwnedProperty::BorderTopLeftRadius(br.top_left.0.clone()),
        OwnedProperty::BorderTopRightRadius(br.top_right.0.clone()),
        OwnedProperty::BorderBottomRightRadius(br.bottom_right.0.clone()),
        OwnedProperty::BorderBottomLeftRadius(br.bottom_left.0.clone()),
    ]
}
```

Note: `Size2D` is a tuple struct `(T, T)`. The `.0` extracts the first component (horizontal radius for circular). Check lightningcss docs if `Size2D` uses named fields instead.

- [ ] **Step 6: Add `length_percentage_to_dimension` in resolve.rs**

Add to `crates/css/src/resolve.rs`:

```rust
pub fn length_percentage_to_dimension(
    lp: &LengthPercentage,
    parent_font_size: f32,
) -> Dimension {
    match lp {
        LengthPercentage::Dimension(len) => Dimension::Px(length_value_to_px(len, parent_font_size)),
        LengthPercentage::Percentage(pct) => Dimension::Percent(pct.0 * 100.0),
        _ => Dimension::Px(0.0),
    }
}
```

Import `Dimension` from `pdf2html_core::style` and `LengthPercentage` from lightningcss.

- [ ] **Step 7: Handle in `apply_owned_property`**

Add to the match in `apply_owned_property` in cascade.rs:

```rust
OwnedProperty::BorderTopLeftRadius(ref lp) => {
    styles.border_radius.top_left =
        resolve::length_percentage_to_dimension(lp, parent_font_size);
}
OwnedProperty::BorderTopRightRadius(ref lp) => {
    styles.border_radius.top_right =
        resolve::length_percentage_to_dimension(lp, parent_font_size);
}
OwnedProperty::BorderBottomRightRadius(ref lp) => {
    styles.border_radius.bottom_right =
        resolve::length_percentage_to_dimension(lp, parent_font_size);
}
OwnedProperty::BorderBottomLeftRadius(ref lp) => {
    styles.border_radius.bottom_left =
        resolve::length_percentage_to_dimension(lp, parent_font_size);
}
```

- [ ] **Step 8: Run tests**

Run: `cargo test -p pdf2html-css border_radius -- --nocapture`
Expected: both tests PASS

- [ ] **Step 9: Verify clippy**

Run: `cargo clippy -p pdf2html-css -- -D warnings`
Expected: no errors

- [ ] **Step 10: Commit**

```bash
git add crates/core/src/style.rs crates/css/src/cascade.rs crates/css/src/resolve.rs
git commit -m "feat: add border-radius CSS parsing and style types"
```

---

### Task 2: border-radius rendering

**Files:**
- Modify: `crates/render-pdf/src/painter.rs`
- Test: `tests/advanced_rendering.rs` (border-radius portion)

**Interfaces:**
- Consumes: `styles.border_radius` (from Task 1), `Dimension::resolve(containing)` for % values
- Produces: Rounded-rect backgrounds and borders in PDF output

- [ ] **Step 1: Write failing integration test**

Create `tests/advanced_rendering.rs`:

```rust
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
    assert!(pdf_bytes.len() > 500, "PDF should be non-trivial, got {} bytes", pdf_bytes.len());
    assert_eq!(&pdf_bytes[0..5], b"%PDF-");

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-border-radius.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &pdf_bytes).unwrap();
    eprintln!("Border-radius PDF written to: {}", out.display());
}
```

- [ ] **Step 2: Run test to verify it passes (baseline)**

Run: `cargo test border_radius_renders -- --nocapture`
Expected: PASS (the HTML converts successfully, just without visible rounded corners — backgrounds and borders still render as rectangles)

- [ ] **Step 3: Add `rounded_rect_path` helper to painter.rs**

Add to `crates/render-pdf/src/painter.rs`:

```rust
fn rounded_rect_path(
    x: f32, y: f32, w: f32, h: f32,
    tl: f32, tr: f32, br: f32, bl: f32,
) -> Option<krilla::geom::Path> {
    const K: f32 = 0.55228475;

    let mut pb = PathBuilder::new();
    pb.move_to(x + tl, y);

    // Top edge → top-right corner
    pb.line_to(x + w - tr, y);
    if tr > 0.0 {
        pb.cubic_to(
            x + w - tr * (1.0 - K), y,
            x + w, y + tr * (1.0 - K),
            x + w, y + tr,
        );
    }

    // Right edge → bottom-right corner
    pb.line_to(x + w, y + h - br);
    if br > 0.0 {
        pb.cubic_to(
            x + w, y + h - br * (1.0 - K),
            x + w - br * (1.0 - K), y + h,
            x + w - br, y + h,
        );
    }

    // Bottom edge → bottom-left corner
    pb.line_to(x + bl, y + h);
    if bl > 0.0 {
        pb.cubic_to(
            x + bl * (1.0 - K), y + h,
            x, y + h - bl * (1.0 - K),
            x, y + h - bl,
        );
    }

    // Left edge → top-left corner
    pb.line_to(x, y + tl);
    if tl > 0.0 {
        pb.cubic_to(
            x, y + tl * (1.0 - K),
            x + tl * (1.0 - K), y,
            x + tl, y,
        );
    }

    pb.close();
    pb.finish()
}
```

Note: Check that `PathBuilder::move_to`, `line_to`, `cubic_to`, `close` take `f32` arguments (they do if krilla re-exports `tiny-skia-path::PathBuilder`). If the API differs, adapt accordingly.

- [ ] **Step 4: Add `resolve_border_radii` helper**

Add to painter.rs:

```rust
use pdf2html_core::style::Dimension;

fn resolve_border_radii(
    styles: &pdf2html_core::style::ComputedStyles,
    box_width: f32,
    box_height: f32,
) -> (f32, f32, f32, f32) {
    let basis = box_width.min(box_height);
    let max_r = basis / 2.0;

    let tl = styles.border_radius.top_left.resolve(basis).unwrap_or(0.0).min(max_r);
    let tr = styles.border_radius.top_right.resolve(basis).unwrap_or(0.0).min(max_r);
    let br = styles.border_radius.bottom_right.resolve(basis).unwrap_or(0.0).min(max_r);
    let bl = styles.border_radius.bottom_left.resolve(basis).unwrap_or(0.0).min(max_r);

    (tl, tr, br, bl)
}
```

- [ ] **Step 5: Update `paint_background_and_border`**

In the existing `paint_background_and_border` function, check if any border-radius is non-zero. If so, use the rounded-rect path for the background fill instead of the existing rectangle:

```rust
fn paint_background_and_border(
    surface: &mut Surface<'_>,
    lb: &LayoutBox,
    styles: &ComputedStyles,
    y_offset_px: f32,
    x_offset_px: f32,
) {
    let bx = (lb.border_rect.x + x_offset_px) * PX_TO_PT;
    let by = (lb.border_rect.y + y_offset_px) * PX_TO_PT;
    let bw = lb.border_rect.width * PX_TO_PT;
    let bh = lb.border_rect.height * PX_TO_PT;

    let (tl, tr, br, bl) = resolve_border_radii(styles, lb.border_rect.width, lb.border_rect.height);
    let has_radius = tl > 0.0 || tr > 0.0 || br > 0.0 || bl > 0.0;

    // Background fill
    let bg = &styles.color.background_color;
    if bg.a > 0.0 {
        let path = if has_radius {
            rounded_rect_path(
                bx, by, bw, bh,
                tl * PX_TO_PT, tr * PX_TO_PT, br * PX_TO_PT, bl * PX_TO_PT,
            )
        } else {
            let mut pb = PathBuilder::new();
            pb.push_rect(KRect::from_xywh(bx, by, bw, bh).unwrap());
            pb.finish()
        };
        if let Some(path) = path {
            let color = rgb::Color::new(bg.r, bg.g, bg.b);
            surface.set_fill(Some(Fill {
                paint: color.into(),
                opacity: NormalizedF32::new(bg.a).unwrap_or(NormalizedF32::ONE),
                rule: Default::default(),
            }));
            surface.draw_path(&path);
        }
    }

    // Borders — keep existing rectangle-based approach for now.
    // (Rounded border strokes are complex; the background is the visible
    // rounded shape. Full rounded border strokes can be added later.)
    // ... existing border painting code unchanged ...
}
```

Note: Keep the existing border painting code for the 4 sides unchanged. The rounded background fill is the primary visual feature. Properly rounded border strokes (where the border follows the curve) is significantly more complex and can be done as a follow-up.

- [ ] **Step 6: Run test and inspect output**

Run: `cargo test border_radius_renders -- --nocapture`
Expected: PASS. Open `target/test-border-radius.pdf` to visually verify rounded backgrounds.

- [ ] **Step 7: Commit**

```bash
git add crates/render-pdf/src/painter.rs tests/advanced_rendering.rs
git commit -m "feat: render border-radius backgrounds with rounded paths"
```

---

### Task 3: Image loading + base_path

**Files:**
- Modify: `src/lib.rs` (add `base_path` to `ConvertOptions`)
- Create: `crates/render-pdf/src/images.rs`
- Modify: `crates/render-pdf/src/lib.rs` (re-export)
- Modify: `crates/render-pdf/Cargo.toml` (add `base64`)
- Test: inline tests in `images.rs`

**Interfaces:**
- Consumes: `ConvertOptions.base_path`, raw image bytes
- Produces: `ImageStore` struct with `load_from_src(src, base_path) -> Result<LoadedImage>`, `LoadedImage` enum

- [ ] **Step 1: Add `base64` dependency**

In `crates/render-pdf/Cargo.toml`, add:

```toml
base64 = "0.22"
```

- [ ] **Step 2: Add `base_path` to `ConvertOptions`**

In `src/lib.rs`, modify:

```rust
#[derive(Debug, Clone, Default)]
pub struct ConvertOptions {
    pub font_dirs: Vec<std::path::PathBuf>,
    pub base_path: Option<std::path::PathBuf>,
}
```

- [ ] **Step 3: Create `crates/render-pdf/src/images.rs` with types and tests**

```rust
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum ImageFormat {
    Png,
    Jpeg,
    WebP,
    Svg,
}

#[derive(Debug, Clone)]
pub struct LoadedImage {
    pub data: Vec<u8>,
    pub format: ImageFormat,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Default)]
pub struct ImageStore {
    images: HashMap<String, LoadedImage>,
}

impl ImageStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: String, image: LoadedImage) {
        self.images.insert(key, image);
    }

    pub fn get(&self, key: &str) -> Option<&LoadedImage> {
        self.images.get(key)
    }
}

pub fn load_from_src(
    src: &str,
    base_path: Option<&Path>,
) -> Result<LoadedImage, String> {
    let data = if src.starts_with("data:") {
        decode_data_uri(src)?
    } else {
        read_image_file(src, base_path)?
    };

    let format = detect_format(&data)?;
    let (width, height) = image_dimensions(&data, &format)?;

    Ok(LoadedImage { data, format, width, height })
}

fn decode_data_uri(uri: &str) -> Result<Vec<u8>, String> {
    let rest = uri.strip_prefix("data:").ok_or("not a data URI")?;
    let (_meta, encoded) = rest.split_once(',').ok_or("invalid data URI: no comma")?;
    if _meta.ends_with(";base64") {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|e| format!("base64 decode error: {e}"))
    } else {
        Ok(encoded.as_bytes().to_vec())
    }
}

fn read_image_file(src: &str, base_path: Option<&Path>) -> Result<Vec<u8>, String> {
    let path = if let Some(base) = base_path {
        base.join(src)
    } else {
        PathBuf::from(src)
    };
    std::fs::read(&path).map_err(|e| format!("failed to read image {}: {e}", path.display()))
}

fn detect_format(data: &[u8]) -> Result<ImageFormat, String> {
    if data.len() < 4 {
        return Err("image data too short".into());
    }
    if data.starts_with(b"\x89PNG") {
        Ok(ImageFormat::Png)
    } else if data.starts_with(b"\xFF\xD8\xFF") {
        Ok(ImageFormat::Jpeg)
    } else if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        Ok(ImageFormat::WebP)
    } else if data.starts_with(b"<svg") || data.starts_with(b"<?xml") {
        Ok(ImageFormat::Svg)
    } else {
        Err("unsupported image format".into())
    }
}

fn image_dimensions(data: &[u8], format: &ImageFormat) -> Result<(f32, f32), String> {
    match format {
        ImageFormat::Png => png_dimensions(data),
        ImageFormat::Jpeg => jpeg_dimensions(data),
        ImageFormat::WebP => webp_dimensions(data),
        ImageFormat::Svg => svg_dimensions(data),
    }
}

fn png_dimensions(data: &[u8]) -> Result<(f32, f32), String> {
    if data.len() < 24 {
        return Err("PNG too short for IHDR".into());
    }
    let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]) as f32;
    let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]) as f32;
    Ok((w, h))
}

fn jpeg_dimensions(data: &[u8]) -> Result<(f32, f32), String> {
    let mut i = 2;
    while i + 4 < data.len() {
        if data[i] != 0xFF {
            return Err("invalid JPEG marker".into());
        }
        let marker = data[i + 1];
        if marker == 0xC0 || marker == 0xC2 {
            if i + 9 >= data.len() {
                return Err("JPEG SOF too short".into());
            }
            let h = u16::from_be_bytes([data[i + 5], data[i + 6]]) as f32;
            let w = u16::from_be_bytes([data[i + 7], data[i + 8]]) as f32;
            return Ok((w, h));
        }
        let seg_len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        i += 2 + seg_len;
    }
    Err("JPEG: no SOF marker found".into())
}

fn webp_dimensions(data: &[u8]) -> Result<(f32, f32), String> {
    if data.len() < 30 {
        return Err("WebP too short".into());
    }
    if &data[12..16] == b"VP8 " && data.len() >= 30 {
        let w = (u16::from_le_bytes([data[26], data[27]]) & 0x3FFF) as f32;
        let h = (u16::from_le_bytes([data[28], data[29]]) & 0x3FFF) as f32;
        Ok((w, h))
    } else if &data[12..16] == b"VP8L" && data.len() >= 25 {
        let bits = u32::from_le_bytes([data[21], data[22], data[23], data[24]]);
        let w = ((bits & 0x3FFF) + 1) as f32;
        let h = (((bits >> 14) & 0x3FFF) + 1) as f32;
        Ok((w, h))
    } else {
        Err("unsupported WebP variant".into())
    }
}

fn svg_dimensions(data: &[u8]) -> Result<(f32, f32), String> {
    let text = std::str::from_utf8(data).map_err(|_| "SVG is not valid UTF-8")?;
    let w = extract_svg_attr(text, "width").unwrap_or(300.0);
    let h = extract_svg_attr(text, "height").unwrap_or(150.0);
    Ok((w, h))
}

fn extract_svg_attr(svg: &str, attr: &str) -> Option<f32> {
    let pattern = format!("{}=\"", attr);
    let start = svg.find(&pattern)? + pattern.len();
    let end = svg[start..].find('"')? + start;
    svg[start..end].trim_end_matches("px").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_png_format() {
        let data = include_bytes!("../../../tests/fixtures/logo.png");
        assert!(matches!(detect_format(data), Ok(ImageFormat::Png)));
    }

    #[test]
    fn png_dimensions_correct() {
        let data = include_bytes!("../../../tests/fixtures/logo.png");
        let (w, h) = png_dimensions(data).unwrap();
        assert!(w > 0.0 && h > 0.0, "dimensions should be positive: {}x{}", w, h);
    }

    #[test]
    fn decode_data_uri_base64() {
        // 1x1 red PNG
        let uri = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/5+hHgAHggJ/PchI7wAAAABJRU5ErkJggg==";
        let data = decode_data_uri(uri).unwrap();
        assert!(data.starts_with(b"\x89PNG"));
    }

    #[test]
    fn load_from_file_with_base_path() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        let img = load_from_src("logo.png", Some(&base)).unwrap();
        assert!(matches!(img.format, ImageFormat::Png));
        assert!(img.width > 0.0);
    }
}
```

- [ ] **Step 4: Create the PNG test fixture**

Create a small valid PNG file at `tests/fixtures/logo.png`. The simplest approach is to generate one programmatically (or embed one). A 4x4 solid-color PNG works:

```bash
# Using ImageMagick if available:
convert -size 4x4 xc:red tests/fixtures/logo.png

# Or Python:
python3 -c "
import struct, zlib
def png(w, h):
    raw = b''
    for _ in range(h):
        raw += b'\x00' + b'\xff\x00\x00' * w
    def chunk(t, d):
        c = t + d
        return struct.pack('>I', len(d)) + c + struct.pack('>I', zlib.crc32(c) & 0xffffffff)
    ihdr = struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', ihdr) + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b'')
open('tests/fixtures/logo.png', 'wb').write(png(4, 4))
"
```

- [ ] **Step 5: Add `pub mod images;` to render-pdf lib.rs**

In `crates/render-pdf/src/lib.rs`, add:

```rust
pub mod images;
```

And re-export key types:

```rust
pub use images::{ImageStore, LoadedImage, load_from_src};
```

- [ ] **Step 6: Run tests**

Run: `cargo test -p pdf2html-render-pdf images -- --nocapture`
Expected: all 4 tests PASS

- [ ] **Step 7: Commit**

```bash
git add crates/render-pdf/src/images.rs crates/render-pdf/src/lib.rs crates/render-pdf/Cargo.toml src/lib.rs tests/fixtures/logo.png
git commit -m "feat: add image loading module with data URI and file support"
```

---

### Task 4: Image/SVG parsing, layout, and rendering

**Files:**
- Modify: `crates/parse-html/src/dom.rs` (SVG serialization)
- Modify: `crates/css/src/cascade.rs` (UA defaults for img/svg)
- Modify: `crates/layout/src/block.rs` (replaced element handling)
- Modify: `crates/render-pdf/src/painter.rs` (draw images + SVGs)
- Modify: `crates/render-pdf/src/lib.rs` (update render_to_pdf signature)
- Modify: `src/lib.rs` (image loading step in pipeline, pass ImageStore)
- Test: `tests/advanced_rendering.rs` (image/SVG tests)

**Interfaces:**
- Consumes: `ImageStore` and `load_from_src` (Task 3), `ConvertOptions.base_path`
- Produces: `<img>` and `<svg>` elements rendered as images in PDF output

- [ ] **Step 1: Write failing integration test**

Add to `tests/advanced_rendering.rs`:

```rust
#[test]
fn inline_svg_renders() {
    let html = r#"<html><body>
        <svg width="200" height="200" xmlns="http://www.w3.org/2000/svg">
            <circle cx="100" cy="100" r="80" fill="#e74c3c"/>
            <rect x="60" y="60" width="80" height="80" fill="#3498db" opacity="0.7"/>
            <text x="100" y="185" text-anchor="middle" fill="white" font-size="16">SVG Test</text>
        </svg>
    </body></html>"#;

    let options = pdf2html::ConvertOptions::default();
    let pdf_bytes = pdf2html::convert_html_to_pdf(html, options).unwrap();
    assert_eq!(&pdf_bytes[0..5], b"%PDF-");
    assert!(pdf_bytes.len() > 500);

    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-svg.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &pdf_bytes).unwrap();
    eprintln!("SVG PDF written to: {}", out.display());
}

#[test]
fn img_tag_renders() {
    let font_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let html = r#"<html><body>
        <p>Image below:</p>
        <img src="logo.png" />
    </body></html>"#;

    let options = pdf2html::ConvertOptions {
        base_path: Some(font_dir.clone()),
        ..Default::default()
    };
    let pdf_bytes = pdf2html::convert_html_to_pdf(html, options).unwrap();
    assert_eq!(&pdf_bytes[0..5], b"%PDF-");

    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-img.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &pdf_bytes).unwrap();
    eprintln!("Img PDF written to: {}", out.display());
}
```

- [ ] **Step 2: Add SVG serialization to parse-html**

In `crates/parse-html/src/dom.rs`, add a function that serializes an rcdom subtree back to an SVG string. Call this when an `<svg>` element is encountered during DOM conversion, and store the result as an attribute:

```rust
fn serialize_svg_subtree(handle: &Handle) -> String {
    use markup5ever_rcdom::NodeData;
    let mut result = String::new();
    match &handle.data {
        NodeData::Element { name, attrs, .. } => {
            let tag = &*name.local;
            result.push('<');
            result.push_str(tag);
            for attr in attrs.borrow().iter() {
                result.push(' ');
                result.push_str(&*attr.name.local);
                result.push_str("=\"");
                result.push_str(&attr.value);
                result.push('"');
            }
            // Add xmlns for the root <svg> element
            if tag == "svg" {
                let has_xmlns = attrs.borrow().iter().any(|a| &*a.name.local == "xmlns");
                if !has_xmlns {
                    result.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
                }
            }
            let children = handle.children.borrow();
            if children.is_empty() {
                result.push_str("/>");
            } else {
                result.push('>');
                for child in children.iter() {
                    result.push_str(&serialize_svg_subtree(child));
                }
                result.push_str("</");
                result.push_str(tag);
                result.push('>');
            }
        }
        NodeData::Text { contents } => {
            result.push_str(&contents.borrow());
        }
        _ => {}
    }
    result
}
```

Then, in the function that converts rcdom nodes to DomNodes (likely `build_dom_tree` or `convert_node`), add a check: when the element tag is `"svg"`, serialize the subtree and store it as an `__svg_markup` attribute, then skip adding children:

```rust
// When processing an <svg> element:
if tag == "svg" {
    let markup = serialize_svg_subtree(&handle);
    attributes.insert("__svg_markup".to_string(), markup);
    // Don't recurse into children — they're captured in the markup
    return;
}
```

The exact integration point depends on how `build_dom_tree` is structured. The implementer should find where elements are converted and add the SVG detection there.

- [ ] **Step 3: Add UA defaults for img/svg in cascade.rs**

In `apply_ua_defaults` in `crates/css/src/cascade.rs`, add:

```rust
"img" | "svg" => {
    styles.display = style::Display::Block;
}
```

This ensures <img> and <svg> are treated as block-level elements.

- [ ] **Step 4: Handle replaced elements in layout**

In `crates/layout/src/block.rs`, in `layout_block_children`, add handling for `<img>` and `<svg>` before the existing block layout logic. After the `display: none` check and before the `<table>` check:

```rust
// Replaced elements: <img> and <svg>
if (tag == "img" || tag == "svg") && styles.display != Display::None {
    let intrinsic_w = match styles.size.width {
        Dimension::Px(w) => w,
        _ => 300.0, // fallback
    };
    let intrinsic_h = match styles.size.height {
        Dimension::Px(h) => h,
        _ => 150.0, // fallback
    };

    let margin = &styles.box_model.margin;
    let padding = &styles.box_model.padding;
    let border = &styles.box_model.border_width;

    // Scale to fit available width
    let max_content_w = available_width - margin.horizontal() - padding.horizontal() - border.horizontal();
    let display_w = intrinsic_w.min(max_content_w);
    let scale = if intrinsic_w > 0.0 { display_w / intrinsic_w } else { 1.0 };
    let display_h = intrinsic_h * scale;

    let margin_x = content_x + margin.left;
    let border_x = margin_x + border.left;
    let padding_x = border_x + padding.left;
    let content_box_x = padding_x;

    let margin_y = cursor_y;
    let border_y = margin_y + margin.top;
    let padding_y = border_y + border.top;
    let content_box_y = padding_y;

    let total_w = display_w + padding.horizontal() + border.horizontal();
    let total_h = display_h + padding.vertical() + border.vertical();

    let lb = LayoutBox {
        node_id: child_id,
        content_rect: Rect::new(content_box_x, content_box_y, display_w, display_h),
        padding_rect: Rect::new(border_x + padding.left, border_y + padding.top, display_w, display_h),
        border_rect: Rect::new(border_x, border_y, total_w - border.horizontal() + border.horizontal(), total_h),
        margin_rect: Rect::new(margin_x, margin_y, total_w + margin.horizontal(), total_h + margin.vertical()),
        children: vec![],
    };
    let box_id = tree.add_box(lb);
    child_ids.push(box_id);
    cursor_y = margin_y + margin.top + total_h + margin.bottom;
    prev_margin_bottom = margin.bottom;
    continue;
}
```

Note: The exact rect calculations should follow the existing box model pattern in the file. The implementer should align with how the existing block layout computes these rects. The key point: no recursion into children, fixed content dimensions.

- [ ] **Step 5: Set image dimensions in facade before layout**

In `src/lib.rs`, in `convert_html_to_pdf`, after CSS resolution produces the `Document` and before calling `render_to_pdf`, add an image loading step:

```rust
use pdf2html_core::node::{NodeId, NodeKind};
use pdf2html_core::style::Dimension;
use pdf2html_render_pdf::images;

// Load images and set intrinsic dimensions
let mut image_store = images::ImageStore::new();
let mut image_dims: Vec<(NodeId, f32, f32)> = Vec::new();

for i in 0..doc.node_count() {
    let id = NodeId(i);
    if let NodeKind::Element { tag, attributes, .. } = &doc.node(id).kind {
        match tag.as_str() {
            "img" => {
                if let Some(src) = attributes.get("src") {
                    let loaded = images::load_from_src(src, options.base_path.as_deref())
                        .map_err(|e| ConvertError::Io(std::io::Error::new(std::io::ErrorKind::Other, e)))?;
                    image_dims.push((id, loaded.width, loaded.height));
                    image_store.insert(src.clone(), loaded);
                }
            }
            "svg" => {
                if let Some(markup) = attributes.get("__svg_markup") {
                    let loaded = images::LoadedImage {
                        data: markup.as_bytes().to_vec(),
                        format: images::ImageFormat::Svg,
                        width: attributes.get("width")
                            .and_then(|w| w.trim_end_matches("px").parse().ok())
                            .unwrap_or(300.0),
                        height: attributes.get("height")
                            .and_then(|h| h.trim_end_matches("px").parse().ok())
                            .unwrap_or(150.0),
                    };
                    image_dims.push((id, loaded.width, loaded.height));
                    image_store.insert(format!("__svg_{}", i), loaded);
                }
            }
            _ => {}
        }
    }
}

for (id, w, h) in image_dims {
    let node = doc.node_mut(id);
    if let Some(styles) = node.kind.styles_mut() {
        styles.size.width = Dimension::Px(w);
        styles.size.height = Dimension::Px(h);
    }
}
```

Then pass `image_store` to `render_to_pdf`:

```rust
let pdf_bytes = render_pdf::render_to_pdf(&doc, &fonts, &image_store)?;
```

- [ ] **Step 6: Update `render_to_pdf` to accept `ImageStore`**

In `crates/render-pdf/src/lib.rs` and `painter.rs`, update the `render_to_pdf` signature:

```rust
pub fn render_to_pdf(
    doc: &Document,
    fonts: &FontContext,
    images: &ImageStore,
) -> Result<Vec<u8>, RenderError> {
```

Thread `images` through to `paint_box` and the rendering functions.

- [ ] **Step 7: Draw images in `paint_box`**

In `paint_box` in painter.rs, after the existing background/border/text painting, add image detection:

```rust
// Draw images/SVGs
if let NodeKind::Element { tag, attributes, .. } = &doc.node(lb.node_id).kind {
    let image_key = match tag.as_str() {
        "img" => attributes.get("src").cloned(),
        "svg" => Some(format!("__svg_{}", lb.node_id.0)),
        _ => None,
    };

    if let Some(key) = image_key {
        if let Some(loaded) = images.get(&key) {
            let x = lb.content_rect.x * PX_TO_PT + x_offset_px * PX_TO_PT;
            let y = (lb.content_rect.y + y_offset_px) * PX_TO_PT;
            let w = lb.content_rect.width * PX_TO_PT;
            let h = lb.content_rect.height * PX_TO_PT;

            match loaded.format {
                ImageFormat::Svg => {
                    // Use krilla's SVG rendering
                    let svg_str = std::str::from_utf8(&loaded.data).unwrap_or("");
                    // Check krilla docs for exact SVG rendering API.
                    // Likely involves usvg::Tree::from_str and surface methods.
                    // The implementer should check krilla's public API for SVG.
                    draw_svg(surface, svg_str, x, y, w, h);
                }
                _ => {
                    // Use krilla's image rendering
                    // Check krilla docs for Image::from_data or similar.
                    draw_raster_image(surface, &loaded.data, x, y, w, h);
                }
            }
        }
    }
}
```

Implement `draw_svg` and `draw_raster_image` helper functions. The exact krilla API calls depend on the krilla version. Check:
- For SVG: `usvg::Tree::from_str(svg, &usvg::Options::default())` then krilla's surface SVG drawing method
- For raster: `krilla::image::Image` constructor from raw bytes, then `surface.draw_image()` or equivalent

The implementer MUST check krilla 0.7's public API documentation to find the correct methods. Look for:
- SVG: methods on `Surface` involving `svg`, `usvg`, or `Tree`
- Images: `krilla::image::Image` type and surface drawing methods

- [ ] **Step 8: Run tests**

Run: `cargo test inline_svg_renders img_tag_renders -- --nocapture`
Expected: both PASS. Inspect the output PDFs for visual correctness.

- [ ] **Step 9: Commit**

```bash
git add crates/parse-html/src/dom.rs crates/css/src/cascade.rs crates/layout/src/block.rs crates/render-pdf/src/painter.rs crates/render-pdf/src/lib.rs src/lib.rs
git commit -m "feat: render <img> and inline <svg> elements in PDF output"
```

---

### Task 5: PDF merge

**Files:**
- Modify: `Cargo.toml` (root, add `lopdf`)
- Modify: `src/lib.rs` (add `merge_pdfs` function, `MergeError` variant)
- Test: `tests/advanced_rendering.rs`

**Interfaces:**
- Consumes: `Vec<Vec<u8>>` (list of PDF byte arrays)
- Produces: `merge_pdfs(documents) -> Result<Vec<u8>, ConvertError>`

- [ ] **Step 1: Write failing test**

Add to `tests/advanced_rendering.rs`:

```rust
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
    assert!(pages.len() >= 2, "merged PDF should have at least 2 pages, got {}", pages.len());

    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-merged.pdf");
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
```

- [ ] **Step 2: Add `lopdf` dependency**

In root `Cargo.toml`, under `[dependencies]`:

```toml
lopdf = "0.34"
```

Also add to `tests/advanced_rendering.rs` dependencies if needed. Since `lopdf` is a dependency of the root crate, integration tests can use it via `use lopdf;` if the root crate re-exports it, or add it as a dev-dependency:

```toml
[dev-dependencies]
lopdf = "0.34"
```

- [ ] **Step 3: Add `MergeError` variant to `ConvertError`**

In `src/lib.rs`, add to the `ConvertError` enum:

```rust
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    #[error("HTML parse error: {0}")]
    HtmlParse(#[from] parse_html::HtmlParseError),
    #[error("CSS error: {0}")]
    Css(#[from] css::CssError),
    #[error("Text error: {0}")]
    Text(#[from] text::TextError),
    #[error("Render error: {0}")]
    Render(#[from] render_pdf::RenderError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("PDF merge error: {0}")]
    MergeError(String),
}
```

- [ ] **Step 4: Implement `merge_pdfs`**

In `src/lib.rs`:

```rust
pub fn merge_pdfs(documents: Vec<Vec<u8>>) -> Result<Vec<u8>, ConvertError> {
    if documents.is_empty() {
        return Err(ConvertError::MergeError("no documents to merge".into()));
    }
    if documents.len() == 1 {
        return Ok(documents.into_iter().next().unwrap());
    }

    let mut doc_objects: Vec<lopdf::Document> = Vec::new();
    for (i, bytes) in documents.iter().enumerate() {
        let doc = lopdf::Document::load_mem(bytes)
            .map_err(|e| ConvertError::MergeError(format!("failed to parse PDF {}: {e}", i)))?;
        doc_objects.push(doc);
    }

    let mut merged = lopdf::Document::new();
    merged.version = "1.5".to_string();

    let mut max_id = 1u32;
    let mut all_page_ids: Vec<lopdf::ObjectId> = Vec::new();

    for mut doc in doc_objects {
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        let page_ids: Vec<lopdf::ObjectId> = doc.get_pages()
            .into_keys()
            .collect();

        // Remove parent references from pages (we'll set a new parent)
        for &page_id in &page_ids {
            if let Ok(page_obj) = doc.get_object_mut(page_id) {
                if let lopdf::Object::Dictionary(ref mut dict) = page_obj {
                    dict.remove(b"Parent");
                }
            }
        }

        // Copy all objects to merged document
        for (id, object) in doc.objects {
            merged.objects.insert(id, object);
        }

        all_page_ids.extend(page_ids);
    }

    // Build page tree
    let pages_id = merged.new_object_id();
    let page_refs: Vec<lopdf::Object> = all_page_ids.iter()
        .map(|&id| lopdf::Object::Reference(id))
        .collect();

    let pages_dict = lopdf::dictionary! {
        "Type" => "Pages",
        "Count" => all_page_ids.len() as i64,
        "Kids" => page_refs,
    };
    merged.objects.insert(pages_id, lopdf::Object::Dictionary(pages_dict));

    // Set parent reference on each page
    for &page_id in &all_page_ids {
        if let Ok(lopdf::Object::Dictionary(ref mut dict)) = merged.get_object_mut(page_id) {
            dict.set("Parent", lopdf::Object::Reference(pages_id));
        }
    }

    // Build catalog
    let catalog_id = merged.new_object_id();
    let catalog = lopdf::dictionary! {
        "Type" => "Catalog",
        "Pages" => lopdf::Object::Reference(pages_id),
    };
    merged.objects.insert(catalog_id, lopdf::Object::Dictionary(catalog));
    merged.trailer.set("Root", lopdf::Object::Reference(catalog_id));

    let mut output = Vec::new();
    merged.save_to(&mut output)
        .map_err(|e| ConvertError::MergeError(format!("failed to write merged PDF: {e}")))?;

    Ok(output)
}
```

Note: The exact `lopdf` API may differ between versions. Check that `renumber_objects_with`, `get_pages`, `new_object_id`, `dictionary!`, and `save_to` exist in the version you're using. If `dictionary!` is not available, construct `lopdf::Dictionary` manually with `dict.set(key, value)`.

- [ ] **Step 5: Run tests**

Run: `cargo test merge_ -- --nocapture`
Expected: all 3 merge tests PASS

- [ ] **Step 6: Commit**

```bash
git add Cargo.toml Cargo.lock src/lib.rs tests/advanced_rendering.rs
git commit -m "feat: add merge_pdfs function for combining PDF documents"
```

---

### Task 6: Integration test

**Files:**
- Create: `tests/fixtures/sample.pdf` (fixture)
- Modify: `tests/advanced_rendering.rs` (comprehensive test)

**Interfaces:**
- Consumes: `convert_html_to_pdf`, `merge_pdfs`, all 3 features from Tasks 1-5
- Produces: 3-page test output exercising border-radius, merge, and images

- [ ] **Step 1: Create sample.pdf fixture**

Generate a simple 1-page PDF fixture by converting minimal HTML:

```rust
// Add this as a test helper or a script:
#[test]
fn generate_sample_pdf_fixture() {
    let html = "<html><body><h1>Sample PDF</h1><p>This is a fixture for merge testing.</p></body></html>";
    let pdf = pdf2html::convert_html_to_pdf(html, Default::default()).unwrap();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample.pdf");
    std::fs::write(&path, &pdf).unwrap();
    eprintln!("Wrote sample.pdf ({} bytes)", pdf.len());
}
```

Run this test once to generate the fixture, then commit the file. Alternatively, generate it in the test itself (self-contained).

- [ ] **Step 2: Write comprehensive integration test**

Add to `tests/advanced_rendering.rs`:

```rust
#[test]
fn comprehensive_three_feature_test() {
    let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");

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
    assert!(page_count >= 2, "merged should have >= 2 pages, got {}", page_count);

    // --- Part 3: SVG + image HTML → PDF ---
    // 1x1 red PNG as data URI
    let data_uri = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8/5+hHgAHggJ/PchI7wAAAABJRU5ErkJggg==";
    let svg_html = format!(r#"<html><body>
        <svg width="200" height="150" xmlns="http://www.w3.org/2000/svg">
            <rect width="200" height="150" fill="#ecf0f1"/>
            <circle cx="100" cy="75" r="50" fill="#9b59b6"/>
            <text x="100" y="80" text-anchor="middle" fill="white" font-size="14">SVG</text>
        </svg>
        <img src="logo.png" />
        <img src="{data_uri}" />
    </body></html>"#);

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
    assert!(final_pages >= 3, "final should have >= 3 pages, got {}", final_pages);

    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/test-comprehensive.pdf");
    std::fs::create_dir_all(out.parent().unwrap()).ok();
    std::fs::write(&out, &final_pdf).unwrap();
    eprintln!(
        "Comprehensive PDF: {} pages, {} bytes → {}",
        final_pages,
        final_pdf.len(),
        out.display()
    );
}
```

- [ ] **Step 3: Run the full test**

Run: `cargo test comprehensive_three_feature_test -- --nocapture`
Expected: PASS. Open `target/test-comprehensive.pdf` for visual inspection.

- [ ] **Step 4: Run full workspace tests**

Run: `cargo test --workspace --exclude html2pdf-python --exclude html2pdf-php --exclude html2pdf-ruby`
Expected: all tests pass, no regressions

- [ ] **Step 5: Verify clippy**

Run: `cargo clippy --workspace --exclude html2pdf-python --exclude html2pdf-php --exclude html2pdf-ruby -- -D warnings`
Expected: clean

- [ ] **Step 6: Commit**

```bash
git add tests/advanced_rendering.rs tests/fixtures/sample.pdf
git commit -m "test: add comprehensive integration tests for border-radius, images, and merge"
```

---

### Task 7: Binding updates

**Files:**
- Modify: All 10 binding directories (`bindings/c-ffi/`, `python/`, `node/`, `java/`, `kotlin/`, `dotnet/`, `go/`, `php/`, `ruby/`, `swift/`)
- Test: Each binding's existing test file (add test for new functions)

**Interfaces:**
- Consumes: `ConvertOptions.base_path`, `merge_pdfs` from facade (Task 5)
- Produces: Language-idiomatic `base_path`/`basePath` option + `merge_pdfs`/`mergePdfs`/`merge` in all 10 bindings

The pattern is the same for each binding. Below is the template per language; the implementer applies it to each.

- [ ] **Step 1: C FFI binding**

In `bindings/c-ffi/src/lib.rs`:

Add `base_path` to `Html2PdfOptions`:
```rust
pub struct Html2PdfOptions {
    inner: pdf2html::ConvertOptions,
}
```
The `inner` field already holds `ConvertOptions`. Add a new function:
```rust
/// # Safety
/// `opts` must be valid. `path` must be a null-terminated C string (or null).
#[no_mangle]
pub unsafe extern "C" fn html2pdf_options_set_base_path(
    opts: *mut Html2PdfOptions,
    path: *const c_char,
) {
    let _ = catch_unwind(|| {
        if opts.is_null() || path.is_null() { return; }
        let path_str = unsafe { CStr::from_ptr(path) }.to_string_lossy();
        unsafe { &mut *opts }.inner.base_path = Some(std::path::PathBuf::from(path_str.as_ref()));
    });
}
```

Add merge function:
```rust
/// # Safety
/// `pdfs` must point to `count` valid `Html2PdfBuf` structs. Caller frees the result with `html2pdf_buf_free`.
#[no_mangle]
pub unsafe extern "C" fn html2pdf_merge(
    pdfs: *const *const u8,
    lens: *const usize,
    count: usize,
    out_buf: *mut *mut u8,
    out_len: *mut usize,
    out_err: *mut *mut c_char,
) -> i32 {
    let result = catch_unwind(|| {
        if pdfs.is_null() || lens.is_null() || out_buf.is_null() || out_len.is_null() || out_err.is_null() {
            return -1;
        }
        let mut docs = Vec::new();
        for i in 0..count {
            let ptr = unsafe { *pdfs.add(i) };
            let len = unsafe { *lens.add(i) };
            let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
            docs.push(slice.to_vec());
        }
        match pdf2html::merge_pdfs(docs) {
            Ok(merged) => {
                let boxed = merged.into_boxed_slice();
                let len = boxed.len();
                let buf = Box::into_raw(boxed) as *mut u8;
                unsafe { *out_buf = buf; *out_len = len; *out_err = ptr::null_mut(); }
                0
            }
            Err(e) => {
                let msg = CString::new(e.to_string()).unwrap_or_default();
                unsafe { *out_buf = ptr::null_mut(); *out_len = 0; *out_err = msg.into_raw(); }
                1
            }
        }
    });
    match result {
        Ok(code) => code,
        Err(_) => -1,
    }
}
```

- [ ] **Step 2: Python binding**

In `bindings/python/src/lib.rs`, add `base_path` parameter to `convert`:

```rust
#[pyfunction]
#[pyo3(signature = (html, font_dirs=vec![], base_path=None))]
fn convert(py: Python, html: &str, font_dirs: Vec<String>, base_path: Option<String>) -> PyResult<Py<PyBytes>> {
    let options = pdf2html::ConvertOptions {
        font_dirs: font_dirs.into_iter().map(PathBuf::from).collect(),
        base_path: base_path.map(PathBuf::from),
    };
    // ... rest unchanged
}
```

Add merge function:
```rust
#[pyfunction]
fn merge_pdfs(py: Python, documents: Vec<Vec<u8>>) -> PyResult<Py<PyBytes>> {
    let result = py.allow_threads(|| pdf2html::merge_pdfs(documents))
        .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(e.to_string()))?;
    Ok(PyBytes::new(py, &result).into())
}
```

Register in the module:
```rust
m.add_function(wrap_pyfunction!(merge_pdfs, m)?)?;
```

- [ ] **Step 3: Node.js binding**

In `bindings/node/src/lib.rs`, add `basePath` to the options struct and add `mergePdfs`:

```rust
#[napi(object)]
pub struct ConvertOptions {
    pub font_dirs: Option<Vec<String>>,
    pub base_path: Option<String>,
}

#[napi]
pub fn merge_pdfs(documents: Vec<Buffer>) -> Result<Buffer> {
    let docs: Vec<Vec<u8>> = documents.into_iter().map(|b| b.to_vec()).collect();
    let result = pdf2html::merge_pdfs(docs)
        .map_err(|e| napi::Error::from_reason(e.to_string()))?;
    Ok(Buffer::from(result))
}
```

- [ ] **Step 4: Java binding**

In `bindings/java/src/lib.rs`, add `basePath` parameter handling. In the Java class, add `setBasePath(String path)` to `ConvertOptions` and a static `mergePdfs(byte[][] documents)` method to `Html2Pdf`.

- [ ] **Step 5: Kotlin binding**

In `bindings/kotlin/src/com/html2pdf/Html2Pdf.kt`, add `basePath` to options and `mergePdfs` function.

- [ ] **Step 6: C#/.NET binding**

In `bindings/dotnet/Html2Pdf.cs`, add `BasePath` to `ConvertOptions` and a `MergePdfs(byte[][] documents)` static method with P/Invoke to the C FFI.

- [ ] **Step 7: Go binding**

In `bindings/go/html2pdf.go`, add `WithBasePath(path string) Option` and a `MergePdfs(documents [][]byte) ([]byte, error)` function.

- [ ] **Step 8: PHP binding**

In `bindings/php/src/lib.rs`, add `$basePath` parameter and a `html2pdf_merge_pdfs` function.

- [ ] **Step 9: Ruby binding**

In `bindings/ruby/ext/html2pdf/src/lib.rs`, add `base_path:` keyword argument and a `Html2Pdf.merge_pdfs` class method.

- [ ] **Step 10: Swift binding**

In `bindings/swift/src/html2pdf.udl` and `src/lib.rs`, add `basePath` parameter and a `mergePdfs` function.

- [ ] **Step 11: Verify compilation**

Run: `cargo check --workspace --exclude html2pdf-python --exclude html2pdf-php --exclude html2pdf-ruby`
Expected: no errors

- [ ] **Step 12: Commit**

```bash
git add bindings/
git commit -m "feat: add base_path and merge_pdfs to all language bindings"
```
