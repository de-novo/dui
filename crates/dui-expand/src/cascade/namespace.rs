//! The namespace HTML tree construction puts every element in (HTML Standard §13.2.6).

use super::element_tree::ElementRecord;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(super) enum Namespace {
    #[default]
    Html,
    Svg,
    MathMl,
}

impl Namespace {
    pub(super) fn is_html(self) -> bool {
        self == Self::Html
    }

    pub(super) fn is_svg(self) -> bool {
        self == Self::Svg
    }

    pub(super) fn is_mathml(self) -> bool {
        self == Self::MathMl
    }

    pub(super) fn uri(self) -> &'static str {
        match self {
            Self::Html => "http://www.w3.org/1999/xhtml",
            Self::Svg => "http://www.w3.org/2000/svg",
            Self::MathMl => "http://www.w3.org/1998/Math/MathML",
        }
    }
}

/// The namespace the children of `parent` are read in, before their own tag counts.
/// `foreignObject`, the token elements of MathML and an `annotation-xml` that says it holds
/// HTML return to HTML.
fn inside(parent: &ElementRecord, child: &str) -> Namespace {
    if parent.tag.eq_ignore_ascii_case("foreignobject") {
        return Namespace::Html;
    }
    if !parent.namespace.is_mathml() {
        return parent.namespace;
    }
    let text = matches!(parent.tag.as_str(), "mi" | "mo" | "mn" | "ms" | "mtext")
        && !matches!(child, "mglyph" | "malignmark");
    let markup = parent.tag == "annotation-xml"
        && parent.attrs.get("encoding").is_some_and(|encoding| {
            encoding.eq_ignore_ascii_case("text/html")
                || encoding.eq_ignore_ascii_case("application/xhtml+xml")
        });
    if text || markup {
        Namespace::Html
    } else {
        Namespace::MathMl
    }
}

/// Records the namespace of every element. A parent is always recorded before its children.
pub(super) fn mark(elements: &mut [ElementRecord]) {
    for index in 0..elements.len() {
        let element = &elements[index];
        let around = element
            .parent
            .and_then(|parent| elements.get(parent))
            .map_or(Namespace::Html, |parent| inside(parent, &element.tag));
        elements[index].namespace = match (around, element.tag.as_str()) {
            (_, "svg") => Namespace::Svg,
            (Namespace::Html, "math") => Namespace::MathMl,
            _ => around,
        };
    }
}
