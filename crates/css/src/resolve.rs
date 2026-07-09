//! Mapping from LightningCSS's typed property representation to our own
//! (lifetime-free) IR style types in `pdf2html_core::style`.

use lightningcss::printer::PrinterOptions;
use lightningcss::properties::border::{BorderSideWidth, LineStyle as CssLineStyle};
use lightningcss::properties::display::{
    Display as CssDisplay, DisplayInside, DisplayKeyword, DisplayOutside,
};
use lightningcss::properties::font::{
    AbsoluteFontSize, AbsoluteFontWeight, FontFamily as CssFontFamily, FontSize as CssFontSize,
    FontWeight as CssFontWeight, LineHeight as CssLineHeight, RelativeFontSize,
};
use lightningcss::properties::Property;
use lightningcss::traits::ToCss;
use lightningcss::values::color::CssColor;
use lightningcss::values::length::{Length, LengthPercentage, LengthPercentageOrAuto, LengthValue};
use lightningcss::values::percentage::DimensionPercentage;

use pdf2html_core::style;

/// Convert a LightningCSS color value into our IR `Color`.
///
/// Only solid RGBA colors are supported for now (named colors, hex colors,
/// `rgb()`/`hsl()`/`hwb()` all resolve to `CssColor::RGBA` during parsing).
/// Other color spaces (`lab()`, `color()`, `light-dark()`, `currentColor`,
/// system colors) are not yet supported and resolve to `None`, leaving the
/// existing computed value untouched.
pub fn css_color_to_owned(css: &CssColor) -> Option<style::Color> {
    match css {
        CssColor::RGBA(rgba) => Some(style::Color::rgba(
            rgba.red,
            rgba.green,
            rgba.blue,
            rgba.alpha_f32(),
        )),
        _ => None,
    }
}

/// Convert a LightningCSS `display` value into our IR `Display`.
pub fn css_display_to_owned(d: &CssDisplay) -> style::Display {
    match d {
        CssDisplay::Keyword(DisplayKeyword::None) => style::Display::None,
        // Other keywords (contents, table-row-group, etc.) aren't modeled
        // yet; treat them as block so content still renders.
        CssDisplay::Keyword(_) => style::Display::Block,
        CssDisplay::Pair(pair) => match (&pair.outside, &pair.inside) {
            (DisplayOutside::Inline, DisplayInside::FlowRoot) => style::Display::InlineBlock,
            (DisplayOutside::Inline, _) => style::Display::Inline,
            _ => style::Display::Block,
        },
    }
}

/// Resolve a length-or-percentage value to absolute pixels.
///
/// `parent_font_size` is used for `em`; `rem` is always relative to the
/// (fixed) root font size of 16px; percentages resolve against `basis`
/// (typically the parent font size for font-size properties, or the
/// containing block size for box-model properties).
fn length_percentage_to_px(lp: &LengthPercentage, parent_font_size: f32, basis: f32) -> f32 {
    match lp {
        DimensionPercentage::Dimension(len) => length_value_to_px(len, parent_font_size),
        DimensionPercentage::Percentage(pct) => basis * pct.0,
        DimensionPercentage::Calc(_) => 0.0,
    }
}

fn length_value_to_px(len: &LengthValue, parent_font_size: f32) -> f32 {
    match len {
        LengthValue::Px(v) => *v,
        LengthValue::Em(v) => v * parent_font_size,
        LengthValue::Rem(v) => v * 16.0,
        LengthValue::Pt(v) => v * (4.0 / 3.0),
        LengthValue::In(v) => v * 96.0,
        LengthValue::Cm(v) => v * (96.0 / 2.54),
        LengthValue::Mm(v) => v * (96.0 / 25.4),
        LengthValue::Pc(v) => v * 16.0,
        // Other units (viewport-relative, container-relative, etc.) aren't
        // meaningful in a static PDF layout context yet.
        _ => 0.0,
    }
}

/// Convert a `LengthPercentage` (as used by e.g. `border-radius`) into our
/// IR `Dimension`, preserving percentages rather than resolving them
/// eagerly (they depend on box geometry, not just font size).
pub fn length_percentage_to_dimension(
    lp: &LengthPercentage,
    parent_font_size: f32,
) -> style::Dimension {
    match lp {
        LengthPercentage::Dimension(len) => {
            style::Dimension::Px(length_value_to_px(len, parent_font_size))
        }
        LengthPercentage::Percentage(pct) => style::Dimension::Percent(pct.0 * 100.0),
        LengthPercentage::Calc(_) => style::Dimension::Px(0.0),
    }
}

/// Resolve a `LengthPercentageOrAuto` to pixels, treating `auto` as `None`.
pub fn length_percentage_or_auto_to_px(
    value: &LengthPercentageOrAuto,
    parent_font_size: f32,
    basis: f32,
) -> Option<f32> {
    match value {
        LengthPercentageOrAuto::Auto => None,
        LengthPercentageOrAuto::LengthPercentage(lp) => {
            Some(length_percentage_to_px(lp, parent_font_size, basis))
        }
    }
}

/// Resolve a `font-size` property to an absolute pixel value.
pub fn css_font_size_to_px(fs: &CssFontSize, parent_font_size: f32) -> f32 {
    match fs {
        CssFontSize::Length(lp) => length_percentage_to_px(lp, parent_font_size, parent_font_size),
        CssFontSize::Absolute(abs) => match abs {
            AbsoluteFontSize::XXSmall => 9.0,
            AbsoluteFontSize::XSmall => 10.0,
            AbsoluteFontSize::Small => 13.0,
            AbsoluteFontSize::Medium => 16.0,
            AbsoluteFontSize::Large => 18.0,
            AbsoluteFontSize::XLarge => 24.0,
            AbsoluteFontSize::XXLarge => 32.0,
            AbsoluteFontSize::XXXLarge => 48.0,
        },
        CssFontSize::Relative(rel) => match rel {
            RelativeFontSize::Smaller => parent_font_size * 0.85,
            RelativeFontSize::Larger => parent_font_size * 1.2,
        },
    }
}

