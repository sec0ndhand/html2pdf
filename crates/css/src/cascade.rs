//! The CSS cascade: turns stylesheets + a parsed HTML DOM into an IR
//! `Document` with fully computed styles on every element and text node.

use std::collections::HashMap;

use lightningcss::printer::PrinterOptions;
use lightningcss::properties::border::{BorderSideWidth, LineStyle as CssLineStyle};
use lightningcss::properties::display::Display as CssDisplay;
use lightningcss::properties::font::{
    FontSize as CssFontSize, FontWeight as CssFontWeight, LineHeight as CssLineHeight,
};
use lightningcss::properties::Property;
use lightningcss::rules::CssRule;
use lightningcss::stylesheet::{ParserOptions, StyleSheet};
use lightningcss::traits::ToCss;
use lightningcss::values::color::CssColor;
use lightningcss::values::length::{LengthPercentage, LengthPercentageOrAuto};

use pdf2html_core::geometry::Sides;
use pdf2html_core::node::{Document, NodeId, NodeKind};
use pdf2html_core::style::{self, ComputedStyles};
use pdf2html_parse_html::{DomDocument, DomNodeId, DomNodeKind, ParsedHtml};

use crate::error::CssError;
use crate::resolve;
use crate::selector::{parse_selector, Selector};

/// A single CSS declaration extracted from a stylesheet: a selector plus the
/// (lifetime-free) properties it sets, tagged with its source order for
/// cascade tie-breaking.
#[derive(Debug, Clone)]
pub struct CssDeclaration {
    pub selector: Selector,
    pub properties: Vec<OwnedProperty>,
    pub source_order: usize,
}

/// A CSS property value, extracted from LightningCSS's borrowed/typed
/// `Property<'i>` into a form with no lifetime dependency on the source CSS
/// text, so it can be stored and reused across `resolve()` calls.
///
/// Values that require cascade-time context to resolve (e.g. `em`-relative
/// lengths, which depend on the *inherited* font size at the point a rule is
/// applied to a particular element) are kept in their still-unresolved
/// LightningCSS representation rather than being pre-computed to pixels.
#[derive(Debug, Clone)]
pub enum OwnedProperty {
    Color(CssColor),
    BackgroundColor(CssColor),
    Display(CssDisplay),
    FontSize(CssFontSize),
    FontWeight(CssFontWeight),
    FontFamily(Vec<String>),
    MarginTop(LengthPercentageOrAuto),
    MarginRight(LengthPercentageOrAuto),
    MarginBottom(LengthPercentageOrAuto),
    MarginLeft(LengthPercentageOrAuto),
    PaddingTop(LengthPercentageOrAuto),
    PaddingRight(LengthPercentageOrAuto),
    PaddingBottom(LengthPercentageOrAuto),
    PaddingLeft(LengthPercentageOrAuto),
    BorderTopWidth(BorderSideWidth),
    BorderRightWidth(BorderSideWidth),
    BorderBottomWidth(BorderSideWidth),
    BorderLeftWidth(BorderSideWidth),
    BorderTopStyle(CssLineStyle),
    BorderRightStyle(CssLineStyle),
    BorderBottomStyle(CssLineStyle),
    BorderLeftStyle(CssLineStyle),
    BorderTopColor(CssColor),
    BorderRightColor(CssColor),
    BorderBottomColor(CssColor),
    BorderLeftColor(CssColor),
    LineHeight(CssLineHeight),
    BorderTopLeftRadius(LengthPercentage),
    BorderTopRightRadius(LengthPercentage),
    BorderBottomRightRadius(LengthPercentage),
    BorderBottomLeftRadius(LengthPercentage),
}

