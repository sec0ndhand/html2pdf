# Phase 1: Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a working HTML+CSS → PDF pipeline that renders styled block and inline content (paragraphs, headings, text with colors/fonts/margins/padding) to a valid PDF file.

**Architecture:** Pipeline with a unified IR at center. HTML is parsed into a DOM tree, CSS is parsed and cascaded into computed styles, the styled IR is laid out with block/inline formatting contexts, and the layout tree is painted to PDF via krilla. The text engine provides font metrics for layout; krilla handles font embedding and text rendering.

**Tech Stack:** Rust 2021 edition, html5ever 0.39+, lightningcss 1.0.0-alpha.71+, ttf-parser 0.25+, krilla 0.7+, clap 4.6+

**Deviation from spec:** The spec calls for Allsorts for font shaping. Phase 1 uses `ttf-parser` instead — it provides glyph metrics without complex lifetime management and is sufficient for basic (non-shaped) text measurement. Allsorts or rustybuzz should replace it in Phase 2 when proper text shaping (ligatures, kerning, RTL) is needed.

## Global Constraints

- Rust edition 2021, MSRV 1.75
- No `unsafe` code without `// SAFETY:` comment justifying it
- All public types derive `Debug`; all value types derive `Clone`
- Error types use `thiserror`; CLI uses `anyhow`
- Unit coordinates are CSS `px` (1px = 0.75pt); convert to PDF points (1pt) at render time
- Default page size A4: 595.28pt × 841.89pt (793.7px × 1122.5px)

---

### Task 1: Workspace Scaffold

**Files:**
- Create: `Cargo.toml` (workspace root + facade crate)
- Create: `src/lib.rs` (facade crate)
- Create: `crates/core/Cargo.toml`, `crates/core/src/lib.rs`
- Create: `crates/css/Cargo.toml`, `crates/css/src/lib.rs`
- Create: `crates/layout/Cargo.toml`, `crates/layout/src/lib.rs`
- Create: `crates/parse-html/Cargo.toml`, `crates/parse-html/src/lib.rs`
- Create: `crates/render-pdf/Cargo.toml`, `crates/render-pdf/src/lib.rs`
- Create: `crates/text/Cargo.toml`, `crates/text/src/lib.rs`
- Create: `cli/Cargo.toml`, `cli/src/main.rs`
- Create: `.gitignore`
- Create: `tests/fixtures/.gitkeep`

**Interfaces:**
- Consumes: nothing
- Produces: compiling workspace with 8 library crates + 1 binary crate

- [ ] **Step 1: Initialize git repo**

```bash
cd /Users/chris/Development/pdf2html
git init
```

- [ ] **Step 2: Create `.gitignore`**

```gitignore
/target
*.swp
*.swo
.DS_Store
```

- [ ] **Step 3: Create workspace root `Cargo.toml`**

This file is both the workspace manifest and the `pdf2html` facade crate:

```toml
[workspace]
members = ["crates/*", "cli"]
resolver = "2"

[package]
name = "pdf2html"
version = "0.1.0"
edition = "2021"
rust-version = "1.75"
description = "Native HTML/CSS to PDF converter with modern CSS layout support"
license = "MIT OR Apache-2.0"

[dependencies]
pdf2html-core = { path = "crates/core" }
pdf2html-css = { path = "crates/css" }
pdf2html-layout = { path = "crates/layout" }
pdf2html-parse-html = { path = "crates/parse-html" }
pdf2html-render-pdf = { path = "crates/render-pdf" }
pdf2html-text = { path = "crates/text" }
thiserror = "2"
```

- [ ] **Step 4: Create facade `src/lib.rs`**

```rust
pub use pdf2html_core as core;
pub use pdf2html_css as css;
pub use pdf2html_layout as layout;
pub use pdf2html_parse_html as parse_html;
pub use pdf2html_render_pdf as render_pdf;
pub use pdf2html_text as text;
```

- [ ] **Step 5: Create `crates/core/Cargo.toml` and `src/lib.rs`**

```toml
[package]
name = "pdf2html-core"
version = "0.1.0"
edition = "2021"

[dependencies]
thiserror = "2"
```

```rust
// crates/core/src/lib.rs
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
```

- [ ] **Step 6: Create remaining crate skeletons**

Each of these follows the same pattern. Create `Cargo.toml` + `src/lib.rs` for each:

**`crates/text/Cargo.toml`:**
```toml
[package]
name = "pdf2html-text"
version = "0.1.0"
edition = "2021"

[dependencies]
pdf2html-core = { path = "../core" }
ttf-parser = "0.25"
thiserror = "2"
```

**`crates/parse-html/Cargo.toml`:**
```toml
[package]
name = "pdf2html-parse-html"
version = "0.1.0"
edition = "2021"

[dependencies]
pdf2html-core = { path = "../core" }
html5ever = "0.29"
markup5ever_rcdom = "0.4"
thiserror = "2"
```

**`crates/css/Cargo.toml`:**
```toml
[package]
name = "pdf2html-css"
version = "0.1.0"
edition = "2021"

[dependencies]
pdf2html-core = { path = "../core" }
pdf2html-parse-html = { path = "../parse-html" }
lightningcss = "1.0.0-alpha.71"
thiserror = "2"
```

**`crates/layout/Cargo.toml`:**
```toml
[package]
name = "pdf2html-layout"
version = "0.1.0"
edition = "2021"

[dependencies]
pdf2html-core = { path = "../core" }
pdf2html-text = { path = "../text" }
thiserror = "2"
```

**`crates/render-pdf/Cargo.toml`:**
```toml
[package]
name = "pdf2html-render-pdf"
version = "0.1.0"
edition = "2021"

[dependencies]
pdf2html-core = { path = "../core" }
pdf2html-layout = { path = "../layout" }
pdf2html-text = { path = "../text" }
krilla = "0.7"
thiserror = "2"
```

**`cli/Cargo.toml`:**
```toml
[package]
name = "pdf2html-cli"
version = "0.1.0"
edition = "2021"

[dependencies]
pdf2html = { path = ".." }
clap = { version = "4.6", features = ["derive"] }
anyhow = "1"
```

Each `src/lib.rs` (for library crates) is just:
```rust
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
```

`cli/src/main.rs`:
```rust
fn main() {
    println!("pdf2html v{}", pdf2html::core::version());
}
```

- [ ] **Step 7: Create test fixtures directory**

```bash
mkdir -p tests/fixtures
touch tests/fixtures/.gitkeep
```

- [ ] **Step 8: Download test font**

Download a small open-source font for test fixtures:

```bash
curl -L -o tests/fixtures/Roboto-Regular.ttf \
  "https://github.com/google/fonts/raw/main/ofl/roboto/Roboto%5Bwdth%2Cwght%5D.ttf"
```

If the variable font URL fails, use any Roboto .ttf from Google Fonts. The exact file doesn't matter — tests just need any valid TTF file.

- [ ] **Step 9: Verify workspace compiles**

```bash
cargo build --workspace
```

Expected: compiles with no errors. May have unused warnings — that's fine.

- [ ] **Step 10: Commit**

```bash
git add -A
git commit -m "feat: scaffold Cargo workspace with 8 crates for Phase 1"
```

---

### Task 2: Core IR Types

**Files:**
- Create: `crates/core/src/geometry.rs`
- Create: `crates/core/src/style.rs`
- Create: `crates/core/src/node.rs`
- Modify: `crates/core/src/lib.rs`

**Interfaces:**
- Consumes: nothing
- Produces:
  - `geometry::Point { x: f32, y: f32 }`
  - `geometry::Size { width: f32, height: f32 }`
  - `geometry::Rect { x: f32, y: f32, width: f32, height: f32 }`
  - `geometry::Sides { top: f32, right: f32, bottom: f32, left: f32 }`
  - `style::Display` enum (`Block`, `Inline`, `InlineBlock`, `None`)
  - `style::Dimension` enum (`Auto`, `Px(f32)`, `Percent(f32)`)
  - `style::FontStyle` enum (`Normal`, `Italic`)
  - `style::Color { r: u8, g: u8, b: u8, a: f32 }`
  - `style::BoxModel { margin: Sides, padding: Sides, border_width: Sides }`
  - `style::SizeProps { width: Dimension, height: Dimension }`
  - `style::TypographyProps { font_family: Vec<String>, font_size: f32, font_weight: u16, font_style: FontStyle, line_height: f32, color: Color }`
  - `style::BorderStyle` enum (`None`, `Solid`, `Dashed`, `Dotted`)
  - `style::BorderProps { top_style: BorderStyle, top_color: Color, ... (each side) }`
  - `style::ComputedStyles` (aggregates all above, derives `Default`)
  - `node::NodeId(usize)` — Copy, Eq, Hash
  - `node::NodeKind` enum (`Document`, `Element { tag, attrs, styles }`, `Text { content, styles }`)
  - `node::Document` — arena-allocated tree with `fn new() -> Self`, `fn add_node(kind, parent) -> NodeId`, `fn node(id) -> &Node`, `fn node_mut(id) -> &mut Node`, `fn root() -> NodeId`, `fn children(id) -> &[NodeId]`

- [ ] **Step 1: Write tests for geometry types**

```rust
// crates/core/src/geometry.rs
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_contains_point() {
        let r = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert!(r.contains(Point::new(50.0, 40.0)));
        assert!(!r.contains(Point::new(5.0, 40.0)));
    }

    #[test]
    fn sides_horizontal_vertical() {
        let s = Sides::new(10.0, 20.0, 30.0, 40.0);
        assert_eq!(s.horizontal(), 60.0); // left + right
        assert_eq!(s.vertical(), 40.0);   // top + bottom
    }
}
```

- [ ] **Step 2: Implement geometry types**

```rust
// crates/core/src/geometry.rs

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.x + self.width
            && p.y >= self.y && p.y <= self.y + self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sides {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Sides {
    pub fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self { top, right, bottom, left }
    }

    pub fn all(value: f32) -> Self {
        Self::new(value, value, value, value)
    }

    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}
```

- [ ] **Step 3: Run geometry tests**

```bash
cargo test -p pdf2html-core -- geometry
```

Expected: 2 tests pass.

- [ ] **Step 4: Write tests for style types**

```rust
// crates/core/src/style.rs
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_computed_styles() {
        let s = ComputedStyles::default();
        assert_eq!(s.display, Display::Block);
        assert_eq!(s.typography.font_size, 16.0);
        assert_eq!(s.typography.font_weight, 400);
        assert_eq!(s.typography.color, Color::BLACK);
        assert_eq!(s.color.background_color, Color::TRANSPARENT);
    }

    #[test]
    fn color_constants() {
        assert_eq!(Color::BLACK, Color { r: 0, g: 0, b: 0, a: 1.0 });
        assert_eq!(Color::WHITE, Color { r: 255, g: 255, b: 255, a: 1.0 });
        assert_eq!(Color::TRANSPARENT, Color { r: 0, g: 0, b: 0, a: 0.0 });
    }

    #[test]
    fn dimension_resolve_px() {
        assert_eq!(Dimension::Px(100.0).resolve(400.0), Some(100.0));
        assert_eq!(Dimension::Percent(50.0).resolve(400.0), Some(200.0));
        assert_eq!(Dimension::Auto.resolve(400.0), None);
    }
}
```

- [ ] **Step 5: Implement style types**

```rust
// crates/core/src/style.rs

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Display {
    #[default]
    Block,
    Inline,
    InlineBlock,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Dimension {
    #[default]
    Auto,
    Px(f32),
    Percent(f32),
}

impl Dimension {
    pub fn resolve(&self, containing: f32) -> Option<f32> {
        match self {
            Dimension::Auto => None,
            Dimension::Px(v) => Some(*v),
            Dimension::Percent(p) => Some(containing * p / 100.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

impl Color {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0, a: 1.0 };
    pub const WHITE: Self = Self { r: 255, g: 255, b: 255, a: 1.0 };
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0.0 };

    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 1.0 }
    }

    pub fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::BLACK
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FontStyle {
    #[default]
    Normal,
    Italic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderStyle {
    #[default]
    None,
    Solid,
    Dashed,
    Dotted,
}

use crate::geometry::Sides;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BoxModel {
    pub margin: Sides,
    pub padding: Sides,
    pub border_width: Sides,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SizeProps {
    pub width: Dimension,
    pub height: Dimension,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypographyProps {
    pub font_family: Vec<String>,
    pub font_size: f32,
    pub font_weight: u16,
    pub font_style: FontStyle,
    pub line_height: f32,
    pub color: Color,
}

impl Default for TypographyProps {
    fn default() -> Self {
        Self {
            font_family: vec!["sans-serif".to_string()],
            font_size: 16.0,
            font_weight: 400,
            font_style: FontStyle::Normal,
            line_height: 19.2, // 1.2 * 16
            color: Color::BLACK,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BorderProps {
    pub top_style: BorderStyle,
    pub top_color: Color,
    pub right_style: BorderStyle,
    pub right_color: Color,
    pub bottom_style: BorderStyle,
    pub bottom_color: Color,
    pub left_style: BorderStyle,
    pub left_color: Color,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColorProps {
    pub background_color: Color,
}

impl Default for ColorProps {
    fn default() -> Self {
        Self {
            background_color: Color::TRANSPARENT,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComputedStyles {
    pub display: Display,
    pub box_model: BoxModel,
    pub size: SizeProps,
    pub typography: TypographyProps,
    pub color: ColorProps,
    pub border: BorderProps,
}
```

