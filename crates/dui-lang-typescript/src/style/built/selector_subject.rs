//! Owns what a selector requires of the element it ends at.

use crate::syntax::{File, children};
use dui_core::source_model as m;
use dui_css::value::css_ident;
use tree_sitter::Node as Ast;

pub(super) struct Selector<'a> {
    pub(super) text: &'a str,
    // A necessary type or class on the subject. Ancestors never qualify here.
    pub(super) subject: Subject<'a>,
}

// Conditions necessary for a selector to apply to an intrinsic element.
// Keeping alternatives avoids counting :is() branches as simultaneous requirements.
pub(super) enum Subject<'a> {
    Unknown,
    PseudoElement,
    Tag(&'a str),
    Class(String),
    Attribute(&'a str),
    Id(&'a str),
    All(Vec<Self>),
    Any(Vec<Self>),
}

pub(super) fn required_subject_class<'a>(subject: &'a Subject<'a>) -> Option<&'a str> {
    match subject {
        Subject::Class(class) => Some(class),
        Subject::All(parts) => parts.iter().find_map(required_subject_class),
        _ => None,
    }
}

impl Subject<'_> {
    pub(super) fn excludes(&self, classes: Option<&str>, el: &m::Element, spread: bool) -> bool {
        match self {
            Self::Unknown => false,
            Self::PseudoElement => true,
            Self::Tag(tag) => !tag.eq_ignore_ascii_case(&el.tag),
            Self::Class(class) => {
                classes.is_some_and(|s| !s.split_ascii_whitespace().any(|v| v == class))
            }
            Self::Attribute(key) => !spread && !el.props.contains_key(*key),
            Self::Id(id) => {
                !spread
                    && match el.props.get("id") {
                        None => true,
                        Some(m::Expr::Literal { value }) => {
                            value.as_str().is_some_and(|v| v != *id)
                        }
                        _ => false,
                    }
            }
            Self::All(parts) => parts.iter().any(|p| p.excludes(classes, el, spread)),
            Self::Any(parts) => {
                !parts.is_empty() && parts.iter().all(|p| p.excludes(classes, el, spread))
            }
        }
    }
}

pub(super) fn subject<'a>(file: &'a File, node: Ast<'_>) -> Subject<'a> {
    let parts = children(node);
    match node.kind() {
        "descendant_selector"
        | "child_selector"
        | "adjacent_sibling_selector"
        | "sibling_selector" => parts.last().map_or(Subject::Unknown, |n| subject(file, *n)),
        "tag_name" if ident(file.text(node)) => Subject::Tag(file.text(node)),
        "class_selector" | "id_selector" | "attribute_selector" | "pseudo_class_selector" => {
            let mut conditions = Vec::new();
            for n in parts {
                let raw = file.text(n);
                let condition = match (node.kind(), n.kind()) {
                    ("class_selector", "class_name") => {
                        css_ident(raw).map_or(Subject::Unknown, Subject::Class)
                    }
                    ("attribute_selector", "attribute_name")
                        if raw.starts_with("data-") && ident(raw) =>
                    {
                        Subject::Attribute(raw)
                    }
                    ("id_selector", "id_name") if ident(raw) => Subject::Id(raw),
                    ("pseudo_class_selector", "class_name")
                        if matches!(raw, "before" | "after" | "first-line" | "first-letter") =>
                    {
                        Subject::PseudoElement
                    }
                    ("pseudo_class_selector", "arguments")
                        if n.prev_named_sibling()
                            .is_some_and(|name| matches!(file.text(name), "is" | "where")) =>
                    {
                        Subject::Any(children(n).into_iter().map(|p| subject(file, p)).collect())
                    }
                    (_, kind) if kind.ends_with("_selector") || kind == "tag_name" => {
                        subject(file, n)
                    }
                    _ => Subject::Unknown,
                };
                conditions.push(condition);
            }
            Subject::All(conditions)
        }
        "pseudo_element_selector"
            if parts.iter().any(|n| {
                n.kind() == "tag_name"
                    && (file.text(*n).starts_with("-webkit-")
                        || matches!(
                            file.text(*n),
                            "before"
                                | "after"
                                | "file-selector-button"
                                | "placeholder"
                                | "selection"
                                | "backdrop"
                                | "marker"
                        ))
            }) =>
        {
            Subject::PseudoElement
        }
        _ => Subject::Unknown,
    }
}
pub(super) fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}