/// Extract `OwnedProperty` values from a borrowed LightningCSS `Property`.
/// Returns an empty vec for properties we don't yet model. Shorthands are
/// expanded into their constituent longhands.
fn collect_owned_properties(property: &Property<'_>) -> Vec<OwnedProperty> {
    match property {
        Property::Color(c) => vec![OwnedProperty::Color(c.clone())],
        Property::BackgroundColor(c) => vec![OwnedProperty::BackgroundColor(c.clone())],
        Property::Display(d) => vec![OwnedProperty::Display(d.clone())],
        Property::FontSize(fs) => vec![OwnedProperty::FontSize(fs.clone())],
        Property::FontWeight(fw) => vec![OwnedProperty::FontWeight(fw.clone())],
        Property::FontFamily(families) => {
            let names: Vec<String> = families.iter().map(resolve::font_family_name).collect();
            vec![OwnedProperty::FontFamily(names)]
        }
        Property::LineHeight(lh) => vec![OwnedProperty::LineHeight(lh.clone())],

        // Margin longhands
        Property::MarginTop(m) => vec![OwnedProperty::MarginTop(m.clone())],
        Property::MarginRight(m) => vec![OwnedProperty::MarginRight(m.clone())],
        Property::MarginBottom(m) => vec![OwnedProperty::MarginBottom(m.clone())],
        Property::MarginLeft(m) => vec![OwnedProperty::MarginLeft(m.clone())],
        // Margin shorthand
        Property::Margin(m) => vec![
            OwnedProperty::MarginTop(m.top.clone()),
            OwnedProperty::MarginRight(m.right.clone()),
            OwnedProperty::MarginBottom(m.bottom.clone()),
            OwnedProperty::MarginLeft(m.left.clone()),
        ],

        // Padding longhands
        Property::PaddingTop(p) => vec![OwnedProperty::PaddingTop(p.clone())],
        Property::PaddingRight(p) => vec![OwnedProperty::PaddingRight(p.clone())],
        Property::PaddingBottom(p) => vec![OwnedProperty::PaddingBottom(p.clone())],
        Property::PaddingLeft(p) => vec![OwnedProperty::PaddingLeft(p.clone())],
        // Padding shorthand
        Property::Padding(p) => vec![
            OwnedProperty::PaddingTop(p.top.clone()),
            OwnedProperty::PaddingRight(p.right.clone()),
            OwnedProperty::PaddingBottom(p.bottom.clone()),
            OwnedProperty::PaddingLeft(p.left.clone()),
        ],

        // Border longhands: width
        Property::BorderTopWidth(w) => vec![OwnedProperty::BorderTopWidth(w.clone())],
        Property::BorderRightWidth(w) => vec![OwnedProperty::BorderRightWidth(w.clone())],
        Property::BorderBottomWidth(w) => vec![OwnedProperty::BorderBottomWidth(w.clone())],
        Property::BorderLeftWidth(w) => vec![OwnedProperty::BorderLeftWidth(w.clone())],
        // Border longhands: style
        Property::BorderTopStyle(s) => vec![OwnedProperty::BorderTopStyle(*s)],
        Property::BorderRightStyle(s) => vec![OwnedProperty::BorderRightStyle(*s)],
        Property::BorderBottomStyle(s) => vec![OwnedProperty::BorderBottomStyle(*s)],
        Property::BorderLeftStyle(s) => vec![OwnedProperty::BorderLeftStyle(*s)],
        // Border longhands: color
        Property::BorderTopColor(c) => vec![OwnedProperty::BorderTopColor(c.clone())],
        Property::BorderRightColor(c) => vec![OwnedProperty::BorderRightColor(c.clone())],
        Property::BorderBottomColor(c) => vec![OwnedProperty::BorderBottomColor(c.clone())],
        Property::BorderLeftColor(c) => vec![OwnedProperty::BorderLeftColor(c.clone())],

        // Border side shorthands (e.g. `border-bottom: 2px solid #ccc`)
        Property::BorderTop(b) => vec![
            OwnedProperty::BorderTopWidth(b.width.clone()),
            OwnedProperty::BorderTopStyle(b.style),
            OwnedProperty::BorderTopColor(b.color.clone()),
        ],
        Property::BorderRight(b) => vec![
            OwnedProperty::BorderRightWidth(b.width.clone()),
            OwnedProperty::BorderRightStyle(b.style),
            OwnedProperty::BorderRightColor(b.color.clone()),
        ],
        Property::BorderBottom(b) => vec![
            OwnedProperty::BorderBottomWidth(b.width.clone()),
            OwnedProperty::BorderBottomStyle(b.style),
            OwnedProperty::BorderBottomColor(b.color.clone()),
        ],
        Property::BorderLeft(b) => vec![
            OwnedProperty::BorderLeftWidth(b.width.clone()),
            OwnedProperty::BorderLeftStyle(b.style),
            OwnedProperty::BorderLeftColor(b.color.clone()),
        ],

        // Border all-sides shorthands
        Property::BorderWidth(bw) => vec![
            OwnedProperty::BorderTopWidth(bw.top.clone()),
            OwnedProperty::BorderRightWidth(bw.right.clone()),
            OwnedProperty::BorderBottomWidth(bw.bottom.clone()),
            OwnedProperty::BorderLeftWidth(bw.left.clone()),
        ],
        Property::BorderStyle(bs) => vec![
            OwnedProperty::BorderTopStyle(bs.top),
            OwnedProperty::BorderRightStyle(bs.right),
            OwnedProperty::BorderBottomStyle(bs.bottom),
            OwnedProperty::BorderLeftStyle(bs.left),
        ],
        Property::BorderColor(bc) => vec![
            OwnedProperty::BorderTopColor(bc.top.clone()),
            OwnedProperty::BorderRightColor(bc.right.clone()),
            OwnedProperty::BorderBottomColor(bc.bottom.clone()),
            OwnedProperty::BorderLeftColor(bc.left.clone()),
        ],

        // `border: 1px solid #ccc` — sets all four sides
        Property::Border(b) => vec![
            OwnedProperty::BorderTopWidth(b.width.clone()),
            OwnedProperty::BorderTopStyle(b.style),
            OwnedProperty::BorderTopColor(b.color.clone()),
            OwnedProperty::BorderRightWidth(b.width.clone()),
            OwnedProperty::BorderRightStyle(b.style),
            OwnedProperty::BorderRightColor(b.color.clone()),
            OwnedProperty::BorderBottomWidth(b.width.clone()),
            OwnedProperty::BorderBottomStyle(b.style),
            OwnedProperty::BorderBottomColor(b.color.clone()),
            OwnedProperty::BorderLeftWidth(b.width.clone()),
            OwnedProperty::BorderLeftStyle(b.style),
            OwnedProperty::BorderLeftColor(b.color.clone()),
        ],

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

        _ => vec![],
    }
}