- [ ] **Step 6: Run style tests**

```bash
cargo test -p pdf2html-core -- style
```

Expected: 3 tests pass.

- [ ] **Step 7: Write tests for Document arena**

```rust
// crates/core/src/node.rs
#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::ComputedStyles;

    #[test]
    fn document_add_and_retrieve_nodes() {
        let mut doc = Document::new();
        let root = doc.root();

        let p = doc.add_node(
            NodeKind::Element {
                tag: "p".to_string(),
                attributes: Default::default(),
                styles: ComputedStyles::default(),
            },
            Some(root),
        );

        let text = doc.add_node(
            NodeKind::Text {
                content: "Hello".to_string(),
                styles: ComputedStyles::default(),
            },
            Some(p),
        );

        assert_eq!(doc.children(root), &[p]);
        assert_eq!(doc.children(p), &[text]);
        assert_eq!(doc.node(p).parent, Some(root));
        assert_eq!(doc.node(text).parent, Some(p));
    }

    #[test]
    fn node_kind_is_text() {
        let kind = NodeKind::Text {
            content: "hi".to_string(),
            styles: ComputedStyles::default(),
        };
        assert!(matches!(kind, NodeKind::Text { .. }));
    }
}
```

- [ ] **Step 8: Implement Document arena and node types**

```rust
// crates/core/src/node.rs
use std::collections::HashMap;
use crate::style::ComputedStyles;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(pub usize);

#[derive(Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
}

#[derive(Debug)]
pub enum NodeKind {
    Document,
    Element {
        tag: String,
        attributes: HashMap<String, String>,
        styles: ComputedStyles,
    },
    Text {
        content: String,
        styles: ComputedStyles,
    },
}

impl NodeKind {
    pub fn styles(&self) -> Option<&ComputedStyles> {
        match self {
            NodeKind::Element { styles, .. } => Some(styles),
            NodeKind::Text { styles, .. } => Some(styles),
            NodeKind::Document => None,
        }
    }

    pub fn styles_mut(&mut self) -> Option<&mut ComputedStyles> {
        match self {
            NodeKind::Element { styles, .. } => Some(styles),
            NodeKind::Text { styles, .. } => Some(styles),
            NodeKind::Document => None,
        }
    }
}

#[derive(Debug)]
pub struct Document {
    nodes: Vec<Node>,
    root: NodeId,
}

impl Document {
    pub fn new() -> Self {
        let mut doc = Self {
            nodes: Vec::new(),
            root: NodeId(0),
        };
        doc.nodes.push(Node {
            kind: NodeKind::Document,
            parent: None,
            children: Vec::new(),
        });
        doc
    }

    pub fn root(&self) -> NodeId {
        self.root
    }

    pub fn add_node(&mut self, kind: NodeKind, parent: Option<NodeId>) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            kind,
            parent,
            children: Vec::new(),
        });
        if let Some(parent_id) = parent {
            self.nodes[parent_id.0].children.push(id);
        }
        id
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0]
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        &self.nodes[id.0].children
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

impl Default for Document {
    fn default() -> Self {
        Self::new()
    }
}
```

- [ ] **Step 9: Update `crates/core/src/lib.rs` to expose modules**

```rust
pub mod geometry;
pub mod node;
pub mod style;
```

- [ ] **Step 10: Run all core tests**

```bash
cargo test -p pdf2html-core
```

Expected: 5 tests pass (2 geometry + 3 style).

Wait — the node tests too. Expected: 7 tests pass.

- [ ] **Step 11: Commit**

```bash
git add crates/core/
git commit -m "feat(core): add IR types — geometry, styles, document arena"
```

---

### Task 3: Text Metrics Engine

**Files:**
- Create: `crates/text/src/metrics.rs`
- Create: `crates/text/src/error.rs`
- Modify: `crates/text/src/lib.rs`

**Interfaces:**
- Consumes: `pdf2html_core::style::TypographyProps` (font_family, font_size, font_weight, font_style)
- Produces:
  - `FontContext::new() -> Self`
  - `FontContext::load_font_file(path: &Path) -> Result<FontId>`
  - `FontContext::font_data(id: FontId) -> &[u8]` (raw TTF bytes, needed by render-pdf for krilla)
  - `FontContext::match_font(family: &str, weight: u16, style: FontStyle) -> Option<FontId>`
  - `FontContext::measure_char(font: FontId, ch: char, font_size: f32) -> f32` (advance width in px)
  - `FontContext::measure_text(font: FontId, text: &str, font_size: f32) -> TextMetrics`
  - `FontContext::line_metrics(font: FontId, font_size: f32) -> LineMetrics`
  - `TextMetrics { width: f32 }`
  - `LineMetrics { ascent: f32, descent: f32, line_gap: f32 }`
  - `FontId(usize)` — Copy, Eq, Hash

- [ ] **Step 1: Write error type**

```rust
// crates/text/src/error.rs
#[derive(Debug, thiserror::Error)]
pub enum TextError {
    #[error("failed to read font file: {0}")]
    IoError(#[from] std::io::Error),
    #[error("failed to parse font: {path}")]
    FontParseError { path: String },
    #[error("no font matched for family={family} weight={weight}")]
    NoFontMatch { family: String, weight: u16 },
    #[error("invalid font id: {0:?}")]
    InvalidFontId(FontId),
}

use crate::FontId;
```

- [ ] **Step 2: Write tests for font loading and measurement**

```rust
// crates/text/src/metrics.rs
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn test_font_path() -> std::path::PathBuf {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/Roboto-Regular.ttf");
        if !path.exists() {
            panic!(
                "Test font not found at {:?}. Run: curl -L -o tests/fixtures/Roboto-Regular.ttf \
                 'https://github.com/google/fonts/raw/main/ofl/roboto/Roboto%5Bwdth%2Cwght%5D.ttf'",
                path
            );
        }
        path
    }

    #[test]
    fn load_font_file() {
        let mut ctx = FontContext::new();
        let id = ctx.load_font_file(&test_font_path()).unwrap();
        assert_eq!(id, FontId(0));
        assert!(!ctx.font_data(id).is_empty());
    }

    #[test]
    fn measure_char_nonzero_width() {
        let mut ctx = FontContext::new();
        let id = ctx.load_font_file(&test_font_path()).unwrap();
        let width = ctx.measure_char(id, 'A', 16.0);
        assert!(width > 0.0, "char 'A' should have nonzero width");
        assert!(width < 20.0, "char 'A' at 16px should be less than 20px wide");
    }

    #[test]
    fn measure_text_wider_than_single_char() {
        let mut ctx = FontContext::new();
        let id = ctx.load_font_file(&test_font_path()).unwrap();
        let single = ctx.measure_text(id, "A", 16.0);
        let double = ctx.measure_text(id, "AA", 16.0);
        assert!(double.width > single.width);
    }

    #[test]
    fn line_metrics_reasonable() {
        let mut ctx = FontContext::new();
        let id = ctx.load_font_file(&test_font_path()).unwrap();
        let lm = ctx.line_metrics(id, 16.0);
        assert!(lm.ascent > 0.0);
        assert!(lm.descent < 0.0); // descent is negative (below baseline)
    }

    #[test]
    fn match_font_by_family() {
        let mut ctx = FontContext::new();
        let id = ctx.load_font_file(&test_font_path()).unwrap();
        let matched = ctx.match_font("Roboto", 400, pdf2html_core::style::FontStyle::Normal);
        assert_eq!(matched, Some(id));
    }
}
```

- [ ] **Step 3: Run tests to verify they fail**

```bash
cargo test -p pdf2html-text
```

