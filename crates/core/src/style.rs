use crate::geometry::Sides;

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
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 1.0,
    };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 1.0,
    };
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0.0,
    };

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

#[derive(Debug, Clone, PartialEq)]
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageMargins {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Default for PageMargins {
    fn default() -> Self {
        Self {
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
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
    pub border_radius: BorderRadiusProps,
}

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
        assert_eq!(
            Color::BLACK,
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 1.0
            }
        );
        assert_eq!(
            Color::WHITE,
            Color {
                r: 255,
                g: 255,
                b: 255,
                a: 1.0
            }
        );
        assert_eq!(
            Color::TRANSPARENT,
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 0.0
            }
        );
    }

    #[test]
    fn dimension_resolve_px() {
        assert_eq!(Dimension::Px(100.0).resolve(400.0), Some(100.0));
        assert_eq!(Dimension::Percent(50.0).resolve(400.0), Some(200.0));
        assert_eq!(Dimension::Auto.resolve(400.0), None);
    }
}