/// Apply a single owned property to a `ComputedStyles`, resolving any
/// relative lengths (`em`/`%`) against `parent_font_size`.
fn apply_owned_property(prop: &OwnedProperty, styles: &mut ComputedStyles, parent_font_size: f32) {
    match prop {
        OwnedProperty::Color(c) => {
            if let Some(color) = resolve::css_color_to_owned(c) {
                styles.typography.color = color;
            }
        }
        OwnedProperty::BackgroundColor(c) => {
            if let Some(color) = resolve::css_color_to_owned(c) {
                styles.color.background_color = color;
            }
        }
        OwnedProperty::Display(d) => {
            styles.display = resolve::css_display_to_owned(d);
        }
        OwnedProperty::FontSize(fs) => {
            styles.typography.font_size = resolve::css_font_size_to_px(fs, parent_font_size);
        }
        OwnedProperty::FontWeight(fw) => {
            styles.typography.font_weight = resolve::css_font_weight_to_u16(fw);
        }
        OwnedProperty::FontFamily(names) => {
            if !names.is_empty() {
                styles.typography.font_family = names.clone();
            }
        }
        OwnedProperty::MarginTop(m) => {
            apply_length(&mut styles.box_model.margin.top, m, parent_font_size)
        }
        OwnedProperty::MarginRight(m) => {
            apply_length(&mut styles.box_model.margin.right, m, parent_font_size)
        }
        OwnedProperty::MarginBottom(m) => {
            apply_length(&mut styles.box_model.margin.bottom, m, parent_font_size)
        }
        OwnedProperty::MarginLeft(m) => {
            apply_length(&mut styles.box_model.margin.left, m, parent_font_size)
        }
        OwnedProperty::PaddingTop(p) => {
            apply_length(&mut styles.box_model.padding.top, p, parent_font_size)
        }
        OwnedProperty::PaddingRight(p) => {
            apply_length(&mut styles.box_model.padding.right, p, parent_font_size)
        }
        OwnedProperty::PaddingBottom(p) => {
            apply_length(&mut styles.box_model.padding.bottom, p, parent_font_size)
        }
        OwnedProperty::PaddingLeft(p) => {
            apply_length(&mut styles.box_model.padding.left, p, parent_font_size)
        }
        OwnedProperty::BorderTopWidth(w) => {
            styles.box_model.border_width.top =
                resolve::border_side_width_to_px(w, parent_font_size);
        }
        OwnedProperty::BorderRightWidth(w) => {
            styles.box_model.border_width.right =
                resolve::border_side_width_to_px(w, parent_font_size);
        }
        OwnedProperty::BorderBottomWidth(w) => {
            styles.box_model.border_width.bottom =
                resolve::border_side_width_to_px(w, parent_font_size);
        }
        OwnedProperty::BorderLeftWidth(w) => {
            styles.box_model.border_width.left =
                resolve::border_side_width_to_px(w, parent_font_size);
        }
        OwnedProperty::BorderTopStyle(s) => {
            styles.border.top_style = resolve::line_style_to_border_style(s);
        }
        OwnedProperty::BorderRightStyle(s) => {
            styles.border.right_style = resolve::line_style_to_border_style(s);
        }
        OwnedProperty::BorderBottomStyle(s) => {
            styles.border.bottom_style = resolve::line_style_to_border_style(s);
        }
        OwnedProperty::BorderLeftStyle(s) => {
            styles.border.left_style = resolve::line_style_to_border_style(s);
        }
        OwnedProperty::BorderTopColor(c) => {
            if let Some(color) = resolve::css_color_to_owned(c) {
                styles.border.top_color = color;
            }
        }
        OwnedProperty::BorderRightColor(c) => {
            if let Some(color) = resolve::css_color_to_owned(c) {
                styles.border.right_color = color;
            }
        }
        OwnedProperty::BorderBottomColor(c) => {
            if let Some(color) = resolve::css_color_to_owned(c) {
                styles.border.bottom_color = color;
            }
        }
        OwnedProperty::BorderLeftColor(c) => {
            if let Some(color) = resolve::css_color_to_owned(c) {
                styles.border.left_color = color;
            }
        }
        OwnedProperty::LineHeight(lh) => {
            styles.typography.line_height =
                resolve::line_height_to_px(lh, styles.typography.font_size);
        }
        OwnedProperty::BorderTopLeftRadius(lp) => {
            styles.border_radius.top_left =
                resolve::length_percentage_to_dimension(lp, parent_font_size);
        }
        OwnedProperty::BorderTopRightRadius(lp) => {
            styles.border_radius.top_right =
                resolve::length_percentage_to_dimension(lp, parent_font_size);
        }
        OwnedProperty::BorderBottomRightRadius(lp) => {
            styles.border_radius.bottom_right =
                resolve::length_percentage_to_dimension(lp, parent_font_size);
        }
        OwnedProperty::BorderBottomLeftRadius(lp) => {
            styles.border_radius.bottom_left =
                resolve::length_percentage_to_dimension(lp, parent_font_size);
        }
    }
}