Expected: compilation errors (types don't exist yet).

- [ ] **Step 4: Implement FontContext**

```rust
// crates/text/src/metrics.rs
use std::path::Path;
use crate::error::TextError;
use pdf2html_core::style::FontStyle;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontId(pub usize);

#[derive(Debug)]
pub struct TextMetrics {
    pub width: f32,
}

#[derive(Debug)]
pub struct LineMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
}

struct LoadedFont {
    data: Vec<u8>,
    family_name: String,
    weight: u16,
    style: FontStyle,
}

#[derive(Debug, Default)]
pub struct FontContext {
    fonts: Vec<LoadedFont>,
}

impl std::fmt::Debug for LoadedFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedFont")
            .field("family_name", &self.family_name)
            .field("weight", &self.weight)
            .field("data_len", &self.data.len())
            .finish()
    }
}

impl FontContext {
    pub fn new() -> Self {
        Self { fonts: Vec::new() }
    }

    pub fn load_font_file(&mut self, path: &Path) -> Result<FontId, TextError> {
        let data = std::fs::read(path).map_err(TextError::IoError)?;
        let face = ttf_parser::Face::parse(&data, 0)
            .map_err(|_| TextError::FontParseError {
                path: path.display().to_string(),
            })?;

        let family_name = face
            .names()
            .into_iter()
            .find(|n| n.name_id == ttf_parser::name_id::FAMILY)
            .and_then(|n| n.to_string())
            .unwrap_or_default();

        let weight = face.weight().to_number();
        let style = if face.is_italic() {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        };

        let id = FontId(self.fonts.len());
        self.fonts.push(LoadedFont {
            data,
            family_name,
            weight,
            style,
        });
        Ok(id)
    }

    pub fn font_data(&self, id: FontId) -> &[u8] {
        &self.fonts[id.0].data
    }

    pub fn match_font(&self, family: &str, weight: u16, style: FontStyle) -> Option<FontId> {
        self.fonts
            .iter()
            .enumerate()
            .find(|(_, f)| {
                f.family_name.eq_ignore_ascii_case(family)
                    && f.weight == weight
                    && f.style == style
            })
            .map(|(i, _)| FontId(i))
    }

    pub fn measure_char(&self, font_id: FontId, ch: char, font_size: f32) -> f32 {
        let font = &self.fonts[font_id.0];
        let face = ttf_parser::Face::parse(&font.data, 0).unwrap();
        let upem = face.units_per_em() as f32;
        let glyph_id = face.glyph_index(ch).unwrap_or(ttf_parser::GlyphId(0));
        let advance = face.glyph_hor_advance(glyph_id).unwrap_or(0) as f32;
        advance * font_size / upem
    }

    pub fn measure_text(&self, font_id: FontId, text: &str, font_size: f32) -> TextMetrics {
        let width: f32 = text.chars().map(|c| self.measure_char(font_id, c, font_size)).sum();
        TextMetrics { width }
    }

    pub fn line_metrics(&self, font_id: FontId, font_size: f32) -> LineMetrics {
        let font = &self.fonts[font_id.0];
        let face = ttf_parser::Face::parse(&font.data, 0).unwrap();
        let upem = face.units_per_em() as f32;
        let scale = font_size / upem;
        LineMetrics {
            ascent: face.ascender() as f32 * scale,
            descent: face.descender() as f32 * scale,
            line_gap: face.line_gap() as f32 * scale,
        }
    }
}
```

- [ ] **Step 5: Update `crates/text/src/lib.rs`**

```rust
pub mod error;
pub mod metrics;

pub use error::TextError;
pub use metrics::{FontContext, FontId, LineMetrics, TextMetrics};
```

- [ ] **Step 6: Run tests**

```bash
cargo test -p pdf2html-text
```

Expected: 5 tests pass (assuming test font exists). If the font file is missing, tests panic with a helpful download message.

- [ ] **Step 7: Commit**

```bash
git add crates/text/
git commit -m "feat(text): add font loading and text measurement via ttf-parser"
```

---

### Task 4: HTML Parser

**Files:**
- Create: `crates/parse-html/src/dom.rs`
- Create: `crates/parse-html/src/error.rs`
- Modify: `crates/parse-html/src/lib.rs`

**Interfaces:**
- Consumes: nothing from other crates (uses html5ever directly)
- Produces:
  - `ParsedHtml { dom: DomDocument, stylesheets: Vec<String> }`
  - `parse_html(html: &str) -> Result<ParsedHtml>`
  - `DomDocument` — arena-allocated DOM tree (separate from IR Document)
  - `DomNodeId(usize)` — Copy
  - `DomNode { kind: DomNodeKind, parent: Option<DomNodeId>, children: Vec<DomNodeId> }`
  - `DomNodeKind::Element { tag: String, attributes: HashMap<String, String> }`
  - `DomNodeKind::Text { content: String }`
  - `DomDocument::root() -> DomNodeId`
  - `DomDocument::node(id) -> &DomNode`
  - `DomDocument::children(id) -> &[DomNodeId]`

- [ ] **Step 1: Write error type**

```rust
// crates/parse-html/src/error.rs
#[derive(Debug, thiserror::Error)]
pub enum HtmlParseError {
    #[error("failed to parse HTML: {0}")]
    ParseError(String),
}
```

- [ ] **Step 2: Write tests**

```rust
// crates/parse-html/src/dom.rs
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_paragraph() {
        let html = "<p>Hello</p>";
        let parsed = parse_html(html).unwrap();
        // Find the <p> element (skip html/head/body wrapper nodes)
        let body = find_element(&parsed.dom, "body").expect("should have body");
        let p = parsed.dom.children(body).iter()
            .find(|id| matches!(&parsed.dom.node(**id).kind, DomNodeKind::Element { tag, .. } if tag == "p"))
            .expect("should have <p>");
        let text_nodes = parsed.dom.children(*p);
        assert_eq!(text_nodes.len(), 1);
        match &parsed.dom.node(text_nodes[0]).kind {
            DomNodeKind::Text { content } => assert_eq!(content, "Hello"),
            other => panic!("expected text node, got {:?}", other),
        }
    }

    #[test]
    fn extract_style_block() {
        let html = r#"<html><head><style>p { color: red; }</style></head><body><p>Hi</p></body></html>"#;
        let parsed = parse_html(html).unwrap();
        assert_eq!(parsed.stylesheets.len(), 1);
        assert!(parsed.stylesheets[0].contains("color: red"));
    }

    #[test]
    fn extract_inline_style() {
        let html = r#"<p style="font-size: 20px">Hi</p>"#;
        let parsed = parse_html(html).unwrap();
        let p = find_element(&parsed.dom, "p").unwrap();
        let attrs = match &parsed.dom.node(p).kind {
            DomNodeKind::Element { attributes, .. } => attributes,
            _ => panic!("expected element"),
        };
        assert_eq!(attrs.get("style").unwrap(), "font-size: 20px");
    }

    fn find_element(dom: &DomDocument, tag_name: &str) -> Option<DomNodeId> {
        find_element_recursive(dom, dom.root(), tag_name)
    }

    fn find_element_recursive(dom: &DomDocument, id: DomNodeId, tag_name: &str) -> Option<DomNodeId> {
        if let DomNodeKind::Element { tag, .. } = &dom.node(id).kind {
            if tag == tag_name {
                return Some(id);
            }
        }
        for child in dom.children(id) {
            if let Some(found) = find_element_recursive(dom, *child, tag_name) {
                return Some(found);
            }
        }
        None
    }
}
```

- [ ] **Step 3: Implement DOM types and parser**

```rust
// crates/parse-html/src/dom.rs
use std::collections::HashMap;
use html5ever::parse_document;
use html5ever::tendril::TendrilSink;
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use crate::error::HtmlParseError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DomNodeId(pub usize);

#[derive(Debug)]
pub struct DomNode {
    pub kind: DomNodeKind,
    pub parent: Option<DomNodeId>,
    pub children: Vec<DomNodeId>,
}

#[derive(Debug)]
pub enum DomNodeKind {
    Document,
    Element {
        tag: String,
        attributes: HashMap<String, String>,
    },
    Text {
        content: String,
    },
}

#[derive(Debug)]
pub struct DomDocument {
    nodes: Vec<DomNode>,
    root: DomNodeId,
}

impl DomDocument {
    pub fn root(&self) -> DomNodeId {
        self.root
    }

    pub fn node(&self, id: DomNodeId) -> &DomNode {
        &self.nodes[id.0]
    }

    pub fn children(&self, id: DomNodeId) -> &[DomNodeId] {
        &self.nodes[id.0].children
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

#[derive(Debug)]
pub struct ParsedHtml {
    pub dom: DomDocument,
    pub stylesheets: Vec<String>,
}

pub fn parse_html(html: &str) -> Result<ParsedHtml, HtmlParseError> {
    let rc_dom = parse_document(RcDom::default(), Default::default())
        .from_utf8()
        .read_from(&mut html.as_bytes())
        .map_err(|e| HtmlParseError::ParseError(format!("{:?}", e)))?;

    let mut nodes = Vec::new();
    let mut stylesheets = Vec::new();

    convert_node(&rc_dom.document, None, &mut nodes, &mut stylesheets);

    Ok(ParsedHtml {
        dom: DomDocument {
            root: DomNodeId(0),
            nodes,
        },
        stylesheets,
    })
}

fn convert_node(
    handle: &Handle,
    parent: Option<DomNodeId>,
    nodes: &mut Vec<DomNode>,
    stylesheets: &mut Vec<String>,
) {
    let id = DomNodeId(nodes.len());
    let kind = match &handle.data {
        NodeData::Document => DomNodeKind::Document,
        NodeData::Element { ref name, ref attrs, .. } => {
            let tag = name.local.to_string();
            let attributes: HashMap<String, String> = attrs
                .borrow()
                .iter()
                .map(|a| (a.name.local.to_string(), a.value.to_string()))
                .collect();
            DomNodeKind::Element { tag, attributes }
        }
        NodeData::Text { ref contents } => {
            let content = contents.borrow().to_string();
            DomNodeKind::Text { content }
        }
        _ => {
            // Skip comments, doctypes, processing instructions
            // Still recurse into children though
            for child in handle.children.borrow().iter() {
                convert_node(child, parent, nodes, stylesheets);
            }
            return;
        }
    };

    nodes.push(DomNode {
        kind,
        parent,
        children: Vec::new(),
    });

    if let Some(parent_id) = parent {
        nodes[parent_id.0].children.push(id);
    }

    // Extract <style> contents
    if let DomNodeKind::Element { ref tag, .. } = nodes[id.0].kind {
        if tag == "style" {
            let mut css = String::new();
            for child in handle.children.borrow().iter() {
                if let NodeData::Text { ref contents } = child.data {
                    css.push_str(&contents.borrow());
                }
            }
            if !css.is_empty() {
                stylesheets.push(css);
            }
        }
    }

    for child in handle.children.borrow().iter() {
        convert_node(child, Some(id), nodes, stylesheets);
    }
}
```

- [ ] **Step 4: Update `crates/parse-html/src/lib.rs`**

```rust
pub mod dom;
pub mod error;

pub use dom::{parse_html, DomDocument, DomNode, DomNodeId, DomNodeKind, ParsedHtml};
pub use error::HtmlParseError;
```

- [ ] **Step 5: Run tests**

```bash
cargo test -p pdf2html-parse-html
```

Expected: 3 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/parse-html/
git commit -m "feat(parse-html): parse HTML via html5ever into DomDocument tree"
```

---

### Task 5: CSS Cascade

**Files:**
- Create: `crates/css/src/error.rs`
- Create: `crates/css/src/selector.rs`
- Create: `crates/css/src/cascade.rs`
- Create: `crates/css/src/resolve.rs`
- Modify: `crates/css/src/lib.rs`

**Interfaces:**
- Consumes:
  - `pdf2html_parse_html::{ParsedHtml, DomDocument, DomNodeId, DomNodeKind}`
  - `pdf2html_core::style::*` (ComputedStyles and all sub-types)
  - `pdf2html_core::node::{Document, NodeKind, NodeId}`
- Produces:
  - `StyleResolver::new() -> Self`
  - `StyleResolver::add_stylesheet(css: &str) -> Result<()>`
  - `StyleResolver::resolve(parsed: &ParsedHtml) -> Result<Document>` — converts DomDocument → IR Document with computed styles

- [ ] **Step 1: Write error type**

```rust
// crates/css/src/error.rs
#[derive(Debug, thiserror::Error)]
pub enum CssError {
    #[error("failed to parse CSS: {0}")]
    ParseError(String),
}
```

- [ ] **Step 2: Write selector matching tests**

```rust
// crates/css/src/selector.rs
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn attrs(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn match_tag_selector() {
        assert!(matches_simple_selector(&SimpleSelector::Tag("p".into()), "p", &HashMap::new()));
        assert!(!matches_simple_selector(&SimpleSelector::Tag("div".into()), "p", &HashMap::new()));
    }

    #[test]
    fn match_class_selector() {
        let a = attrs(&[("class", "foo bar")]);
        assert!(matches_simple_selector(&SimpleSelector::Class("foo".into()), "div", &a));
        assert!(matches_simple_selector(&SimpleSelector::Class("bar".into()), "div", &a));
        assert!(!matches_simple_selector(&SimpleSelector::Class("baz".into()), "div", &a));
    }

    #[test]
    fn match_id_selector() {
        let a = attrs(&[("id", "main")]);
        assert!(matches_simple_selector(&SimpleSelector::Id("main".into()), "div", &a));
        assert!(!matches_simple_selector(&SimpleSelector::Id("other".into()), "div", &a));
    }

    #[test]
    fn specificity_ordering() {
        let tag = Specificity(0, 0, 1);
        let class = Specificity(0, 1, 0);
        let id = Specificity(1, 0, 0);
        assert!(id > class);
        assert!(class > tag);
    }
}
```

- [ ] **Step 3: Implement selector matching**

```rust
// crates/css/src/selector.rs
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Specificity(pub u32, pub u32, pub u32); // (id, class, tag)

#[derive(Debug, Clone)]
pub enum SimpleSelector {
    Tag(String),
    Class(String),
    Id(String),
    Universal,
}

#[derive(Debug, Clone)]
pub struct Selector {
    pub parts: Vec<SimpleSelector>,
}

impl Selector {
    pub fn specificity(&self) -> Specificity {
        let mut ids = 0u32;
        let mut classes = 0u32;
        let mut tags = 0u32;
        for part in &self.parts {
            match part {
                SimpleSelector::Id(_) => ids += 1,
                SimpleSelector::Class(_) => classes += 1,
                SimpleSelector::Tag(_) => tags += 1,
                SimpleSelector::Universal => {}
            }
        }
        Specificity(ids, classes, tags)
    }

    pub fn matches(&self, tag: &str, attributes: &HashMap<String, String>) -> bool {
        self.parts.iter().all(|part| matches_simple_selector(part, tag, attributes))
    }
}

pub fn matches_simple_selector(
    selector: &SimpleSelector,
    tag: &str,
    attributes: &HashMap<String, String>,
) -> bool {
    match selector {
        SimpleSelector::Tag(t) => t == tag,
        SimpleSelector::Class(c) => attributes
            .get("class")
            .map(|classes| classes.split_whitespace().any(|cls| cls == c))
            .unwrap_or(false),
        SimpleSelector::Id(id) => attributes
            .get("id")
            .map(|val| val == id)
            .unwrap_or(false),
        SimpleSelector::Universal => true,
    }
}
```

- [ ] **Step 4: Run selector tests**

```bash
cargo test -p pdf2html-css -- selector
```

Expected: 4 tests pass.

- [ ] **Step 5: Write cascade tests**

```rust
// crates/css/src/cascade.rs
#[cfg(test)]
mod tests {
    use super::*;
    use pdf2html_parse_html::parse_html;
    use pdf2html_core::style::{Display, Color};

    #[test]
    fn resolve_tag_color() {
        let html = "<p>Hello</p>";
        let css = "p { color: red; }";
        let parsed = parse_html(html).unwrap();
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet(css).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        // Find the <p> element in the IR
        let root = doc.root();
        let p_id = find_element_in_doc(&doc, root, "p").expect("should have <p>");
        let styles = doc.node(p_id).kind.styles().unwrap();
        assert_eq!(styles.typography.color, Color::rgb(255, 0, 0));
    }

    #[test]
    fn resolve_display_none() {
        let html = "<div>Visible</div><div class='hidden'>Hidden</div>";
        let css = ".hidden { display: none; }";
        let parsed = parse_html(html).unwrap();
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet(css).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let root = doc.root();
        let divs: Vec<_> = find_all_elements(&doc, root, "div");
        assert_eq!(divs.len(), 2);
        let hidden = divs.iter()
            .find(|id| {
                let styles = doc.node(**id).kind.styles().unwrap();
                styles.display == Display::None
            });
        assert!(hidden.is_some(), "one div should have display:none");
    }

    #[test]
    fn specificity_id_beats_class() {
        let html = r#"<p id="special" class="normal">Text</p>"#;
        let css = ".normal { color: blue; } #special { color: green; }";
        let parsed = parse_html(html).unwrap();
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet(css).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let p_id = find_element_in_doc(&doc, doc.root(), "p").unwrap();
        let styles = doc.node(p_id).kind.styles().unwrap();
        assert_eq!(styles.typography.color, Color::rgb(0, 128, 0)); // green
    }

    #[test]
    fn inline_style_wins() {
        let html = r#"<p style="color: blue">Text</p>"#;
        let css = "p { color: red; }";
        let parsed = parse_html(html).unwrap();
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet(css).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let p_id = find_element_in_doc(&doc, doc.root(), "p").unwrap();
        let styles = doc.node(p_id).kind.styles().unwrap();
        assert_eq!(styles.typography.color, Color::rgb(0, 0, 255));
    }

    #[test]
    fn font_size_em_resolves() {
        let html = "<div><p>Text</p></div>";
        let css = "div { font-size: 20px; } p { font-size: 2em; }";
        let parsed = parse_html(html).unwrap();
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet(css).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let p_id = find_element_in_doc(&doc, doc.root(), "p").unwrap();
        let styles = doc.node(p_id).kind.styles().unwrap();
        assert_eq!(styles.typography.font_size, 40.0);
    }

    #[test]
    fn color_inherits_to_text_node() {
        let html = "<p>Hello</p>";
        let css = "p { color: red; }";
        let parsed = parse_html(html).unwrap();
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet(css).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let p_id = find_element_in_doc(&doc, doc.root(), "p").unwrap();
        let text_id = doc.children(p_id)[0];
        let styles = doc.node(text_id).kind.styles().unwrap();
        assert_eq!(styles.typography.color, Color::rgb(255, 0, 0));
    }

    fn find_element_in_doc(doc: &pdf2html_core::node::Document, id: pdf2html_core::node::NodeId, tag_name: &str) -> Option<pdf2html_core::node::NodeId> {
        if let pdf2html_core::node::NodeKind::Element { ref tag, .. } = doc.node(id).kind {
            if tag == tag_name {
                return Some(id);
            }
        }
        for child in doc.children(id) {
            if let Some(found) = find_element_in_doc(doc, *child, tag_name) {
                return Some(found);
            }
        }
        None
    }

    fn find_all_elements(doc: &pdf2html_core::node::Document, id: pdf2html_core::node::NodeId, tag_name: &str) -> Vec<pdf2html_core::node::NodeId> {
        let mut results = Vec::new();
        if let pdf2html_core::node::NodeKind::Element { ref tag, .. } = doc.node(id).kind {
            if tag == tag_name {
                results.push(id);
            }
        }
        for child in doc.children(id) {
            results.extend(find_all_elements(doc, *child, tag_name));
        }
        results
    }
}
```

- [ ] **Step 6: Implement resolve.rs — map LightningCSS properties to our style types**

```rust
// crates/css/src/resolve.rs
use pdf2html_core::style::*;
use pdf2html_core::geometry::Sides;
use lightningcss::properties::Property;
use lightningcss::values::length::LengthPercentageOrAuto;
use lightningcss::values::color::CssColor;

pub fn apply_property(
    property: &Property<'_>,
    styles: &mut ComputedStyles,
    parent_font_size: f32,
) {
    match property {
        Property::Color(color) => {
            if let Some(c) = css_color_to_color(color) {
                styles.typography.color = c;
            }
        }
        Property::BackgroundColor(color) => {
            if let Some(c) = css_color_to_color(color) {
                styles.color.background_color = c;
            }
        }
        Property::Display(display) => {
            styles.display = match display {
                lightningcss::properties::display::Display::Keyword(kw) => {
                    use lightningcss::properties::display::DisplayKeyword;
                    match kw {
                        DisplayKeyword::None => Display::None,
                        DisplayKeyword::Block => Display::Block,
                        DisplayKeyword::Inline => Display::Inline,
                        DisplayKeyword::InlineBlock => Display::InlineBlock,
                        _ => Display::Block,
                    }
                }
                lightningcss::properties::display::Display::Pair(pair) => {
                    use lightningcss::properties::display::DisplayOutside;
                    match pair.outside {
                        DisplayOutside::Inline => Display::Inline,
                        _ => Display::Block,
                    }
                }
            };
        }
        Property::FontSize(font_size) => {
            styles.typography.font_size = resolve_font_size(font_size, parent_font_size);
        }
        Property::FontFamily(families) => {
            styles.typography.font_family = families
                .iter()
                .map(|f| match f {
                    lightningcss::properties::font::FontFamily::FamilyName(name) => name.to_string(),
                    lightningcss::properties::font::FontFamily::Generic(g) => format!("{:?}", g).to_lowercase(),
                })
                .collect();
        }
        Property::FontWeight(weight) => {
            styles.typography.font_weight = match weight {
                lightningcss::properties::font::FontWeight::Absolute(abs) => {
                    match abs {
                        lightningcss::properties::font::AbsoluteFontWeight::Weight(n) => *n as u16,
                        lightningcss::properties::font::AbsoluteFontWeight::Normal => 400,
                        lightningcss::properties::font::AbsoluteFontWeight::Bold => 700,
                    }
                }
                _ => styles.typography.font_weight,
            };
        }
        Property::MarginTop(v) => {
            styles.box_model.margin.top = resolve_length_auto(v, parent_font_size).unwrap_or(0.0);
        }
        Property::MarginRight(v) => {
            styles.box_model.margin.right = resolve_length_auto(v, parent_font_size).unwrap_or(0.0);
        }
        Property::MarginBottom(v) => {
            styles.box_model.margin.bottom = resolve_length_auto(v, parent_font_size).unwrap_or(0.0);
        }
        Property::MarginLeft(v) => {
            styles.box_model.margin.left = resolve_length_auto(v, parent_font_size).unwrap_or(0.0);
        }
        Property::Margin(margin) => {
            styles.box_model.margin = Sides::new(
                resolve_length_auto(&margin.top, parent_font_size).unwrap_or(0.0),
                resolve_length_auto(&margin.right, parent_font_size).unwrap_or(0.0),
                resolve_length_auto(&margin.bottom, parent_font_size).unwrap_or(0.0),
                resolve_length_auto(&margin.left, parent_font_size).unwrap_or(0.0),
            );
        }
        Property::PaddingTop(v) => {
            styles.box_model.padding.top = resolve_length_percentage(v, parent_font_size);
        }
        Property::PaddingRight(v) => {
            styles.box_model.padding.right = resolve_length_percentage(v, parent_font_size);
        }
        Property::PaddingBottom(v) => {
            styles.box_model.padding.bottom = resolve_length_percentage(v, parent_font_size);
        }
        Property::PaddingLeft(v) => {
            styles.box_model.padding.left = resolve_length_percentage(v, parent_font_size);
        }
        Property::Padding(padding) => {
            styles.box_model.padding = Sides::new(
                resolve_length_percentage(&padding.top, parent_font_size),
                resolve_length_percentage(&padding.right, parent_font_size),
                resolve_length_percentage(&padding.bottom, parent_font_size),
                resolve_length_percentage(&padding.left, parent_font_size),
            );
        }
        _ => {} // Unsupported properties silently ignored in Phase 1
    }
}

fn css_color_to_color(css: &CssColor) -> Option<Color> {
    match css {
        CssColor::RGBA(rgba) => Some(Color::rgba(rgba.red, rgba.green, rgba.blue, rgba.alpha_f32())),
        CssColor::CurrentColor => None, // inherit from parent
        _ => None,
    }
}

fn resolve_font_size(
    fs: &lightningcss::properties::font::FontSize,
    parent_font_size: f32,
) -> f32 {
    use lightningcss::properties::font::FontSize;
    match fs {
        FontSize::Length(lp) => resolve_length_percentage_value(lp, parent_font_size),
        FontSize::Absolute(abs) => {
            use lightningcss::properties::font::AbsoluteFontSize;
            match abs {
                AbsoluteFontSize::XXSmall => 9.0,
                AbsoluteFontSize::XSmall => 10.0,
                AbsoluteFontSize::Small => 13.0,
                AbsoluteFontSize::Medium => 16.0,
                AbsoluteFontSize::Large => 18.0,
                AbsoluteFontSize::XLarge => 24.0,
                AbsoluteFontSize::XXLarge => 32.0,
                _ => 16.0,
            }
        }
        _ => parent_font_size,
    }
}

fn resolve_length_auto(
    value: &LengthPercentageOrAuto,
    parent_font_size: f32,
) -> Option<f32> {
    match value {
        LengthPercentageOrAuto::Auto => None,
        LengthPercentageOrAuto::LengthPercentage(lp) => Some(resolve_length_percentage(lp, parent_font_size)),
    }
}

fn resolve_length_percentage(
    lp: &lightningcss::values::length::LengthPercentage,
    parent_font_size: f32,
) -> f32 {
    resolve_length_percentage_value(lp, parent_font_size)
}

fn resolve_length_percentage_value(
    lp: &lightningcss::values::length::LengthPercentage,
    parent_font_size: f32,
) -> f32 {
    use lightningcss::values::length::LengthPercentage;
    match lp {
        LengthPercentage::Dimension(dim) => resolve_length_value(dim, parent_font_size),
        LengthPercentage::Percentage(p) => p.0 * parent_font_size, // % of parent font size for font-size
        _ => 0.0,
    }
}

fn resolve_length_value(
    len: &lightningcss::values::length::LengthValue,
    parent_font_size: f32,
) -> f32 {
    use lightningcss::values::length::LengthValue;
    match len {
        LengthValue::Px(v) => *v,
        LengthValue::Em(v) => *v * parent_font_size,
        LengthValue::Rem(v) => *v * 16.0, // root font size is 16px
        LengthValue::Pt(v) => *v * 4.0 / 3.0, // 1pt = 4/3 px
        _ => 0.0,
    }
}
```

Note: The exact LightningCSS types may differ between versions. The implementer should check `docs.rs/lightningcss` for the correct enum variants and adjust the match arms. The structure and logic remain the same — map LightningCSS typed values to our `ComputedStyles` fields.

- [ ] **Step 7: Implement cascade.rs — StyleResolver**

```rust
// crates/css/src/cascade.rs
use std::collections::HashMap;
use lightningcss::stylesheet::{StyleSheet, ParserOptions};
use lightningcss::rules::CssRule;
use lightningcss::properties::Property;
use pdf2html_core::node::{Document, NodeKind, NodeId};
use pdf2html_core::style::ComputedStyles;
use pdf2html_parse_html::{ParsedHtml, DomDocument, DomNodeId, DomNodeKind};
use crate::error::CssError;
use crate::selector::{Selector, SimpleSelector, Specificity};
use crate::resolve::apply_property;

#[derive(Debug, Clone)]
struct CssDeclaration {
    selector: Selector,
    properties: Vec<OwnedProperty>,
    source_order: usize,
}

#[derive(Debug, Clone)]
enum OwnedProperty {
    Color(pdf2html_core::style::Color),
    BackgroundColor(pdf2html_core::style::Color),
    Display(pdf2html_core::style::Display),
    FontSize(f32),
    FontWeight(u16),
    FontFamily(Vec<String>),
    MarginTop(f32), MarginRight(f32), MarginBottom(f32), MarginLeft(f32),
    PaddingTop(f32), PaddingRight(f32), PaddingBottom(f32), PaddingLeft(f32),
}

pub struct StyleResolver {
    rules: Vec<CssDeclaration>,
    next_order: usize,
}

impl StyleResolver {
    pub fn new() -> Self {
        Self {
            rules: Vec::new(),
            next_order: 0,
        }
    }

    pub fn add_stylesheet(&mut self, css: &str) -> Result<(), CssError> {
        let stylesheet = StyleSheet::parse(css, ParserOptions::default())
            .map_err(|e| CssError::ParseError(format!("{:?}", e)))?;

        for rule in &stylesheet.rules.0 {
            if let CssRule::Style(style_rule) = rule {
                let selectors = parse_selectors_from_lightningcss(&style_rule.selectors);
                for selector in selectors {
                    let mut properties = Vec::new();
                    for prop in &style_rule.declarations.declarations {
                        collect_owned_property(prop, &mut properties);
                    }
                    self.rules.push(CssDeclaration {
                        selector,
                        properties,
                        source_order: self.next_order,
                    });
                    self.next_order += 1;
                }
            }
        }
        Ok(())
    }

    pub fn resolve(&self, parsed: &ParsedHtml) -> Result<Document, CssError> {
        for css in &parsed.stylesheets {
            // Note: We need a mutable self here but the method takes &self.
            // The implementer should make this method take &mut self,
            // or pre-parse stylesheets from the HTML before calling resolve.
            // For now, we handle this by creating a combined resolver.
        }

        let mut doc = Document::new();
        let root = doc.root();

        self.convert_dom_to_ir(
            &parsed.dom,
            parsed.dom.root(),
            root,
            &mut doc,
            &ComputedStyles::default(),
        );

        Ok(doc)
    }

    fn convert_dom_to_ir(
        &self,
        dom: &DomDocument,
        dom_id: DomNodeId,
        ir_parent: NodeId,
        doc: &mut Document,
        parent_styles: &ComputedStyles,
    ) {
        let dom_node = dom.node(dom_id);

        match &dom_node.kind {
            DomNodeKind::Document => {
                for child_id in dom.children(dom_id) {
                    self.convert_dom_to_ir(dom, *child_id, ir_parent, doc, parent_styles);
                }
            }
            DomNodeKind::Element { tag, attributes } => {
                let mut styles = self.compute_styles(tag, attributes, parent_styles);

                // Apply inline styles
                if let Some(inline_css) = attributes.get("style") {
                    self.apply_inline_styles(inline_css, &mut styles, parent_styles.typography.font_size);
                }

                let ir_id = doc.add_node(
                    NodeKind::Element {
                        tag: tag.clone(),
                        attributes: attributes.clone(),
                        styles: styles.clone(),
                    },
                    Some(ir_parent),
                );

                for child_id in dom.children(dom_id) {
                    self.convert_dom_to_ir(dom, *child_id, ir_id, doc, &styles);
                }
            }
            DomNodeKind::Text { content } => {
                let trimmed = content.trim();
                if trimmed.is_empty() {
                    return;
                }
                let styles = inherit_styles(parent_styles);
                doc.add_node(
                    NodeKind::Text {
                        content: content.clone(),
                        styles,
                    },
                    Some(ir_parent),
                );
            }
        }
    }

    fn compute_styles(
        &self,
        tag: &str,
        attributes: &HashMap<String, String>,
        parent_styles: &ComputedStyles,
    ) -> ComputedStyles {
        let mut styles = inherit_styles(parent_styles);

        // Apply user-agent defaults for known tags
        apply_ua_defaults(tag, &mut styles);

        // Collect matching rules with specificity
        let mut matched: Vec<(Specificity, usize, &[OwnedProperty])> = self
            .rules
            .iter()
            .filter(|rule| rule.selector.matches(tag, attributes))
            .map(|rule| (rule.selector.specificity(), rule.source_order, rule.properties.as_slice()))
            .collect();

        // Sort by specificity then source order
        matched.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

        // Apply in order (lowest specificity first, highest wins)
        for (_, _, properties) in &matched {
            for prop in *properties {
                apply_owned_property(prop, &mut styles);
            }
        }

        // Resolve line-height based on final font-size
        styles.typography.line_height = styles.typography.font_size * 1.2;

        styles
    }

    fn apply_inline_styles(&self, css: &str, styles: &mut ComputedStyles, parent_font_size: f32) {
        let wrapped = format!("x {{ {} }}", css);
        if let Ok(sheet) = StyleSheet::parse(&wrapped, ParserOptions::default()) {
            for rule in &sheet.rules.0 {
                if let CssRule::Style(style_rule) = rule {
                    for prop in &style_rule.declarations.declarations {
                        apply_property(prop, styles, parent_font_size);
                    }
                }
            }
        }
    }
}

fn inherit_styles(parent: &ComputedStyles) -> ComputedStyles {
    ComputedStyles {
        // Inherited properties
        typography: parent.typography.clone(),
        // Non-inherited properties reset to defaults
        display: pdf2html_core::style::Display::default(),
        box_model: Default::default(),
        size: Default::default(),
        color: Default::default(),
        border: Default::default(),
    }
}

fn apply_ua_defaults(tag: &str, styles: &mut ComputedStyles) {
    use pdf2html_core::style::Display;
    match tag {
        "html" | "body" | "div" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
        | "ul" | "ol" | "li" | "section" | "article" | "header" | "footer" | "main" | "nav" => {
            styles.display = Display::Block;
        }
        "span" | "a" | "strong" | "em" | "b" | "i" | "u" | "code" => {
            styles.display = Display::Inline;
        }
        "head" | "script" | "style" | "meta" | "link" | "title" => {
            styles.display = Display::None;
        }
        _ => {}
    }

    match tag {
        "h1" => { styles.typography.font_size = 32.0; styles.typography.font_weight = 700; styles.box_model.margin = pdf2html_core::geometry::Sides::new(21.44, 0.0, 21.44, 0.0); }
        "h2" => { styles.typography.font_size = 24.0; styles.typography.font_weight = 700; styles.box_model.margin = pdf2html_core::geometry::Sides::new(19.92, 0.0, 19.92, 0.0); }
        "h3" => { styles.typography.font_size = 18.72; styles.typography.font_weight = 700; styles.box_model.margin = pdf2html_core::geometry::Sides::new(18.72, 0.0, 18.72, 0.0); }
        "p" => { styles.box_model.margin = pdf2html_core::geometry::Sides::new(16.0, 0.0, 16.0, 0.0); }
        "strong" | "b" => { styles.typography.font_weight = 700; }
        "em" | "i" => { styles.typography.font_style = pdf2html_core::style::FontStyle::Italic; }
        "body" => { styles.box_model.margin = pdf2html_core::geometry::Sides::all(8.0); }
        _ => {}
    }
}

fn parse_selectors_from_lightningcss(
    selectors: &lightningcss::selector::SelectorList,
) -> Vec<Selector> {
    // LightningCSS parses selectors into a complex structure.
    // For Phase 1, we extract simple selectors (tag, .class, #id) only.
    // The implementer should iterate over the selector components and
    // extract tag names, class names, and IDs.
    // This is a simplified extraction — complex combinators are ignored.

    let selector_string = format!("{}", selectors);
    selector_string
        .split(',')
        .map(|s| parse_simple_selector_string(s.trim()))
        .collect()
}

fn parse_simple_selector_string(s: &str) -> Selector {
    let mut parts = Vec::new();
    let mut current = String::new();

    for ch in s.chars() {
        match ch {
            '.' | '#' => {
                if !current.is_empty() {
                    parts.push(classify_part(&current));
                    current.clear();
                }
                current.push(ch);
            }
            ' ' | '>' | '+' | '~' => {
                if !current.is_empty() {
                    parts.push(classify_part(&current));
                    current.clear();
                }
                // Skip combinators for Phase 1
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        parts.push(classify_part(&current));
    }

    // For Phase 1, only use the LAST part (rightmost subject of the selector)
    if let Some(last) = parts.last() {
        Selector { parts: vec![last.clone()] }
    } else {
        Selector { parts: vec![SimpleSelector::Universal] }
    }
}

fn classify_part(s: &str) -> SimpleSelector {
    if let Some(class) = s.strip_prefix('.') {
        SimpleSelector::Class(class.to_string())
    } else if let Some(id) = s.strip_prefix('#') {
        SimpleSelector::Id(id.to_string())
    } else if s == "*" {
        SimpleSelector::Universal
    } else {
        SimpleSelector::Tag(s.to_string())
    }
}

fn collect_owned_property(prop: &Property<'_>, out: &mut Vec<OwnedProperty>) {
    // Convert LightningCSS Property to our OwnedProperty for storage.
    // This avoids lifetime issues with lightningcss types.
    // The implementer should expand this as more properties are supported.
    match prop {
        Property::Color(c) => {
            if let Some(color) = super::resolve::css_color_to_owned(c) {
                out.push(OwnedProperty::Color(color));
            }
        }
        Property::BackgroundColor(c) => {
            if let Some(color) = super::resolve::css_color_to_owned(c) {
                out.push(OwnedProperty::BackgroundColor(color));
            }
        }
        Property::Display(d) => {
            out.push(OwnedProperty::Display(super::resolve::css_display_to_owned(d)));
        }
        Property::FontSize(fs) => {
            out.push(OwnedProperty::FontSize(super::resolve::css_font_size_to_px(fs, 16.0)));
        }
        Property::FontWeight(fw) => {
            out.push(OwnedProperty::FontWeight(super::resolve::css_font_weight_to_u16(fw)));
        }
        _ => {} // Phase 1: ignore unsupported properties
    }
}

fn apply_owned_property(prop: &OwnedProperty, styles: &mut ComputedStyles) {
    match prop {
        OwnedProperty::Color(c) => styles.typography.color = *c,
        OwnedProperty::BackgroundColor(c) => styles.color.background_color = *c,
        OwnedProperty::Display(d) => styles.display = *d,
        OwnedProperty::FontSize(s) => styles.typography.font_size = *s,
        OwnedProperty::FontWeight(w) => styles.typography.font_weight = *w,
        OwnedProperty::FontFamily(f) => styles.typography.font_family = f.clone(),
        OwnedProperty::MarginTop(v) => styles.box_model.margin.top = *v,
        OwnedProperty::MarginRight(v) => styles.box_model.margin.right = *v,
        OwnedProperty::MarginBottom(v) => styles.box_model.margin.bottom = *v,
        OwnedProperty::MarginLeft(v) => styles.box_model.margin.left = *v,
        OwnedProperty::PaddingTop(v) => styles.box_model.padding.top = *v,
        OwnedProperty::PaddingRight(v) => styles.box_model.padding.right = *v,
        OwnedProperty::PaddingBottom(v) => styles.box_model.padding.bottom = *v,
        OwnedProperty::PaddingLeft(v) => styles.box_model.padding.left = *v,
    }
}
```

The implementer will need to add helper functions `css_color_to_owned`, `css_display_to_owned`, `css_font_size_to_px`, `css_font_weight_to_u16` in `resolve.rs` — these are straightforward conversions that extract concrete values from LightningCSS types. Follow the same patterns as `apply_property` but return owned values instead of mutating styles.

- [ ] **Step 8: Update `crates/css/src/lib.rs`**

```rust
pub mod cascade;
pub mod error;
pub mod resolve;
pub mod selector;

pub use cascade::StyleResolver;
pub use error::CssError;
```

- [ ] **Step 9: Run tests**

```bash
cargo test -p pdf2html-css
```

Expected: 10 tests pass (4 selector + 6 cascade). The cascade tests may require adjustments depending on exact LightningCSS API differences — the implementer should fix match arms as needed while keeping the same test expectations.

- [ ] **Step 10: Commit**

```bash
git add crates/css/
git commit -m "feat(css): CSS parsing, selector matching, cascade, and value resolution"
```

---

### Task 6: Block Layout

**Files:**
- Create: `crates/layout/src/tree.rs`
- Create: `crates/layout/src/block.rs`
- Create: `crates/layout/src/error.rs`
- Modify: `crates/layout/src/lib.rs`

**Interfaces:**
- Consumes:
  - `pdf2html_core::node::{Document, NodeId, NodeKind}`
  - `pdf2html_core::style::{ComputedStyles, Display, Dimension}`
  - `pdf2html_core::geometry::{Rect, Sides}`
- Produces:
  - `LayoutBoxId(usize)` — Copy, Eq
  - `LayoutBox { node_id: NodeId, content_rect: Rect, padding_rect: Rect, border_rect: Rect, margin_rect: Rect, children: Vec<LayoutBoxId> }`
  - `LayoutTree { boxes: Vec<LayoutBox>, root: LayoutBoxId }`
  - `layout_document(doc: &Document, available_width: f32) -> LayoutTree` (Task 7 adds a `fonts: &FontContext` parameter to this signature for inline text measurement)

- [ ] **Step 1: Write error type and tree types**

```rust
// crates/layout/src/error.rs
#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error("layout failed: {0}")]
    LayoutFailed(String),
}
```

```rust
// crates/layout/src/tree.rs
use pdf2html_core::geometry::Rect;
use pdf2html_core::node::NodeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutBoxId(pub usize);

#[derive(Debug, Clone)]
pub struct LayoutBox {
    pub node_id: NodeId,
    pub content_rect: Rect,
    pub padding_rect: Rect,
    pub border_rect: Rect,
    pub margin_rect: Rect,
    pub children: Vec<LayoutBoxId>,
}

#[derive(Debug)]
pub struct LayoutTree {
    pub boxes: Vec<LayoutBox>,
    pub root: LayoutBoxId,
}

impl LayoutTree {
    pub fn new() -> Self {
        Self {
            boxes: Vec::new(),
            root: LayoutBoxId(0),
        }
    }

    pub fn add_box(&mut self, layout_box: LayoutBox) -> LayoutBoxId {
        let id = LayoutBoxId(self.boxes.len());
        self.boxes.push(layout_box);
        id
    }

    pub fn get(&self, id: LayoutBoxId) -> &LayoutBox {
        &self.boxes[id.0]
    }

    pub fn get_mut(&mut self, id: LayoutBoxId) -> &mut LayoutBox {
        &mut self.boxes[id.0]
    }
}

impl Default for LayoutTree {
    fn default() -> Self {
        Self::new()
    }
}
```

- [ ] **Step 2: Write block layout tests**

```rust
// crates/layout/src/block.rs
#[cfg(test)]
mod tests {
    use super::*;
    use pdf2html_core::node::{Document, NodeKind};
    use pdf2html_core::style::*;
    use pdf2html_core::geometry::Sides;

    fn make_doc_with_block(
        width: Dimension,
        margin: Sides,
        padding: Sides,
    ) -> (Document, pdf2html_core::node::NodeId) {
        let mut doc = Document::new();
        let root = doc.root();
        let mut styles = ComputedStyles::default();
        styles.display = Display::Block;
        styles.size.width = width;
        styles.box_model.margin = margin;
        styles.box_model.padding = padding;

        let div = doc.add_node(
            NodeKind::Element {
                tag: "div".to_string(),
                attributes: Default::default(),
                styles,
            },
            Some(root),
        );
        (doc, div)
    }

    #[test]
    fn single_block_fills_available_width() {
        let (doc, _div) = make_doc_with_block(
            Dimension::Auto,
            Sides::default(),
            Sides::default(),
        );
        let tree = layout_document(&doc, 800.0);
        // Root box should exist, and the div should fill 800px width
        let root_box = tree.get(tree.root);
        assert!(!root_box.children.is_empty());
        let div_box = tree.get(root_box.children[0]);
        assert_eq!(div_box.content_rect.width, 800.0);
    }

    #[test]
    fn block_with_fixed_width() {
        let (doc, _div) = make_doc_with_block(
            Dimension::Px(400.0),
            Sides::default(),
            Sides::default(),
        );
        let tree = layout_document(&doc, 800.0);
        let root_box = tree.get(tree.root);
        let div_box = tree.get(root_box.children[0]);
        assert_eq!(div_box.content_rect.width, 400.0);
    }

    #[test]
    fn block_with_padding() {
        let (doc, _div) = make_doc_with_block(
            Dimension::Auto,
            Sides::default(),
            Sides::all(20.0),
        );
        let tree = layout_document(&doc, 800.0);
        let root_box = tree.get(tree.root);
        let div_box = tree.get(root_box.children[0]);
        // Content width = available - padding left - padding right
        assert_eq!(div_box.content_rect.width, 760.0);
        assert_eq!(div_box.padding_rect.width, 800.0);
        assert_eq!(div_box.content_rect.x, 20.0);
    }

    #[test]
    fn two_blocks_stack_vertically() {
        let mut doc = Document::new();
        let root = doc.root();

        for _ in 0..2 {
            let mut styles = ComputedStyles::default();
            styles.display = Display::Block;
            styles.size.height = Dimension::Px(50.0);
            doc.add_node(
                NodeKind::Element {
                    tag: "div".to_string(),
                    attributes: Default::default(),
                    styles,
                },
                Some(root),
            );
        }

        let tree = layout_document(&doc, 800.0);
        let root_box = tree.get(tree.root);
        let first = tree.get(root_box.children[0]);
        let second = tree.get(root_box.children[1]);
        assert_eq!(first.content_rect.y, 0.0);
        assert_eq!(second.content_rect.y, 50.0);
    }

    #[test]
    fn margin_collapsing_adjacent_blocks() {
        let mut doc = Document::new();
        let root = doc.root();

        let mut s1 = ComputedStyles::default();
        s1.display = Display::Block;
        s1.size.height = Dimension::Px(50.0);
        s1.box_model.margin.bottom = 20.0;
        doc.add_node(
            NodeKind::Element { tag: "div".to_string(), attributes: Default::default(), styles: s1 },
            Some(root),
        );

        let mut s2 = ComputedStyles::default();
        s2.display = Display::Block;
        s2.size.height = Dimension::Px(50.0);
        s2.box_model.margin.top = 30.0;
        doc.add_node(
            NodeKind::Element { tag: "div".to_string(), attributes: Default::default(), styles: s2 },
            Some(root),
        );

        let tree = layout_document(&doc, 800.0);
        let root_box = tree.get(tree.root);
        let first = tree.get(root_box.children[0]);
        let second = tree.get(root_box.children[1]);
        // Collapsed margin = max(20, 30) = 30
        assert_eq!(second.content_rect.y, first.content_rect.y + 50.0 + 30.0);
    }
}
```

- [ ] **Step 3: Implement block layout**

```rust
// crates/layout/src/block.rs
use pdf2html_core::geometry::Rect;
use pdf2html_core::node::{Document, NodeId, NodeKind};
use pdf2html_core::style::{ComputedStyles, Dimension, Display};
use crate::tree::{LayoutBox, LayoutBoxId, LayoutTree};

pub fn layout_document(doc: &Document, available_width: f32) -> LayoutTree {
    let mut tree = LayoutTree::new();
    let root_box = layout_block_children(doc, doc.root(), available_width, 0.0, &mut tree);
    let root_id = tree.add_box(LayoutBox {
        node_id: doc.root(),
        content_rect: Rect::new(0.0, 0.0, available_width, root_box.height),
        padding_rect: Rect::new(0.0, 0.0, available_width, root_box.height),
        border_rect: Rect::new(0.0, 0.0, available_width, root_box.height),
        margin_rect: Rect::new(0.0, 0.0, available_width, root_box.height),
        children: root_box.child_ids,
    });
    tree.root = root_id;
    tree
}

struct BlockResult {
    child_ids: Vec<LayoutBoxId>,
    height: f32,
}

fn layout_block_children(
    doc: &Document,
    node_id: NodeId,
    available_width: f32,
    start_y: f32,
    tree: &mut LayoutTree,
) -> BlockResult {
    let mut y = start_y;
    let mut child_ids = Vec::new();
    let mut prev_margin_bottom = 0.0f32;

    for child_id in doc.children(node_id) {
        let child = doc.node(*child_id);
        let styles = match child.kind.styles() {
            Some(s) => s,
            None => continue,
        };

        if styles.display == Display::None {
            continue;
        }

        // Skip non-block elements for now (inline handled in Task 7)
        if styles.display != Display::Block {
            continue;
        }

        let margin = &styles.box_model.margin;
        let padding = &styles.box_model.padding;
        let border_w = &styles.box_model.border_width;

        // Margin collapsing: take max of adjacent margins
        let collapsed_margin_top = margin.top.max(prev_margin_bottom);
        if prev_margin_bottom > 0.0 {
            y -= prev_margin_bottom; // Remove previous bottom margin
        }
        y += collapsed_margin_top;

        let content_x = margin.left + border_w.left + padding.left;
        let content_width = resolve_width(styles, available_width - margin.horizontal() - border_w.horizontal() - padding.horizontal());

        // Layout children recursively
        let inner = layout_block_children(doc, *child_id, content_width, 0.0, tree);

        let content_height = match styles.size.height {
            Dimension::Px(h) => h,
            _ => inner.height,
        };

        let content_rect = Rect::new(content_x, y + border_w.top + padding.top, content_width, content_height);
        let padding_rect = Rect::new(
            content_x - padding.left,
            y + border_w.top,
            content_width + padding.horizontal(),
            content_height + padding.vertical(),
        );
        let border_rect = Rect::new(
            padding_rect.x - border_w.left,
            y,
            padding_rect.width + border_w.horizontal(),
            padding_rect.height + border_w.vertical(),
        );
        let margin_rect = Rect::new(
            border_rect.x - margin.left,
            y - collapsed_margin_top,
            border_rect.width + margin.horizontal(),
            border_rect.height + margin.vertical() + collapsed_margin_top - margin.top,
        );

        let box_id = tree.add_box(LayoutBox {
            node_id: *child_id,
            content_rect,
            padding_rect,
            border_rect,
            margin_rect,
            children: inner.child_ids,
        });
        child_ids.push(box_id);

        y = content_rect.y + content_height + padding.bottom + border_w.bottom;
        prev_margin_bottom = margin.bottom;
    }

    y += prev_margin_bottom;

    BlockResult {
        child_ids,
        height: y - start_y,
    }
}

fn resolve_width(styles: &ComputedStyles, available: f32) -> f32 {
    match styles.size.width {
        Dimension::Px(w) => w.min(available),
        Dimension::Percent(p) => (available * p / 100.0).min(available),
        Dimension::Auto => available,
    }
}
```

- [ ] **Step 4: Update `crates/layout/src/lib.rs`**

```rust
pub mod block;
pub mod error;
pub mod tree;

pub use block::layout_document;
pub use tree::{LayoutBox, LayoutBoxId, LayoutTree};
```

- [ ] **Step 5: Run tests**

```bash
cargo test -p pdf2html-layout
```

Expected: 5 tests pass.

- [ ] **Step 6: Commit**

```bash
git add crates/layout/
git commit -m "feat(layout): block formatting context with margin collapsing"
```

---

### Task 7: Inline/Text Layout

**Files:**
- Create: `crates/layout/src/inline.rs`
- Modify: `crates/layout/src/block.rs` (integrate inline content)
- Modify: `crates/layout/src/lib.rs`
- Modify: `crates/layout/Cargo.toml` (if not already depending on pdf2html-text)

**Interfaces:**
- Consumes:
  - `pdf2html_text::{FontContext, FontId}` for text measurement
  - `pdf2html_core::style::TypographyProps` for font info
  - `pdf2html_core::node::{NodeKind, NodeId}`
- Produces:
  - `InlineBox { node_id: NodeId, content_rect: Rect, text: Option<String>, font_id: FontId }`
  - `LineBox { boxes: Vec<InlineBox>, rect: Rect }`
  - `layout_inline(doc: &Document, node_id: NodeId, available_width: f32, y_offset: f32, fonts: &FontContext) -> InlineResult`
  - Modifies `layout_document` to accept `&FontContext` and handle inline content

- [ ] **Step 1: Write inline layout tests**

```rust
// crates/layout/src/inline.rs
#[cfg(test)]
mod tests {
    use super::*;
    use pdf2html_core::node::{Document, NodeKind};
    use pdf2html_core::style::*;
    use pdf2html_text::FontContext;
    use std::path::Path;

    fn test_font_ctx() -> (FontContext, pdf2html_text::FontId) {
        let mut ctx = FontContext::new();
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/Roboto-Regular.ttf");
        let id = ctx.load_font_file(&path).expect("test font should load");
        (ctx, id)
    }

    #[test]
    fn single_word_fits_on_one_line() {
        let (fonts, _font_id) = test_font_ctx();
        let mut doc = Document::new();
        let root = doc.root();
        let mut styles = ComputedStyles::default();
        styles.display = Display::Block;
        let p = doc.add_node(
            NodeKind::Element { tag: "p".to_string(), attributes: Default::default(), styles: styles.clone() },
            Some(root),
        );
        doc.add_node(
            NodeKind::Text { content: "Hello".to_string(), styles },
            Some(p),
        );

        let result = layout_inline_content(&doc, p, 800.0, 0.0, &fonts);
        assert_eq!(result.lines.len(), 1);
        assert!(result.lines[0].width > 0.0);
        assert!(result.lines[0].width < 800.0);
    }

    #[test]
    fn long_text_wraps_to_multiple_lines() {
        let (fonts, _font_id) = test_font_ctx();
        let mut doc = Document::new();
        let root = doc.root();
        let mut styles = ComputedStyles::default();
        styles.display = Display::Block;
        let p = doc.add_node(
            NodeKind::Element { tag: "p".to_string(), attributes: Default::default(), styles: styles.clone() },
            Some(root),
        );
        let long_text = "This is a fairly long sentence that should definitely wrap when given a narrow available width for layout purposes. ".to_string();
        doc.add_node(
            NodeKind::Text { content: long_text, styles },
            Some(p),
        );

        let result = layout_inline_content(&doc, p, 100.0, 0.0, &fonts); // narrow width forces wrapping
        assert!(result.lines.len() > 1, "text should wrap to multiple lines at 100px width");
    }

    #[test]
    fn total_height_is_sum_of_line_heights() {
        let (fonts, _font_id) = test_font_ctx();
        let mut doc = Document::new();
        let root = doc.root();
        let mut styles = ComputedStyles::default();
        styles.display = Display::Block;
        styles.typography.font_size = 16.0;
        styles.typography.line_height = 19.2; // 1.2 * 16
        let p = doc.add_node(
            NodeKind::Element { tag: "p".to_string(), attributes: Default::default(), styles: styles.clone() },
            Some(root),
        );
        doc.add_node(
            NodeKind::Text { content: "Word ".repeat(100), styles },
            Some(p),
        );

        let result = layout_inline_content(&doc, p, 200.0, 0.0, &fonts);
        let expected_height = result.lines.len() as f32 * 19.2;
        let diff = (result.total_height - expected_height).abs();
        assert!(diff < 1.0, "total height {} should be close to {}", result.total_height, expected_height);
    }
}
```

- [ ] **Step 2: Implement inline layout**

```rust
// crates/layout/src/inline.rs
use pdf2html_core::geometry::Rect;
use pdf2html_core::node::{Document, NodeId, NodeKind};
use pdf2html_core::style::{Display, FontStyle};
use pdf2html_text::{FontContext, FontId};

#[derive(Debug)]
pub struct LineBox {
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub runs: Vec<TextRun>,
}

#[derive(Debug)]
pub struct TextRun {
    pub node_id: NodeId,
    pub text: String,
    pub x: f32,
    pub width: f32,
    pub font_id: FontId,
    pub font_size: f32,
}

#[derive(Debug)]
pub struct InlineResult {
    pub lines: Vec<LineBox>,
    pub total_height: f32,
}

pub fn layout_inline_content(
    doc: &Document,
    parent_id: NodeId,
    available_width: f32,
    start_y: f32,
    fonts: &FontContext,
) -> InlineResult {
    let parent_styles = doc.node(parent_id).kind.styles().unwrap();
    let line_height = parent_styles.typography.line_height;
    let font_size = parent_styles.typography.font_size;

    // Resolve font
    let font_id = fonts
        .match_font(
            parent_styles.typography.font_family.first().map(|s| s.as_str()).unwrap_or("sans-serif"),
            parent_styles.typography.font_weight,
            parent_styles.typography.font_style,
        )
        .or_else(|| {
            // Fallback: use first loaded font
            if fonts.font_count() > 0 { Some(FontId(0)) } else { None }
        });

    let font_id = match font_id {
        Some(id) => id,
        None => {
            return InlineResult { lines: Vec::new(), total_height: 0.0 };
        }
    };

    // Collect all text from child text nodes
    let mut words: Vec<(NodeId, String)> = Vec::new();
    for child_id in doc.children(parent_id) {
        if let NodeKind::Text { ref content, .. } = doc.node(*child_id).kind {
            for word in content.split_whitespace() {
                words.push((*child_id, word.to_string()));
            }
        }
    }

    // Simple greedy line-breaking
    let mut lines = Vec::new();
    let mut current_line_runs: Vec<TextRun> = Vec::new();
    let mut current_x = 0.0f32;
    let mut y = start_y;
    let space_width = fonts.measure_char(font_id, ' ', font_size);

    for (node_id, word) in &words {
        let metrics = fonts.measure_text(font_id, word, font_size);
        let word_width = metrics.width;

        if current_x + word_width > available_width && !current_line_runs.is_empty() {
            // Wrap to next line
            lines.push(LineBox {
                y,
                width: current_x,
                height: line_height,
                runs: std::mem::take(&mut current_line_runs),
            });
            y += line_height;
            current_x = 0.0;
        }

        current_line_runs.push(TextRun {
            node_id: *node_id,
            text: word.clone(),
            x: current_x,
            width: word_width,
            font_id,
            font_size,
        });
        current_x += word_width + space_width;
    }

    // Flush last line
    if !current_line_runs.is_empty() {
        lines.push(LineBox {
            y,
            width: current_x - space_width,
            height: line_height,
            runs: current_line_runs,
        });
        y += line_height;
    }

    let total_height = y - start_y;
    InlineResult { lines, total_height }
}
```

- [ ] **Step 3: Integrate inline layout into block layout**

Modify `crates/layout/src/block.rs` to handle text nodes inside block elements. Update the `layout_document` signature to accept `&FontContext`, and call `layout_inline_content` when a block element contains text children:

Add `fonts: &FontContext` parameter to `layout_document` and `layout_block_children`. In `layout_block_children`, before the block-child loop, check if the node has any text children. If so, call `layout_inline_content` and use its `total_height` as the block's content height.

```rust
// In layout_block_children, replace the inline-skip logic:
// Instead of skipping inline/text nodes, detect them and call inline layout.

// After processing block children, check for inline content:
let has_text_children = doc.children(node_id).iter().any(|c| {
    matches!(doc.node(*c).kind, NodeKind::Text { .. })
});

if has_text_children && child_ids.is_empty() {
    let inline_result = crate::inline::layout_inline_content(doc, node_id, available_width, 0.0, fonts);
    // Use inline_result.total_height as the height of this block
}
```

The full integration logic should set the block's content height to the inline result's total_height when the block contains only text nodes, and store the inline line boxes for later rendering.

- [ ] **Step 4: Add `font_count()` to FontContext**

Add to `crates/text/src/metrics.rs`:
```rust
impl FontContext {
    pub fn font_count(&self) -> usize {
        self.fonts.len()
    }
}
```

- [ ] **Step 5: Run tests**

```bash
cargo test -p pdf2html-layout
```

Expected: 8 tests pass (5 block + 3 inline).

- [ ] **Step 6: Commit**

```bash
git add crates/layout/ crates/text/
git commit -m "feat(layout): inline text layout with greedy line breaking"
```

---

### Task 8: PDF Renderer

**Files:**
- Create: `crates/render-pdf/src/painter.rs`
- Create: `crates/render-pdf/src/error.rs`
- Modify: `crates/render-pdf/src/lib.rs`

**Interfaces:**
- Consumes:
  - `pdf2html_layout::{LayoutTree, LayoutBox, LayoutBoxId}`
  - `pdf2html_core::node::{Document, NodeId, NodeKind}`
  - `pdf2html_core::style::{ComputedStyles, Color, BorderStyle, Display}`
  - `pdf2html_core::geometry::Rect`
  - `pdf2html_text::{FontContext, FontId}`
  - `pdf2html_layout::inline::{LineBox, TextRun}` (for rendering text)
- Produces:
  - `render_to_pdf(doc: &Document, fonts: &FontContext) -> Result<Vec<u8>>` — runs layout internally, returns raw PDF bytes

- [ ] **Step 1: Write error type**

```rust
// crates/render-pdf/src/error.rs
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("PDF rendering failed: {0}")]
    RenderFailed(String),
    #[error("font not available: {0:?}")]
    FontNotAvailable(pdf2html_text::FontId),
}
```

- [ ] **Step 2: Write tests**

```rust
// crates/render-pdf/src/painter.rs
#[cfg(test)]
mod tests {
    use super::*;
    use pdf2html_core::node::{Document, NodeKind};
    use pdf2html_core::style::*;
    use pdf2html_core::geometry::Sides;
    use pdf2html_text::FontContext;
    use std::path::Path;

