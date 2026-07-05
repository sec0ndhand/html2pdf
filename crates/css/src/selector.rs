use std::collections::HashMap;

/// CSS specificity, ordered `(id_count, class_count, tag_count)`.
///
/// The derived `Ord` compares fields in declaration order, so ids dominate
/// classes which dominate tag/type selectors — matching the CSS spec.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Specificity(pub u32, pub u32, pub u32);

/// A single simple selector component (phase 1: no combinators, no
/// pseudo-classes/elements, no attribute selectors beyond class/id).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SimpleSelector {
    Tag(String),
    Class(String),
    Id(String),
    Universal,
}

impl SimpleSelector {
    pub fn specificity(&self) -> Specificity {
        match self {
            SimpleSelector::Id(_) => Specificity(1, 0, 0),
            SimpleSelector::Class(_) => Specificity(0, 1, 0),
            SimpleSelector::Tag(_) => Specificity(0, 0, 1),
            SimpleSelector::Universal => Specificity(0, 0, 0),
        }
    }
}

/// A compound selector: a set of simple selectors that must all match the
/// same element (e.g. `div.foo#bar` -> `[Tag(div), Class(foo), Id(bar)]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    pub parts: Vec<SimpleSelector>,
}

impl Selector {
    pub fn new(parts: Vec<SimpleSelector>) -> Self {
        Self { parts }
    }

    pub fn specificity(&self) -> Specificity {
        self.parts.iter().fold(Specificity::default(), |acc, part| {
            let s = part.specificity();
            Specificity(acc.0 + s.0, acc.1 + s.1, acc.2 + s.2)
        })
    }

    pub fn matches(&self, tag: &str, attributes: &HashMap<String, String>) -> bool {
        self.parts
            .iter()
            .all(|part| matches_simple_selector(part, tag, attributes))
    }
}

/// Parse a single (compound) selector string such as `div.foo#bar` into its
/// simple selector parts.
///
/// Phase 1 only supports tag/class/id/universal parts on a single compound
/// selector (no combinators). Callers are expected to have already reduced a
/// full selector list down to individual compound-selector strings.
pub fn parse_simple_selector(input: &str) -> Selector {
    let input = input.trim();
    let mut parts = Vec::new();

    if input.is_empty() {
        return Selector::new(parts);
    }

    if input == "*" {
        parts.push(SimpleSelector::Universal);
        return Selector::new(parts);
    }

    // Split the compound selector into pieces starting at each `.` or `#`,
    // keeping a leading tag name (if any) as its own piece.
    let mut current = String::new();
    let mut pieces: Vec<String> = Vec::new();
    for ch in input.chars() {
        if ch == '.' || ch == '#' {
            if !current.is_empty() {
                pieces.push(std::mem::take(&mut current));
            }
            current.push(ch);
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }

    for piece in pieces {
        if let Some(name) = piece.strip_prefix('.') {
            if !name.is_empty() {
                parts.push(SimpleSelector::Class(name.to_string()));
            }
        } else if let Some(name) = piece.strip_prefix('#') {
            if !name.is_empty() {
                parts.push(SimpleSelector::Id(name.to_string()));
            }
        } else if piece == "*" {
            parts.push(SimpleSelector::Universal);
        } else if !piece.is_empty() {
            parts.push(SimpleSelector::Tag(piece.to_lowercase()));
        }
    }

    Selector::new(parts)
}

/// Parse a full selector (potentially containing descendant/child/sibling
/// combinators, e.g. `div p.foo` or `ul > li`) and return only the subject
/// (rightmost) compound selector.
///
/// Phase 1 does not implement combinator/ancestor matching, so any ancestor
/// context is discarded — only the final compound selector determines
/// whether an element matches.
pub fn parse_selector(full: &str) -> Selector {
    let normalized = full.replace(['>', '+', '~'], " ");
    let rightmost = normalized.split_whitespace().last().unwrap_or("");
    parse_simple_selector(rightmost)
}

/// Match a single simple selector against an element's tag name and
/// attributes.
pub fn matches_simple_selector(
    selector: &SimpleSelector,
    tag: &str,
    attributes: &HashMap<String, String>,
) -> bool {
    match selector {
        SimpleSelector::Universal => true,
        SimpleSelector::Tag(name) => tag.eq_ignore_ascii_case(name),
        SimpleSelector::Class(name) => attributes
            .get("class")
            .map(|classes| classes.split_whitespace().any(|c| c == name))
            .unwrap_or(false),
        SimpleSelector::Id(name) => attributes
            .get("id")
            .map(|id| id == name)
            .unwrap_or(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn match_tag_selector() {
        let sel = SimpleSelector::Tag("p".to_string());
        assert!(matches_simple_selector(&sel, "p", &attrs(&[])));
        assert!(!matches_simple_selector(&sel, "div", &attrs(&[])));
    }

    #[test]
    fn match_class_selector() {
        let sel = SimpleSelector::Class("foo".to_string());
        assert!(matches_simple_selector(
            &sel,
            "div",
            &attrs(&[("class", "foo bar")])
        ));
        assert!(!matches_simple_selector(
            &sel,
            "div",
            &attrs(&[("class", "bar baz")])
        ));
    }

    #[test]
    fn match_id_selector() {
        let sel = SimpleSelector::Id("main".to_string());
        assert!(matches_simple_selector(
            &sel,
            "div",
            &attrs(&[("id", "main")])
        ));
        assert!(!matches_simple_selector(
            &sel,
            "div",
            &attrs(&[("id", "other")])
        ));
    }

    #[test]
    fn specificity_ordering() {
        let id_sel = parse_simple_selector("#main");
        let class_sel = parse_simple_selector(".foo");
        let tag_sel = parse_simple_selector("div");

        assert!(id_sel.specificity() > class_sel.specificity());
        assert!(class_sel.specificity() > tag_sel.specificity());
    }
}