fn apply_length(target: &mut f32, value: &LengthPercentageOrAuto, parent_font_size: f32) {
    if let Some(px) = resolve::length_percentage_or_auto_to_px(value, parent_font_size, 0.0) {
        *target = px;
    }
}

/// Parse an inline `style="..."` attribute value into owned properties by
/// wrapping it as the body of a throwaway rule and parsing it as a full
/// stylesheet (LightningCSS's `StyleAttribute` API has its own declaration
/// type; reusing the stylesheet parser here keeps a single code path for
/// declaration extraction).
fn parse_inline_style(style_attr: &str) -> Result<Vec<OwnedProperty>, CssError> {
    let wrapped = format!("x {{ {} }}", style_attr);
    let stylesheet = StyleSheet::parse(&wrapped, ParserOptions::default())
        .map_err(|e| CssError::ParseError(e.to_string()))?;

    let mut props = Vec::new();
    for rule in &stylesheet.rules.0 {
        if let CssRule::Style(style_rule) = rule {
            props.extend(
                style_rule
                    .declarations
                    .declarations
                    .iter()
                    .chain(style_rule.declarations.important_declarations.iter())
                    .flat_map(collect_owned_properties),
            );
        }
    }
    Ok(props)
}

/// Set UA (user-agent) default styles for common HTML tags: display type,
/// heading sizes/weights/margins, paragraph margins, bold/italic defaults,
/// and the body's default margin.
fn apply_ua_defaults(tag: &str, styles: &mut ComputedStyles) {
    styles.display = match tag {
        "html" | "body" | "div" | "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol"
        | "li" | "section" | "article" | "header" | "footer" | "main" | "nav" | "table"
        | "thead" | "tbody" | "tfoot" | "tr" | "td" | "th" | "caption" | "img" | "svg" => {
            style::Display::Block
        }
        "span" | "a" | "strong" | "em" | "b" | "i" | "u" | "code" => style::Display::Inline,
        "head" | "script" | "style" | "meta" | "link" | "title" => style::Display::None,
        _ => style::Display::Block,
    };

    match tag {
        "h1" => {
            styles.typography.font_size = 32.0;
            styles.typography.font_weight = 700;
            styles.box_model.margin.top = 21.44;
            styles.box_model.margin.bottom = 21.44;
        }
        "h2" => {
            styles.typography.font_size = 24.0;
            styles.typography.font_weight = 700;
            styles.box_model.margin.top = 19.92;
            styles.box_model.margin.bottom = 19.92;
        }
        "h3" => {
            styles.typography.font_size = 18.72;
            styles.typography.font_weight = 700;
            styles.box_model.margin.top = 18.72;
            styles.box_model.margin.bottom = 18.72;
        }
        "p" => {
            styles.box_model.margin.top = 16.0;
            styles.box_model.margin.bottom = 16.0;
        }
        "strong" | "b" => {
            styles.typography.font_weight = 700;
        }
        "em" | "i" => {
            styles.typography.font_style = style::FontStyle::Italic;
        }
        "body" => {
            styles.box_model.margin = Sides::all(8.0);
        }
        _ => {}
    }
}