    fn setup() -> (Document, FontContext) {
        let mut doc = Document::new();
        let root = doc.root();

        let mut styles = ComputedStyles::default();
        styles.display = Display::Block;
        styles.color.background_color = Color::rgb(240, 240, 240);
        styles.box_model.padding = Sides::all(20.0);

        let div = doc.add_node(
            NodeKind::Element { tag: "div".to_string(), attributes: Default::default(), styles: styles.clone() },
            Some(root),
        );

        let mut text_styles = styles.clone();
        text_styles.typography.font_size = 16.0;
        text_styles.typography.color = Color::BLACK;
        doc.add_node(
            NodeKind::Text { content: "Hello, PDF!".to_string(), styles: text_styles },
            Some(div),
        );

        let mut fonts = FontContext::new();
        let font_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/Roboto-Regular.ttf");
        fonts.load_font_file(&font_path).ok();

        (doc, fonts)
    }

    #[test]
    fn renders_valid_pdf() {
        let (doc, fonts) = setup();
        let pdf_bytes = render_to_pdf(&doc, &fonts).unwrap();
        assert!(pdf_bytes.len() > 100, "PDF should be more than 100 bytes");
        assert_eq!(&pdf_bytes[0..5], b"%PDF-", "should start with PDF magic bytes");
    }

