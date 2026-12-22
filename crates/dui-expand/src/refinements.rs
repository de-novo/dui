//! Counts and removes the refinements an expansion made obsolete.

use dui_core::source_model as sm;

fn count_style_value_refinements(value: &sm::StyleValue) -> u64 {
    match value {
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => 0,
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_ref()
            .map_or(0, |resolved| count_style_value_refinements(resolved)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_ref()
            .map_or(0, |value| 1 + count_style_value_refinements(value)),
    }
}

/// Remove best-effort refinements from one style value. The unresolved envelope and its
/// source text/reason stay intact; only the value a renderer might mistake for a fact is
/// elided.
fn strip_style_value_refinements(value: &mut sm::StyleValue) -> u64 {
    match value {
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::LengthExpression { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::GridAreas { .. }
        | sm::StyleValue::GridLine { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. }
        | sm::StyleValue::Filters { .. }
        | sm::StyleValue::Image { .. }
        | sm::StyleValue::ClipShape { .. }
        | sm::StyleValue::ScrollbarColor { .. }
        | sm::StyleValue::FontFeatures { .. }
        | sm::StyleValue::FontVariationAxes { .. }
        | sm::StyleValue::DashPattern { .. }
        | sm::StyleValue::NineSlice { .. }
        | sm::StyleValue::ImageSlice { .. }
        | sm::StyleValue::Reflection { .. }
        | sm::StyleValue::TextShadows { .. }
        | sm::StyleValue::BorderSpacing { .. }
        | sm::StyleValue::Position { .. } => 0,
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_mut()
            .map_or(0, |resolved| strip_style_value_refinements(resolved)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .take()
            .map_or(0, |value| 1 + count_style_value_refinements(&value)),
    }
}

fn strip_declaration_refinements(declarations: &mut [sm::StyleDeclaration]) -> u64 {
    declarations
        .iter_mut()
        .map(|declaration| strip_style_value_refinements(&mut declaration.value))
        .sum()
}

fn strip_node_refinements(node: &mut sm::Node) -> u64 {
    let mut removed = 0;
    match node {
        sm::Node::Fragment(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Element(node) => {
            removed += strip_declaration_refinements(&mut node.style);
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Layer(node) => {
            removed += strip_declaration_refinements(&mut node.style);
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Instance(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Text(_) => {}
        sm::Node::Branch(node) => {
            for arm in &mut node.arms {
                for child in &mut arm.children {
                    removed += strip_node_refinements(child);
                }
            }
        }
        sm::Node::List(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Outlet(_) => {}
        sm::Node::RenderFunction(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Invoke(_) => {}
        sm::Node::CreateElement(node) => {
            for child in &mut node.children {
                removed += strip_node_refinements(child);
            }
        }
        sm::Node::Placeholder(_) => {}
    }
    removed
}

/// Apply the renderer drawability policy to every style value carried by the expanded
/// artifact. Resolved values remain available. Unresolved values remain unresolved, but
/// never carry their best-effort refinement into a renderer.
pub(crate) fn strip_model_refinements(model: &mut sm::SourceModel) -> u64 {
    let mut removed = 0;
    for component in &mut model.components {
        removed += strip_node_refinements(&mut component.root);
    }
    if let Some(document_style) = &mut model.document_style {
        for declarations in document_style.display_classes.values_mut() {
            for class in declarations {
                removed += strip_style_value_refinements(&mut class.declaration.value);
            }
        }
        if let Some(root) = &mut document_style.root {
            removed += strip_declaration_refinements(&mut root.style);
        }
        if let Some(body) = &mut document_style.body {
            removed += strip_declaration_refinements(&mut body.style);
        }
    }
    for motion in &mut model.motion {
        removed += strip_style_value_refinements(&mut motion.from);
        removed += strip_style_value_refinements(&mut motion.to);
        if let Some(sm::ReducedMotion::Replacement { value }) = &mut motion.reduced_motion {
            removed += strip_style_value_refinements(value);
        }
    }
    for token in &mut model.tokens {
        removed += strip_style_value_refinements(&mut token.value);
        for value in token.modes.values_mut() {
            removed += strip_style_value_refinements(value);
        }
    }
    removed
}