/// Parses stylesheets and resolves the CSS cascade against a parsed HTML
/// document, producing an IR `Document` with fully computed styles.
pub struct StyleResolver {
    rules: Vec<CssDeclaration>,
    next_order: usize,
    page_margins: style::PageMargins,
}

impl StyleResolver {
    pub fn new() -> Self {
        Self {
            rules: Vec::new(),
            next_order: 0,
            page_margins: style::PageMargins::default(),
        }
    }

    /// Parse a CSS stylesheet and add its style rules to this resolver.
    ///
    /// Rules are appended in source order, which (together with
    /// specificity) determines cascade precedence in `resolve()`.
    pub fn add_stylesheet(&mut self, css: &str) -> Result<(), CssError> {
        let stylesheet = StyleSheet::parse(css, ParserOptions::default())
            .map_err(|e| CssError::ParseError(e.to_string()))?;

        for rule in &stylesheet.rules.0 {
            if let CssRule::Page(page_rule) = rule {
                for prop in page_rule
                    .declarations
                    .declarations
                    .iter()
                    .chain(page_rule.declarations.important_declarations.iter())
                {
                    if let Property::Margin(margin) = prop {
                        if let Some(v) =
                            resolve::length_percentage_or_auto_to_px(&margin.top, 16.0, 0.0)
                        {
                            self.page_margins.top = v;
                        }
                        if let Some(v) =
                            resolve::length_percentage_or_auto_to_px(&margin.right, 16.0, 0.0)
                        {
                            self.page_margins.right = v;
                        }
                        if let Some(v) =
                            resolve::length_percentage_or_auto_to_px(&margin.bottom, 16.0, 0.0)
                        {
                            self.page_margins.bottom = v;
                        }
                        if let Some(v) =
                            resolve::length_percentage_or_auto_to_px(&margin.left, 16.0, 0.0)
                        {
                            self.page_margins.left = v;
                        }
                    }
                }
                continue;
            }

            let CssRule::Style(style_rule) = rule else {
                continue;
            };

            let selector_text = style_rule
                .selectors
                .to_css_string(PrinterOptions::default())
                .map_err(|e| CssError::ParseError(e.to_string()))?;

            let properties: Vec<OwnedProperty> = style_rule
                .declarations
                .declarations
                .iter()
                .chain(style_rule.declarations.important_declarations.iter())
                .flat_map(collect_owned_properties)
                .collect();

            for part in selector_text.split(',') {
                let selector = parse_selector(part.trim());
                if selector.parts.is_empty() {
                    continue;
                }
                self.rules.push(CssDeclaration {
                    selector,
                    properties: properties.clone(),
                    source_order: self.next_order,
                });
                self.next_order += 1;
            }
        }

        Ok(())
    }