    #[test]
    fn renders_nonempty_with_text() {
        let (doc, fonts) = setup();
        let pdf_bytes = render_to_pdf(&doc, &fonts).unwrap();
        // A PDF with embedded text and fonts should be at least a few KB
        assert!(pdf_bytes.len() > 1000, "PDF with text should be > 1KB, got {} bytes", pdf_bytes.len());
    }
}
```

- [ ] **Step 3: Implement PDF renderer**

```rust
// crates/render-pdf/src/painter.rs
use pdf2html_core::geometry::Rect;
use pdf2html_core::node::{Document, NodeId, NodeKind};
use pdf2html_core::style::{Color, ComputedStyles, Display, BorderStyle};
use pdf2html_layout::{LayoutTree, LayoutBoxId, layout_document};
use pdf2html_layout::inline::{layout_inline_content, LineBox};
use pdf2html_text::{FontContext, FontId};
use crate::error::RenderError;

const PX_TO_PT: f32 = 0.75;
const A4_WIDTH_PT: f32 = 595.28;
const A4_HEIGHT_PT: f32 = 841.89;

pub fn render_to_pdf(
    doc: &Document,
    fonts: &FontContext,
) -> Result<Vec<u8>, RenderError> {
    // 1. Layout
    let available_width = A4_WIDTH_PT / PX_TO_PT; // convert A4 width to CSS px
    let layout = layout_document(doc, available_width, fonts);

    // 2. Create PDF document
    let mut pdf_doc = krilla::Document::new();

    let page_settings = krilla::page::PageSettings::new(A4_WIDTH_PT, A4_HEIGHT_PT);
    let mut page = pdf_doc.start_page_with(page_settings);
    let mut surface = page.surface();

    // 3. Paint each layout box
    paint_box(&layout, layout.root, doc, fonts, &mut surface, 0.0, 0.0);

    surface.finish();
    page.finish();

    // 4. Finish and return bytes
    let pdf_bytes = pdf_doc.finish()
        .map_err(|e| RenderError::RenderFailed(format!("{:?}", e)))?;
    Ok(pdf_bytes)
}

