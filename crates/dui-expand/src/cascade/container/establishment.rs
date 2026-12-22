//! Which ancestor establishes the container a query asks about.

use super::size::container_side_decision;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::{Decision, Tri};
use crate::options::Viewport;
use dui_core::source_model as sm;

pub(super) fn display_has_inner_type(display: &str, inner: &str) -> bool {
    let display = display.to_ascii_lowercase();
    if display == inner
        || (inner == "flex" && display == "inline-flex")
        || (inner == "grid" && display == "inline-grid")
    {
        return true;
    }
    display.split_ascii_whitespace().any(|token| token == inner)
}

/// Display types in which a child with a definite width keeps that width. Flex and grid
/// are handled separately because their item sizing can change it; every other display
/// type stays unproven rather than guessing the layout semantics of a keyword.
pub(super) fn display_preserves_fixed_width_child(display: &str) -> bool {
    let display = display.to_ascii_lowercase();
    if matches!(
        display.as_str(),
        "block"
            | "flow-root"
            | "inline"
            | "inline-block"
            | "list-item"
            | "table-cell"
            | "table-caption"
    ) {
        return true;
    }
    let tokens = display.split_ascii_whitespace().collect::<Vec<_>>();
    tokens
        .iter()
        .any(|token| matches!(*token, "flow" | "flow-root"))
        && !tokens.iter().any(|token| {
            matches!(
                *token,
                "flex" | "grid" | "table" | "ruby" | "math" | "masonry"
            )
        })
}

/// CSS Containment 3 §3.1 excludes boxes without a principal box, internal table
/// and ruby boxes, and non-atomic inline-level boxes. The compile-time proof uses a
/// narrow list of display values whose validity and box type are both proven; other
/// valid display syntaxes stay conservative rather than being guessed.
pub(super) fn display_supports_inline_size_containment_proof(display: &str) -> bool {
    matches!(
        display.to_ascii_lowercase().as_str(),
        "block" | "flow-root" | "flex" | "inline-flex" | "grid" | "inline-grid" | "inline-block"
    )
}

/// Whether the ancestor at `index` establishes a query container usable for size features,
/// honouring an optional container-name filter. CSS Containment 3 §4.2: the query container
/// is the nearest ancestor with size or inline-size containment whose container-name list
/// includes the queried name.
fn container_establishment(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    name: Option<&str>,
    requires_size: bool,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Tri {
    let type_decision = container_side_decision(
        table,
        tree,
        element,
        "container-type",
        viewport,
        color_scheme,
    );
    let establishes = match &type_decision {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if value == "size" || (value == "inline-size" && !requires_size) => Tri::Yes,
        Decision::Winner { .. } => Tri::No,
        Decision::Absent => Tri::No,
        Decision::Unresolved { .. } => Tri::Maybe,
    };
    // Inline declarations are already materialized on the element rather than in the
    // built-CSS rule table. Until their order and importance are merged into this proof,
    // any inline declaration that can name the container type makes eligibility unknown;
    // crucially, a nearer inline container must not be skipped for an outer one.
    if tree.element(element).inline_container_type_possible {
        return Tri::Maybe;
    }
    if establishes != Tri::Yes {
        return establishes;
    }
    let Some(name) = name else {
        return Tri::Yes;
    };
    let name_decision = container_side_decision(
        table,
        tree,
        element,
        "container-name",
        viewport,
        color_scheme,
    );
    if tree.element(element).inline_container_name_possible {
        return Tri::Maybe;
    }
    match &name_decision {
        Decision::Absent => Tri::No,
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } => {
            if value.split_ascii_whitespace().any(|entry| entry == name) {
                Tri::Yes
            } else {
                Tri::No
            }
        }
        Decision::Winner { .. } | Decision::Unresolved { .. } => Tri::Maybe,
    }
}

pub(super) enum ContainerResolution {
    /// The nearest eligible query container element.
    Found(usize),
    /// No ancestor can establish a query container, so the query can never match here.
    Missing,
    /// Eligibility evidence is incomplete.
    Unknown,
}

pub(super) fn query_container_resolution(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    element: usize,
    name: Option<&str>,
    requires_size: bool,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> ContainerResolution {
    let mut index = element;
    while let Some(parent) = tree.element(index).parent {
        match container_establishment(
            table,
            tree,
            parent,
            name,
            requires_size,
            viewport,
            color_scheme,
        ) {
            Tri::Yes => return ContainerResolution::Found(parent),
            Tri::No => {}
            // A nearer ancestor whose eligibility is unknown can turn out to be the
            // nearest query container. It must not be skipped in favour of an outer one.
            Tri::Maybe => return ContainerResolution::Unknown,
        }
        index = parent;
    }
    ContainerResolution::Missing
}

/// Resolve a query length against compile-time evidence. `em` is intentionally unproven:
/// it is relative to the query container's font size, which the width proof cannot know
/// before deciding font size, and guessing would move off the invariant.
pub(super) fn query_length_px(
    length: &sm::Length,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
) -> Option<f64> {
    match length.unit {
        sm::LengthUnit::Px => Some(length.value),
        sm::LengthUnit::Rem => root_font_size.map(|root| length.value * root),
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            viewport.map(|viewport| length.value * viewport.width / 100.0)
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            viewport
                .and_then(|viewport| viewport.height)
                .map(|height| length.value * height / 100.0)
        }
        sm::LengthUnit::Vmin => viewport.and_then(|viewport| {
            viewport
                .height
                .map(|height| length.value * viewport.width.min(height) / 100.0)
        }),
        sm::LengthUnit::Vmax => viewport.and_then(|viewport| {
            viewport
                .height
                .map(|height| length.value * viewport.width.max(height) / 100.0)
        }),
        _ => None,
    }
}