    /// Resolve the cascade against a parsed HTML document, producing an IR
    /// `Document` with computed styles on every element and (non-whitespace)
    /// text node.
    ///
    /// Stylesheets already registered via `add_stylesheet` are combined with
    /// any `<style>` blocks found in `parsed.stylesheets` (author stylesheets
    /// from the document itself take effect alongside, and after, previously
    /// registered ones, per source order).
    pub fn resolve(&self, parsed: &ParsedHtml) -> Result<Document, CssError> {
        let mut resolver = StyleResolver {
            rules: self.rules.clone(),
            next_order: self.next_order,
            page_margins: self.page_margins,
        };
        for css in &parsed.stylesheets {
            resolver.add_stylesheet(css)?;
        }

        let mut doc = Document::new();
        doc.page_margins = resolver.page_margins;
        let root_styles = ComputedStyles::default();
        let root_id = doc.root();
        convert_children(
            &parsed.dom,
            parsed.dom.root(),
            &mut doc,
            root_id,
            &resolver.rules,
            &root_styles,
        )?;
        Ok(doc)
    }
}

impl Default for StyleResolver {
    fn default() -> Self {
        Self::new()
    }
}

/// Compute the final styles for an element: inherit typography from the
/// parent, apply UA defaults, then apply matching author rules (sorted by
/// specificity, then source order), then inline `style="..."` (highest
/// precedence of all).
fn compute_element_styles(
    tag: &str,
    attributes: &HashMap<String, String>,
    parent_styles: &ComputedStyles,
    rules: &[CssDeclaration],
) -> Result<ComputedStyles, CssError> {
    // Inherited properties: typography (font family/size/weight/style,
    // line-height, color). Everything else (display, box model, size,
    // background, border) is NOT inherited and stays at its default.
    let mut styles = ComputedStyles {
        typography: parent_styles.typography.clone(),
        ..Default::default()
    };

    apply_ua_defaults(tag, &mut styles);

    let parent_font_size = parent_styles.typography.font_size;

    let mut matched: Vec<&CssDeclaration> = rules
        .iter()
        .filter(|decl| decl.selector.matches(tag, attributes))
        .collect();
    matched.sort_by(|a, b| {
        a.selector
            .specificity()
            .cmp(&b.selector.specificity())
            .then(a.source_order.cmp(&b.source_order))
    });

    for decl in matched {
        for prop in &decl.properties {
            apply_owned_property(prop, &mut styles, parent_font_size);
        }
    }

    if let Some(style_attr) = attributes.get("style") {
        for prop in parse_inline_style(style_attr)? {
            apply_owned_property(&prop, &mut styles, parent_font_size);
        }
    }

    Ok(styles)
}