fn paint_box(
    layout: &LayoutTree,
    box_id: LayoutBoxId,
    doc: &Document,
    fonts: &FontContext,
    surface: &mut krilla::surface::Surface,
    offset_x: f32,
    offset_y: f32,
) {
    let layout_box = layout.get(box_id);
    let node = doc.node(layout_box.node_id);

    if let Some(styles) = node.kind.styles() {
        if styles.display == Display::None {
            return;
        }

        let br = &layout_box.border_rect;
        let pt_x = (br.x + offset_x) * PX_TO_PT;
        let pt_y = (br.y + offset_y) * PX_TO_PT;
        let pt_w = br.width * PX_TO_PT;
        let pt_h = br.height * PX_TO_PT;

        // Paint background
        if styles.color.background_color.a > 0.0 {
            let c = &styles.color.background_color;
            set_fill_color(surface, c);
            draw_rect(surface, pt_x, pt_y, pt_w, pt_h);
        }

        // Paint borders (solid only for Phase 1)
        paint_borders(surface, styles, pt_x, pt_y, pt_w, pt_h);
    }

    // Paint text for inline content
    if let NodeKind::Element { ref tag, .. } = node.kind {
        let has_text = doc.children(layout_box.node_id).iter().any(|c| {
            matches!(doc.node(*c).kind, NodeKind::Text { .. })
        });
        if has_text {
            paint_text_content(doc, layout_box.node_id, layout_box, fonts, surface, offset_x, offset_y);
        }
    }

    // Recurse into children
    for child_id in &layout_box.children {
        paint_box(layout, *child_id, doc, fonts, surface, offset_x, offset_y);
    }
}

