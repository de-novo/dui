//! Document properties that only a build can decide.

use super::Target;
use super::placement::style_placements;
use crate::syntax::{File, children};
use dui_core::source_model as m;
use dui_core::source_model::{StyleProperty as P, StyleValue as V};
use std::collections::BTreeMap;
use std::sync::Arc;
use tree_sitter::Node as Ast;

/// Record authored `root` and `body` declarations as unresolved when source stylesheets require a
/// build, so affected document properties stay explicit rather than guessed or silently omitted.
pub(crate) fn unresolved_for_build(
    base: Option<m::DocumentStyle>,
    files: &BTreeMap<String, Arc<File>>,
    order: &[String],
    artifact: &[String],
) -> Option<m::DocumentStyle> {
    let mut document = base.unwrap_or_default();
    for part in [&mut document.root, &mut document.body]
        .into_iter()
        .flatten()
    {
        for declaration in &mut part.style {
            declaration.value = needs_build(&declaration.from.text);
            declaration.cascade = None;
        }
    }
    for path in order {
        if artifact.contains(path) || !path.ends_with(".css") || path.ends_with(".module.css") {
            continue;
        }
        let Some(file) = files.get(path) else {
            continue;
        };
        let mut stack = vec![file.tree.root_node()];
        while let Some(node) = stack.pop() {
            if node.kind() == "rule_set" {
                add_unresolved_rule(&mut document, file, node);
            } else {
                stack.extend(children(node).into_iter().rev());
            }
        }
    }
    let empty = document.root.is_none()
        && document.body.is_none()
        && document.display_classes.is_empty()
        && document.external_stylesheets.is_empty()
        && document.style_evidence.is_empty()
        && document.font_faces.is_empty()
        && document.mount_ancestors.is_empty();
    (!empty).then_some(document)
}

fn needs_build(text: &str) -> V {
    V::Unresolved {
        text: text.into(),
        reason: crate::css_source::NEEDS_BUILD_REASON.into(),
        refinement: None,
    }
}

/// Adds what a source rule may say about the `root` and `body` elements it selects.
fn add_unresolved_rule(document: &mut m::DocumentStyle, file: &File, rule: Ast<'_>) {
    let parts = children(rule);
    let part = |kind: &str| parts.iter().copied().find(|child| child.kind() == kind);
    let (Some(selectors), Some(block)) = (part("selectors"), part("block")) else {
        return;
    };
    let placements = style_placements(file.text(selectors).trim());
    if placements.is_empty() {
        return;
    }
    for child in children(block) {
        let properties = match child.kind() {
            "declaration" => children(child)
                .first()
                .map_or(&[][..], |name| document_properties(file.text(*name).trim())),
            // Only the build knows what the rule turns into.
            "at_rule" | "postcss_statement" | "ERROR"
                if file.text(child).trim_start().starts_with('@') =>
            {
                &[P::Background, P::Color]
            }
            _ => continue,
        };
        for placement in &placements {
            for property in properties {
                add_unresolved(document, placement.target, *property, file, child);
            }
        }
    }
}

/// The document properties a source declaration sets.
fn document_properties(name: &str) -> &'static [P] {
    match name {
        "background-color" | "background" => &[P::Background],
        "color" => &[P::Color],
        "color-scheme" => &[P::ColorScheme],
        "font-family" => &[P::FontFamily],
        "font-size" => &[P::FontSize],
        "font-weight" => &[P::FontWeight],
        "line-height" => &[P::LineHeight],
        "letter-spacing" => &[P::LetterSpacing],
        "word-spacing" => &[P::WordSpacing],
        "text-shadow" => &[P::TextShadow],
        "font" => &[P::FontFamily, P::FontSize, P::LineHeight],
        _ => &[],
    }
}

fn add_unresolved(
    document: &mut m::DocumentStyle,
    target: Target,
    property: P,
    file: &File,
    node: Ast<'_>,
) {
    let slot = match target {
        Target::Root => &mut document.root,
        Target::Body => &mut document.body,
    };
    let element = slot.get_or_insert_with(|| m::DocumentElementStyle { style: Vec::new() });
    if element
        .style
        .iter()
        .any(|existing| existing.property == property)
    {
        return;
    }
    let text = file.text(node).trim();
    element.style.push(m::StyleDeclaration {
        important: None,
        property,
        value: needs_build(text),
        when: None,
        provenance: None,
        cascade: None,
        font_size_evidence: None,
        from: m::StyleSource {
            syntax: m::StyleSyntax::Stylesheet,
            text: text.to_owned(),
            location: file.loc(node),
        },
    });
}
