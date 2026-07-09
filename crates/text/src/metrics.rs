use crate::error::TextError;
use pdf2html_core::style::FontStyle;
use std::path::Path;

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

impl std::fmt::Debug for LoadedFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoadedFont")
            .field("family_name", &self.family_name)
            .field("weight", &self.weight)
            .field("data_len", &self.data.len())
            .finish()
    }
}

#[derive(Debug, Default)]
pub struct FontContext {
    fonts: Vec<LoadedFont>,
}

impl FontContext {
    pub fn new() -> Self {
        Self { fonts: Vec::new() }
    }

    pub fn font_count(&self) -> usize {
        self.fonts.len()
    }

    pub fn load_font_file(&mut self, path: &Path) -> Result<FontId, TextError> {
        let data = std::fs::read(path).map_err(TextError::IoError)?;
        let face = ttf_parser::Face::parse(&data, 0).map_err(|_| TextError::FontParseError {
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
        let generic_families: &[&str] = match family {
            "sans-serif" | "-apple-system" | "system-ui" => &[
                "Helvetica",
                "Helvetica Neue",
                "Arial",
                "Roboto",
                "SF Pro Text",
            ],
            "serif" => &["Times New Roman", "Times", "Georgia"],
            "monospace" => &["Monaco", "Courier New", "Courier", "Menlo"],
            _ => &[],
        };

        let families: Vec<&str> = if generic_families.is_empty() {
            vec![family]
        } else {
            generic_families.to_vec()
        };

        for fam in &families {
            if let Some(id) = self.match_font_exact(fam, weight, style) {
                return Some(id);
            }
        }
        for fam in &families {
            if let Some(id) = self.match_font_closest(fam, style) {
                return Some(id);
            }
        }
        None
    }

    fn match_font_exact(&self, family: &str, weight: u16, style: FontStyle) -> Option<FontId> {
        self.fonts
            .iter()
            .enumerate()
            .find(|(_, f)| {
                f.family_name.eq_ignore_ascii_case(family) && f.weight == weight && f.style == style
            })
            .map(|(i, _)| FontId(i))
    }

    fn match_font_closest(&self, family: &str, style: FontStyle) -> Option<FontId> {
        self.fonts
            .iter()
            .enumerate()
            .filter(|(_, f)| f.family_name.eq_ignore_ascii_case(family) && f.style == style)
            .min_by_key(|(_, f)| (f.weight as i32 - 400).unsigned_abs())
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
        let width: f32 = text
            .chars()
            .map(|c| self.measure_char(font_id, c, font_size))
            .sum();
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn test_font_path() -> std::path::PathBuf {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/Roboto-Regular.ttf");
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
        assert!(
            width < 20.0,
            "char 'A' at 16px should be less than 20px wide"
        );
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