fn paint_text_content(
    doc: &Document,
    node_id: NodeId,
    layout_box: &pdf2html_layout::LayoutBox,
    fonts: &FontContext,
    surface: &mut krilla::surface::Surface,
    offset_x: f32,
    offset_y: f32,
) {
    let styles = doc.node(node_id).kind.styles().unwrap();
    let font_size = styles.typography.font_size;
    let line_height = styles.typography.line_height;

    // Find font for krilla
    let font_id = fonts
        .match_font(
            styles.typography.font_family.first().map(|s| s.as_str()).unwrap_or("sans-serif"),
            styles.typography.font_weight,
            styles.typography.font_style,
        )
        .unwrap_or(FontId(0));

    let font_data = fonts.font_data(font_id);
    let krilla_font = match krilla::text::Font::new(std::sync::Arc::new(font_data.to_vec()), 0) {
        Some(f) => f,
        None => return,
    };

    // Set text color
    let tc = &styles.typography.color;
    set_fill_color(surface, tc);

    // Collect text and render line by line
    let cr = &layout_box.content_rect;
    let mut y = cr.y + offset_y;

    for child_id in doc.children(node_id) {
        if let NodeKind::Text { ref content, .. } = doc.node(*child_id).kind {
            // Simple word-by-word rendering matching inline layout
            let words: Vec<&str> = content.split_whitespace().collect();
            let space_width = fonts.measure_char(font_id, ' ', font_size);
            let mut x = cr.x + offset_x;

            for word in &words {
                let word_width = fonts.measure_text(font_id, word, font_size).width;
                if x + word_width > cr.x + offset_x + cr.width && x > cr.x + offset_x {
                    // Wrap
                    y += line_height;
                    x = cr.x + offset_x;
                }

                let pt_x = x * PX_TO_PT;
                let pt_y = (y + font_size) * PX_TO_PT; // baseline
                surface.draw_text(
                    krilla::geom::Point::from_xy(pt_x, pt_y),
                    krilla_font.clone(),
                    font_size * PX_TO_PT,
                    word,
                    false,
                    krilla::text::TextDirection::Auto,
                );
                x += word_width + space_width;
            }
            y += line_height;
        }
    }
}