/// Resolve a `font-weight` property to a numeric weight (100-900).
///
/// `bolder`/`lighter` are relative keywords; without full cascade context we
/// approximate them against the CSS-normal baseline of 400.
pub fn css_font_weight_to_u16(fw: &CssFontWeight) -> u16 {
    match fw {
        CssFontWeight::Absolute(AbsoluteFontWeight::Weight(w)) => *w as u16,
        CssFontWeight::Absolute(AbsoluteFontWeight::Normal) => 400,
        CssFontWeight::Absolute(AbsoluteFontWeight::Bold) => 700,
        CssFontWeight::Bolder => 700,
        CssFontWeight::Lighter => 300,
    }
}

pub(crate) fn font_family_name(ff: &CssFontFamily) -> String {
    ff.to_css_string(PrinterOptions::default())
        .unwrap_or_default()
}

/// Resolve a `BorderSideWidth` to absolute pixels.
pub fn border_side_width_to_px(w: &BorderSideWidth, parent_font_size: f32) -> f32 {
    match w {
        BorderSideWidth::Thin => 1.0,
        BorderSideWidth::Medium => 3.0,
        BorderSideWidth::Thick => 5.0,
        BorderSideWidth::Length(len) => length_to_px(len, parent_font_size),
    }
}

fn length_to_px(len: &Length, parent_font_size: f32) -> f32 {
    match len {
        Length::Value(v) => length_value_to_px(v, parent_font_size),
        Length::Calc(_) => 0.0,
    }
}

/// Convert a LightningCSS `LineStyle` to our IR `BorderStyle`.
pub fn line_style_to_border_style(s: &CssLineStyle) -> style::BorderStyle {
    match s {
        CssLineStyle::None | CssLineStyle::Hidden => style::BorderStyle::None,
        CssLineStyle::Dotted => style::BorderStyle::Dotted,
        CssLineStyle::Dashed => style::BorderStyle::Dashed,
        _ => style::BorderStyle::Solid,
    }
}

/// Resolve a `LineHeight` to absolute pixels given the element's font size.
pub fn line_height_to_px(lh: &CssLineHeight, font_size: f32) -> f32 {
    match lh {
        CssLineHeight::Normal => font_size * 1.2,
        CssLineHeight::Number(n) => font_size * n,
        CssLineHeight::Length(lp) => length_percentage_to_px(lp, font_size, font_size),
    }
}

/// Apply a single typed CSS property to a `ComputedStyles`, mutating it in
/// place. Unrecognized/unsupported properties are ignored.
pub fn apply_property(
    property: &Property<'_>,
    styles: &mut style::ComputedStyles,
    parent_font_size: f32,
) {
    match property {
        Property::Color(c) => {
            if let Some(color) = css_color_to_owned(c) {
                styles.typography.color = color;
            }
        }
        Property::BackgroundColor(c) => {
            if let Some(color) = css_color_to_owned(c) {
                styles.color.background_color = color;
            }
        }
        Property::Display(d) => {
            styles.display = css_display_to_owned(d);
        }
        Property::FontSize(fs) => {
            styles.typography.font_size = css_font_size_to_px(fs, parent_font_size);
        }
        Property::FontWeight(fw) => {
            styles.typography.font_weight = css_font_weight_to_u16(fw);
        }
        Property::FontFamily(families) => {
            let names: Vec<String> = families.iter().map(font_family_name).collect();
            if !names.is_empty() {
                styles.typography.font_family = names;
            }
        }
        Property::MarginTop(m) => {
            if let Some(px) = length_percentage_or_auto_to_px(m, parent_font_size, 0.0) {
                styles.box_model.margin.top = px;
            }
        }
        Property::MarginRight(m) => {
            if let Some(px) = length_percentage_or_auto_to_px(m, parent_font_size, 0.0) {
                styles.box_model.margin.right = px;
            }
        }
        Property::MarginBottom(m) => {
            if let Some(px) = length_percentage_or_auto_to_px(m, parent_font_size, 0.0) {
                styles.box_model.margin.bottom = px;
            }
        }
        Property::MarginLeft(m) => {
            if let Some(px) = length_percentage_or_auto_to_px(m, parent_font_size, 0.0) {
                styles.box_model.margin.left = px;
            }
        }
        Property::PaddingTop(p) => {
            if let Some(px) = length_percentage_or_auto_to_px(p, parent_font_size, 0.0) {
                styles.box_model.padding.top = px;
            }
        }
        Property::PaddingRight(p) => {
            if let Some(px) = length_percentage_or_auto_to_px(p, parent_font_size, 0.0) {
                styles.box_model.padding.right = px;
            }
        }
        Property::PaddingBottom(p) => {
            if let Some(px) = length_percentage_or_auto_to_px(p, parent_font_size, 0.0) {
                styles.box_model.padding.bottom = px;
            }
        }
        Property::PaddingLeft(p) => {
            if let Some(px) = length_percentage_or_auto_to_px(p, parent_font_size, 0.0) {
                styles.box_model.padding.left = px;
            }
        }
        _ => {}
    }
}
