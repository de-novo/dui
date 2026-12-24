//! The side SVG text is anchored on. SVG 2 §11.10.1: `start` and `end` name the start and
//! end of the text in its inline base direction, so right-to-left text with `start` is
//! anchored on its right. The rasterizer anchors `start` on the left whatever the
//! direction, so the serializer writes the physical side.

use std::collections::BTreeMap;

/// The anchor an element passes to its children: the logical value and direction it
/// inherits, and the physical value the rasterizer inherits from what was written.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Anchor {
    logical: Side,
    right_to_left: bool,
    written: Side,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Side {
    #[default]
    Start,
    Middle,
    End,
}

impl Side {
    fn read(text: &str) -> Option<Side> {
        match text.trim() {
            "start" => Some(Side::Start),
            "middle" => Some(Side::Middle),
            "end" => Some(Side::End),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Side::Start => "start",
            Side::Middle => "middle",
            Side::End => "end",
        }
    }

    /// The side the rasterizer anchors for this logical side.
    fn physical(self, right_to_left: bool) -> Side {
        match (self, right_to_left) {
            (Side::Start, true) => Side::End,
            (Side::End, true) => Side::Start,
            (side, _) => side,
        }
    }
}

/// Reads `text-anchor` and `direction` from an element's attributes and, on text content,
/// writes the physical anchor where it differs from what the rasterizer would inherit.
/// Returns what the element's children inherit.
pub(crate) fn resolve(
    tag: &str,
    attrs: &mut BTreeMap<String, String>,
    inherited: Anchor,
) -> Anchor {
    let logical = attrs
        .get("text-anchor")
        .and_then(|text| Side::read(text))
        .unwrap_or(inherited.logical);
    let right_to_left = match attrs.get("direction").map(|text| text.trim()) {
        Some("rtl") => true,
        Some("ltr") => false,
        _ => inherited.right_to_left,
    };
    let mut written = attrs
        .get("text-anchor")
        .and_then(|text| Side::read(text))
        .unwrap_or(inherited.written);
    if matches!(tag, "text" | "tspan" | "textPath") {
        let physical = logical.physical(right_to_left);
        if physical != written || attrs.contains_key("text-anchor") {
            attrs.insert("text-anchor".into(), physical.name().into());
        }
        written = physical;
    }
    Anchor {
        logical,
        right_to_left,
        written,
    }
}

/// `alignment-baseline` moves the text directly inside an element and is not inherited (SVG 2
/// §11.10.2; measured in Chrome 161). The rasterizer passes it on to the elements inside, so
/// one of those without its own gets the initial value. Returns whether this element has one.
pub(crate) fn align(tag: &str, attrs: &mut BTreeMap<String, String>, around: bool) -> bool {
    const NAME: &str = "alignment-baseline";
    let text = matches!(tag, "text" | "tspan" | "textPath");
    let own = text && attrs.contains_key(NAME);
    if text && around && !own {
        attrs.insert(NAME.into(), "baseline".into());
    }
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alignment_baseline_stays_with_its_own_text() {
        let mut outer = BTreeMap::from([("alignment-baseline".to_owned(), "hanging".to_owned())]);
        assert!(align("text", &mut outer, false));
        let mut span = BTreeMap::new();
        assert!(!align("tspan", &mut span, true));
        assert_eq!(span["alignment-baseline"], "baseline");
        let mut plain = BTreeMap::new();
        assert!(!align("tspan", &mut plain, false));
        assert!(plain.is_empty());
    }

    fn attrs(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn right_to_left_text_anchors_start_on_the_right() {
        let mut text = attrs(&[("direction", "rtl")]);
        resolve("text", &mut text, Anchor::default());
        assert_eq!(text.get("text-anchor").map(String::as_str), Some("end"));
        let mut text = attrs(&[("direction", "rtl"), ("text-anchor", "end")]);
        resolve("text", &mut text, Anchor::default());
        assert_eq!(text.get("text-anchor").map(String::as_str), Some("start"));
        let mut text = attrs(&[("direction", "rtl"), ("text-anchor", "middle")]);
        resolve("text", &mut text, Anchor::default());
        assert_eq!(text.get("text-anchor").map(String::as_str), Some("middle"));
    }

    #[test]
    fn left_to_right_text_is_left_as_authored() {
        let mut text = attrs(&[]);
        resolve("text", &mut text, Anchor::default());
        assert!(!text.contains_key("text-anchor"));
    }

    #[test]
    fn children_inherit_the_logical_anchor_and_direction() {
        let mut group = attrs(&[("text-anchor", "end"), ("direction", "rtl")]);
        let anchor = resolve("g", &mut group, Anchor::default());
        // A group passes the authored value on unchanged; its text writes the side.
        assert_eq!(group.get("text-anchor").map(String::as_str), Some("end"));
        let mut text = attrs(&[]);
        let anchor = resolve("text", &mut text, anchor);
        assert_eq!(text.get("text-anchor").map(String::as_str), Some("start"));
        // A left-to-right span inside right-to-left text anchors its own `end`.
        let mut span = attrs(&[("direction", "ltr")]);
        resolve("tspan", &mut span, anchor);
        assert_eq!(span.get("text-anchor").map(String::as_str), Some("end"));
    }
}