fn set_fill_color(surface: &mut krilla::surface::Surface, color: &Color) {
    surface.set_fill(Some(krilla::paint::Fill {
        paint: krilla::color::rgb::Color::new(color.r, color.g, color.b).into(),
        opacity: krilla::num::NormalizedF32::new(color.a).unwrap_or(krilla::num::NormalizedF32::ONE),
        rule: krilla::paint::FillRule::NonZero,
    }));
}

fn draw_rect(surface: &mut krilla::surface::Surface, x: f32, y: f32, w: f32, h: f32) {
    if let Some(rect) = krilla::geom::Rect::from_xywh(x, y, w, h) {
        let mut pb = krilla::geom::PathBuilder::new();
        pb.push_rect(rect);
        if let Some(path) = pb.finish() {
            surface.fill_path(&path);
        }
    }
}

fn paint_borders(
    surface: &mut krilla::surface::Surface,
    styles: &ComputedStyles,
    x: f32, y: f32, w: f32, h: f32,
) {
    let bw = &styles.box_model.border_width;

    // Top border
    if bw.top > 0.0 && styles.border.top_style != BorderStyle::None {
        set_fill_color(surface, &styles.border.top_color);
        draw_rect(surface, x, y, w, bw.top * PX_TO_PT);
    }
    // Right border
    if bw.right > 0.0 && styles.border.right_style != BorderStyle::None {
        set_fill_color(surface, &styles.border.right_color);
        draw_rect(surface, x + w - bw.right * PX_TO_PT, y, bw.right * PX_TO_PT, h);
    }
    // Bottom border
    if bw.bottom > 0.0 && styles.border.bottom_style != BorderStyle::None {
        set_fill_color(surface, &styles.border.bottom_color);
        draw_rect(surface, x, y + h - bw.bottom * PX_TO_PT, w, bw.bottom * PX_TO_PT);
    }
    // Left border
    if bw.left > 0.0 && styles.border.left_style != BorderStyle::None {
        set_fill_color(surface, &styles.border.left_color);
        draw_rect(surface, x, y, bw.left * PX_TO_PT, h);
    }
}
```

Note: The exact krilla API may differ slightly from what's shown. The implementer should consult `docs.rs/krilla/0.7` and adjust method names, particularly around `Surface::draw_text`, `Surface::set_fill`, `Surface::fill_path`, and the geometry/color constructors. The structure and flow are correct.

- [ ] **Step 4: Update `crates/render-pdf/src/lib.rs`**

```rust
pub mod error;
pub mod painter;

pub use error::RenderError;
pub use painter::render_to_pdf;
```

- [ ] **Step 5: Run tests**

```bash
cargo test -p pdf2html-render-pdf
```

Expected: 2 tests pass. If krilla API calls don't match exactly, fix the API calls while keeping the test expectations.

- [ ] **Step 6: Commit**

```bash
git add crates/render-pdf/
git commit -m "feat(render-pdf): paint layout tree to PDF via krilla"
```

---

### Task 9: CLI + Facade + End-to-End Integration

**Files:**
- Modify: `src/lib.rs` (facade — wire up the full pipeline)
- Modify: `cli/src/main.rs` (clap CLI)
- Create: `tests/integration/html_to_pdf.rs`
- Create: `tests/fixtures/simple.html`

**Interfaces:**
- Consumes: all previous crates via the facade
- Produces:
  - `pdf2html::convert_html_to_pdf(html: &str, options: ConvertOptions) -> Result<Vec<u8>>`
  - CLI binary: `pdf2html-cli convert input.html -o output.pdf`

- [ ] **Step 1: Create test HTML fixture**

```html
<!-- tests/fixtures/simple.html -->
<!DOCTYPE html>
<html>
<head>
  <style>
    body { font-family: sans-serif; margin: 40px; }
    h1 { color: #333333; font-size: 28px; margin-bottom: 16px; }
    p { color: #666666; font-size: 14px; line-height: 20px; margin-bottom: 12px; }
    .highlight { background-color: #FFFFCC; padding: 8px; }
  </style>
</head>
<body>
  <h1>Hello, pdf2html!</h1>
  <p>This is a test document generated by the pdf2html library.</p>
  <p class="highlight">This paragraph has a yellow background and padding.</p>
  <p>The library converts HTML and CSS into PDF using a custom layout engine written in Rust.</p>
</body>
</html>
```

- [ ] **Step 2: Implement facade `convert_html_to_pdf`**

```rust
// src/lib.rs
pub use pdf2html_core as core;
pub use pdf2html_css as css;
pub use pdf2html_layout as layout;
pub use pdf2html_parse_html as parse_html;
pub use pdf2html_render_pdf as render_pdf;
pub use pdf2html_text as text;

use std::path::Path;

#[derive(Debug, Clone)]
pub struct ConvertOptions {
    pub font_dirs: Vec<std::path::PathBuf>,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            font_dirs: Vec::new(),
        }
    }
}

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
}

pub fn convert_html_to_pdf(html: &str, options: ConvertOptions) -> Result<Vec<u8>, ConvertError> {
    // 1. Parse HTML
    let parsed = parse_html::parse_html(html)?;

    // 2. Parse CSS + cascade → IR Document
    let mut resolver = css::StyleResolver::new();
    for css_text in &parsed.stylesheets {
        resolver.add_stylesheet(css_text)?;
    }
    let doc = resolver.resolve(&parsed)?;

    // 3. Load fonts
    let mut fonts = text::FontContext::new();
    for dir in &options.font_dirs {
        load_fonts_from_dir(&mut fonts, dir);
    }
    // Try common system font directories
    for dir in system_font_dirs() {
        load_fonts_from_dir(&mut fonts, Path::new(dir));
    }

    // 4. Render to PDF
    let pdf_bytes = render_pdf::render_to_pdf(&doc, &fonts)?;
    Ok(pdf_bytes)
}

fn load_fonts_from_dir(fonts: &mut text::FontContext, dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e == "ttf" || e == "otf" || e == "TTF" || e == "OTF").unwrap_or(false) {
                let _ = fonts.load_font_file(&path);
            }
        }
    }
}

fn system_font_dirs() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["/System/Library/Fonts", "/Library/Fonts", "~/Library/Fonts"]
    } else if cfg!(target_os = "linux") {
        &["/usr/share/fonts", "/usr/local/share/fonts", "~/.local/share/fonts"]
    } else if cfg!(target_os = "windows") {
        &["C:\\Windows\\Fonts"]
    } else {
        &[]
    }
}
```

- [ ] **Step 3: Implement CLI**

```rust
// cli/src/main.rs
use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "pdf2html", version, about = "Convert HTML/CSS to PDF")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Convert an HTML file to PDF
    Convert {
        /// Input HTML file path
        input: PathBuf,

        /// Output file path
        #[arg(short, long)]
        output: PathBuf,

        /// Additional font directory
        #[arg(long = "font-dir")]
        font_dirs: Vec<PathBuf>,
    },
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Convert { input, output, font_dirs } => {
            let html = std::fs::read_to_string(&input)?;
            let options = pdf2html::ConvertOptions { font_dirs };
            let pdf_bytes = pdf2html::convert_html_to_pdf(&html, options)?;
            std::fs::write(&output, &pdf_bytes)?;
            eprintln!("Written {} bytes to {}", pdf_bytes.len(), output.display());
        }
    }

    Ok(())
}
```

- [ ] **Step 4: Write integration test**

```rust
// tests/integration/html_to_pdf.rs
use std::path::Path;

#[test]
fn end_to_end_simple_html_to_pdf() {
    let html = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/simple.html"),
    ).unwrap();

    let font_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let options = pdf2html::ConvertOptions {
        font_dirs: vec![font_dir],
    };

    let pdf_bytes = pdf2html::convert_html_to_pdf(&html, options).unwrap();

    // Verify it's a valid PDF
    assert!(pdf_bytes.len() > 500, "PDF should be substantial, got {} bytes", pdf_bytes.len());
    assert_eq!(&pdf_bytes[0..5], b"%PDF-", "should be a valid PDF");

    // Optionally write to disk for manual inspection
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
    };

    let result = pdf2html::convert_html_to_pdf(html, options);
    assert!(result.is_ok(), "should not error: {:?}", result.err());
    assert_eq!(&result.unwrap()[0..5], b"%PDF-");
}
```

- [ ] **Step 5: Run integration tests**

```bash
cargo test --test html_to_pdf
```

Expected: 2 tests pass. A `target/test-output.pdf` file is generated that can be opened in a PDF viewer for visual inspection.

- [ ] **Step 6: Test CLI manually**

```bash
cargo run -p pdf2html-cli -- convert tests/fixtures/simple.html -o target/cli-output.pdf --font-dir tests/fixtures
```

Expected: outputs "Written N bytes to target/cli-output.pdf". Open the PDF to verify it contains styled text.

- [ ] **Step 7: Commit**

```bash
git add src/ cli/ tests/
git commit -m "feat: end-to-end HTML to PDF pipeline with CLI"
```

---

## Post-Plan Notes

### Expected State After Phase 1

Running `cargo run -p pdf2html-cli -- convert tests/fixtures/simple.html -o output.pdf` produces a valid PDF with:
- A heading ("Hello, pdf2html!") in larger, darker text
- Body paragraphs in smaller, gray text
- One paragraph with a yellow background and padding
- Text wraps at page width with correct line height

### CI Setup (Follow-up)

The spec calls for CI. Add a `.github/workflows/ci.yml` after Phase 1 tasks are complete:
```yaml
name: CI
on: [push, pull_request]
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - run: cargo test --workspace
      - run: cargo clippy --workspace -- -D warnings
```

### Known Limitations (Phase 1)

- No Flexbox or Grid layout (Phase 2)
- No multi-page support — content that overflows the page is clipped (Phase 2)
- No image embedding (Phase 2)
- No positioned layout (Phase 2)
- Simple greedy line breaking, no hyphenation
- No CSS combinators (descendant, child, sibling selectors) — only simple selectors
- Font matching is basic (exact family name match, no fuzzy fallback)
- No `@page` rules or page margins beyond body margin

### LightningCSS API Caveat

The LightningCSS types shown in Task 5 (particularly `Property` variants, `Display` enum structure, and `LengthPercentage` variants) may differ between versions. The implementer should:
1. Add `lightningcss` to dependencies and run `cargo doc -p lightningcss --open`
2. Check the actual `Property` enum variants in the generated docs
3. Adjust the match arms in `resolve.rs` and `cascade.rs` accordingly

The architecture and flow are correct regardless of API surface differences.
