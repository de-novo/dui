//! The size class that a style gives the controls in an element (`controlSize`, such as
//! `View.controlSize(_:)` of SwiftUI). A control that states its own size keeps it. A look has
//! its own names for the sizes it tells apart, so the class takes the nearest of them, and a
//! control that the look draws in one size only stays as it is.
use super::{Chain, Looks};
use crate::source_model::{Element, Node, StyleProperty as P, StyleValue as V};

/// The names of the looks for each class, the nearest first.
const NAMES: [(&str, &[&str]); 5] = [
    ("mini", &["mini", "small"]),
    ("small", &["small"]),
    ("regular", &["regular", "medium"]),
    ("large", &["large"]),
    ("extra-large", &["extra-large", "large"]),
];

/// The class that the element states for itself.
fn stated(element: &Element) -> Option<&str> {
    let declared = (element.style.iter().rev())
        .find(|one| one.property == P::ControlSize && one.when.is_none())?;
    let value = match &declared.value {
        V::Token { resolved, .. } => resolved.as_deref()?,
        value => value,
    };
    match value {
        V::Keyword { value } if value != "inherit" => Some(value),
        _ => None,
    }
}

/// Gives every control without a size the one of the class around it.
pub(super) fn spread(node: &mut Node, around: Option<&str>, looks: &Looks) {
    let own = match node {
        Node::Element(element) => stated(element).map(str::to_owned),
        _ => None,
    };
    let class = own.as_deref().or(around);
    if let (Node::Element(element), Some(class)) = (&mut *node, class)
        && let Some(control) = element.control.as_deref_mut()
        && control.size.is_none()
    {
        let chain = Chain::new(looks.chain(&control.look));
        let names = (NAMES.iter().find(|(name, _)| *name == class)).map_or(&[][..], |(_, all)| all);
        control.size = chain.control(&control.kind).and_then(|(_, look)| {
            let known = names.iter().find(|name| look.knows("size", name))?;
            Some((*known).to_owned())
        });
    }
    for child in node.children_mut() {
        spread(child, class, looks);
    }
}
