//! Direction, content language and observed control states of an element.

use super::state::attr_state;
use crate::cascade::directionality;
use crate::cascade::element_tree::{ElementRecord, ElementTree};
use crate::cascade::evidence::{SelectorDirectionality, Tri};
use dui_core::source_model as sm;

pub(in crate::cascade) fn selector_directionality(
    tree: &ElementTree,
    element: usize,
) -> SelectorDirectionality {
    html_directionality(tree, element, true)
}

/// The directionality of an element (HTML §3.2.6.4): `dir=ltr|rtl` decides it,
/// `dir=auto` and a `bdi` without a valid `dir` take it from their first strong
/// character (no strong character gives ltr), a telephone input is ltr, and every other
/// element takes its parent's; the root is ltr. With `open_attributes_unknown`, an
/// element whose attributes are not closed leaves the answer unknown.
pub(in crate::cascade) fn html_directionality(
    tree: &ElementTree,
    element: usize,
    open_attributes_unknown: bool,
) -> SelectorDirectionality {
    let auto = |record: &ElementRecord| match record.strong_text {
        Some(directionality::StrongText::Ltr | directionality::StrongText::Neutral) => {
            SelectorDirectionality::Ltr
        }
        Some(directionality::StrongText::Rtl) => SelectorDirectionality::Rtl,
        Some(directionality::StrongText::Unknown) | None => SelectorDirectionality::Unknown,
    };
    let mut current = Some(element);
    while let Some(index) = current {
        let record = tree.element(index);
        if record.unknown_attrs.contains("dir") {
            return SelectorDirectionality::Unknown;
        }
        match record
            .attrs
            .get("dir")
            // HTML enumerated attributes are matched ASCII case-insensitively, untrimmed.
            .map(|dir| dir.to_ascii_lowercase())
            .as_deref()
        {
            Some("ltr") => return SelectorDirectionality::Ltr,
            Some("rtl") => return SelectorDirectionality::Rtl,
            Some("auto") => return auto(record),
            Some(_) | None => {}
        }
        if record.tag == "bdi" {
            return auto(record);
        }
        if record.tag == "input"
            && record
                .attrs
                .get("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("tel"))
        {
            return SelectorDirectionality::Ltr;
        }
        if open_attributes_unknown && record.attrs_open {
            return SelectorDirectionality::Unknown;
        }
        current = record.parent;
    }
    SelectorDirectionality::Ltr
}

/// Settled form-control IDL state that an executed model observed (`data-dui-control-*`).
/// It decides `:checked`, `:indeterminate` and `:placeholder-shown` the way the live state
/// does in a browser; without an observation those pseudo-classes keep their markup answer.
pub(super) fn observed_control_flag(element: &ElementRecord, prop: &str) -> Option<Tri> {
    match element.attrs.get(prop).map(String::as_str) {
        Some("true") => Some(Tri::Yes),
        Some("false") => Some(Tri::No),
        _ => None,
    }
}

/// Settled popover visibility observed by execution (`data-dui-popover-open`). Static
/// markup has no attribute that opens a popover, so an unobserved element carrying the
/// `popover` attribute is closed. Uncertain attribute or observed-state evidence stays
/// unresolved.
pub(super) fn popover_open_state(element: &ElementRecord) -> Tri {
    if element.attrs.contains_key("data-dui-popover-open") {
        return observed_control_flag(element, "data-dui-popover-open").unwrap_or(Tri::Maybe);
    }
    attr_state(
        element,
        &sm::CssAttributeSelector {
            name: "popover".into(),
            operator: None,
            value: None,
            case_insensitive: false,
        },
    )
    .and(Tri::No)
}

/// HTML §4.16.3 `:modal`: a dialog that `showModal()` opened. Only that call makes one, so
/// static markup never matches; execution marks the dialog it saw open as modal with
/// `data-dui-dialog-modal`. Fullscreen elements are never shown.
pub(super) fn dialog_modal_state(element: &ElementRecord) -> Tri {
    if element.tag != "dialog" {
        return Tri::No;
    }
    observed_control_flag(element, "data-dui-dialog-modal").unwrap_or(Tri::No)
}

pub(super) fn observed_placeholder_shown(element: &ElementRecord) -> Option<Tri> {
    if !element
        .attrs
        .keys()
        .any(|name| name.starts_with("data-dui-control-"))
    {
        return None;
    }
    // An observed control without a text value (checkbox, radio, select, option) never
    // shows a placeholder.
    let Some(value) = element.attrs.get("data-dui-control-value") else {
        return Some(Tri::No);
    };
    let placeholder = attr_state(
        element,
        &sm::CssAttributeSelector {
            name: "placeholder".into(),
            operator: None,
            value: None,
            case_insensitive: false,
        },
    );
    Some(if value.is_empty() {
        placeholder
    } else {
        Tri::No
    })
}

/// HTML content language follows the nearest explicit declaration. A missing
/// declaration on the entire chain may still be supplied by transport metadata.
fn content_language(tree: &ElementTree, index: usize) -> Option<&str> {
    let mut next = Some(index);
    while let Some(at) = next {
        let element = tree.element(at);
        if element.opaque_component
            || element.namespace.is_svg()
            || element.attrs_open
            || ["lang", "xml:lang", "xmllang"]
                .iter()
                .any(|key| element.unknown_attrs.contains(*key))
            || element.attrs.contains_key("xml:lang")
            || element.attrs.contains_key("xmllang")
        {
            return None;
        }
        if let Some(lang) = element.attrs.get("lang") {
            return (lang.is_empty() || crate::environment_layer::valid_bcp47_language_tag(lang))
                .then_some(lang);
        }
        next = element.parent;
    }
    None
}

/// Selectors 4 §7.2 and RFC 4647 §3.3.2. Only unescaped language tokens
/// are interpreted. Unsupported grammar keeps the whole selector uncertain.
pub(in crate::cascade) fn language_range_matches(language: &str, raw: &str) -> Option<bool> {
    let raw = raw.trim_matches([' ', '\n', '\t', '\r', '\x0c']);
    let quoted = raw.starts_with(['\'', '"']);
    let range = if quoted {
        raw.get(1..)?.strip_suffix(raw.chars().next()?)?
    } else {
        raw
    };
    if range.is_empty() {
        return quoted.then_some(language.is_empty());
    }
    if range.split('-').enumerate().any(|(i, part)| {
        !(quoted && part == "*")
            && (!(1..=8).contains(&part.len())
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit())))
    }) {
        return None;
    }
    let mut tag = language.split('-');
    let mut parts = range.split('-');
    let first = parts.next()?;
    if language.is_empty() || (first != "*" && !first.eq_ignore_ascii_case(tag.next()?)) {
        return Some(false);
    }
    if first == "*" {
        tag.next();
    }
    for wanted in parts.filter(|s| *s != "*") {
        loop {
            let Some(actual) = tag.next() else {
                return Some(false);
            };
            if actual.eq_ignore_ascii_case(wanted) {
                break;
            }
            if actual.len() == 1 {
                return Some(false);
            }
        }
    }
    Some(true)
}

pub(super) fn language_state(tree: &ElementTree, index: usize, argument: Option<&str>) -> Tri {
    let (Some(language), Some(argument)) = (content_language(tree, index), argument) else {
        return Tri::Maybe;
    };
    let mut matched = false;
    for raw in argument.split(',') {
        let Some(result) = language_range_matches(language, raw) else {
            return Tri::Maybe;
        };
        matched |= result;
    }
    if matched { Tri::Yes } else { Tri::No }
}