fn convert_children(
    dom: &DomDocument,
    dom_id: DomNodeId,
    doc: &mut Document,
    ir_parent: NodeId,
    rules: &[CssDeclaration],
    parent_styles: &ComputedStyles,
) -> Result<(), CssError> {
    for &child in dom.children(dom_id) {
        convert_node(dom, child, doc, ir_parent, rules, parent_styles)?;
    }
    Ok(())
}

fn convert_node(
    dom: &DomDocument,
    dom_id: DomNodeId,
    doc: &mut Document,
    ir_parent: NodeId,
    rules: &[CssDeclaration],
    parent_styles: &ComputedStyles,
) -> Result<(), CssError> {
    match &dom.node(dom_id).kind {
        DomNodeKind::Document => {
            convert_children(dom, dom_id, doc, ir_parent, rules, parent_styles)?;
        }
        DomNodeKind::Element { tag, attributes } => {
            let styles = compute_element_styles(tag, attributes, parent_styles, rules)?;
            let ir_id = doc.add_node(
                NodeKind::Element {
                    tag: tag.clone(),
                    attributes: attributes.clone(),
                    styles: styles.clone(),
                },
                Some(ir_parent),
            );
            convert_children(dom, dom_id, doc, ir_id, rules, &styles)?;
        }
        DomNodeKind::Text { content } => {
            if !content.trim().is_empty() {
                doc.add_node(
                    NodeKind::Text {
                        content: content.clone(),
                        styles: parent_styles.clone(),
                    },
                    Some(ir_parent),
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf2html_core::node::NodeKind as IrNodeKind;
    use pdf2html_core::style::{Color, Display};
    use pdf2html_parse_html::parse_html;

    /// Recursively find the first IR element with the given tag name.
    fn find_element_in_doc(doc: &Document, id: NodeId, tag_name: &str) -> Option<NodeId> {
        if let IrNodeKind::Element { tag, .. } = &doc.node(id).kind {
            if tag == tag_name {
                return Some(id);
            }
        }
        for &child in doc.children(id) {
            if let Some(found) = find_element_in_doc(doc, child, tag_name) {
                return Some(found);
            }
        }
        None
    }

    /// Recursively find all IR elements with the given tag name.
    fn find_all_elements(doc: &Document, id: NodeId, tag_name: &str) -> Vec<NodeId> {
        let mut found = Vec::new();
        if let IrNodeKind::Element { tag, .. } = &doc.node(id).kind {
            if tag == tag_name {
                found.push(id);
            }
        }
        for &child in doc.children(id) {
            found.extend(find_all_elements(doc, child, tag_name));
        }
        found
    }

    #[test]
    fn resolve_tag_color() {
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet("p { color: red; }").unwrap();
        let parsed = parse_html("<p>Hello</p>").unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let p = find_element_in_doc(&doc, doc.root(), "p").expect("p element");
        let styles = doc.node(p).kind.styles().expect("p has styles");
        assert_eq!(styles.typography.color, Color::rgb(255, 0, 0));
    }

    #[test]
    fn resolve_display_none() {
        let mut resolver = StyleResolver::new();
        resolver
            .add_stylesheet(".hidden { display: none; }")
            .unwrap();
        let parsed = parse_html(r#"<div class="hidden">Hi</div>"#).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let div = find_element_in_doc(&doc, doc.root(), "div").expect("div element");
        let styles = doc.node(div).kind.styles().expect("div has styles");
        assert_eq!(styles.display, Display::None);
    }

    #[test]
    fn specificity_id_beats_class() {
        let mut resolver = StyleResolver::new();
        resolver
            .add_stylesheet("#special { color: green; } .normal { color: blue; }")
            .unwrap();
        let parsed = parse_html(r#"<div id="special" class="normal">Hi</div>"#).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let div = find_element_in_doc(&doc, doc.root(), "div").expect("div element");
        let styles = doc.node(div).kind.styles().expect("div has styles");
        assert_eq!(styles.typography.color, Color::rgb(0, 128, 0));
    }

    #[test]
    fn inline_style_wins() {
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet("p { color: red; }").unwrap();
        let parsed = parse_html(r#"<p style="color: blue">Hi</p>"#).unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let p = find_element_in_doc(&doc, doc.root(), "p").expect("p element");
        let styles = doc.node(p).kind.styles().expect("p has styles");
        assert_eq!(styles.typography.color, Color::rgb(0, 0, 255));
    }

    #[test]
    fn font_size_em_resolves() {
        let mut resolver = StyleResolver::new();
        resolver
            .add_stylesheet("div { font-size: 20px; } p { font-size: 2em; }")
            .unwrap();
        let parsed = parse_html("<div><p>Hi</p></div>").unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let p = find_element_in_doc(&doc, doc.root(), "p").expect("p element");
        let styles = doc.node(p).kind.styles().expect("p has styles");
        assert_eq!(styles.typography.font_size, 40.0);
    }

    #[test]
    fn color_inherits_to_text_node() {
        let mut resolver = StyleResolver::new();
        resolver.add_stylesheet("p { color: red; }").unwrap();
        let parsed = parse_html("<p>Hello</p>").unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let p = find_element_in_doc(&doc, doc.root(), "p").expect("p element");
        let text_id = doc.children(p)[0];
        let text_styles = doc.node(text_id).kind.styles().expect("text has styles");
        assert_eq!(text_styles.typography.color, Color::rgb(255, 0, 0));

        // find_all_elements sanity check: exactly one <p> in the document.
        assert_eq!(find_all_elements(&doc, doc.root(), "p").len(), 1);
    }

    #[test]
    fn border_radius_shorthand_parses() {
        let mut resolver = StyleResolver::new();
        resolver
            .add_stylesheet("div { border-radius: 10px; }")
            .unwrap();
        let parsed = parse_html("<div>test</div>").unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let div = find_element_in_doc(&doc, doc.root(), "div").expect("div element");
        let styles = doc.node(div).kind.styles().expect("div has styles");
        assert_eq!(
            styles.border_radius.top_left,
            pdf2html_core::style::Dimension::Px(10.0)
        );
        assert_eq!(
            styles.border_radius.top_right,
            pdf2html_core::style::Dimension::Px(10.0)
        );
        assert_eq!(
            styles.border_radius.bottom_right,
            pdf2html_core::style::Dimension::Px(10.0)
        );
        assert_eq!(
            styles.border_radius.bottom_left,
            pdf2html_core::style::Dimension::Px(10.0)
        );
    }

    #[test]
    fn border_radius_longhands_parse() {
        let mut resolver = StyleResolver::new();
        resolver
            .add_stylesheet("div { border-top-left-radius: 5px; border-bottom-right-radius: 50%; }")
            .unwrap();
        let parsed = parse_html("<div>test</div>").unwrap();
        let doc = resolver.resolve(&parsed).unwrap();

        let div = find_element_in_doc(&doc, doc.root(), "div").expect("div element");
        let styles = doc.node(div).kind.styles().expect("div has styles");
        assert_eq!(
            styles.border_radius.top_left,
            pdf2html_core::style::Dimension::Px(5.0)
        );
        assert_eq!(
            styles.border_radius.top_right,
            pdf2html_core::style::Dimension::Px(0.0)
        );
        assert_eq!(
            styles.border_radius.bottom_right,
            pdf2html_core::style::Dimension::Percent(50.0)
        );
        assert_eq!(
            styles.border_radius.bottom_left,
            pdf2html_core::style::Dimension::Px(0.0)
        );
    }
}
