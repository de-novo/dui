//! Keyframe sizes that only layout knows, such as `auto`.
//!
//! A sampler has no layout. Whoever has one lays out the screen of [`with_size`] for each of
//! [`layout_sizes`] and puts the result back with [`settle`]; the size then blends as a length.

use crate::source_model::{
    LengthUnit, Node, SourceModel, StyleDeclaration, StyleProperty, StyleValue,
};

/// A size in some keyframe of a node that layout decides.
#[derive(Clone, Debug, PartialEq)]
pub struct LayoutSize {
    pub node: String,
    pub property: StyleProperty,
    pub value: StyleValue,
}

/// The sizes the animations of the model need from layout.
pub fn layout_sizes(model: &SourceModel) -> Vec<LayoutSize> {
    let mut sizes: Vec<LayoutSize> = Vec::new();
    for animation in &model.animations {
        for track in animation.tracks.iter().filter(|track| track.layout_sizes) {
            for value in track.keyframes.iter().filter_map(|k| k.value.as_ref()) {
                let size = LayoutSize {
                    node: animation.target.clone(),
                    property: track.property,
                    value: value.clone(),
                };
                if is_from_layout(value) && !sizes.contains(&size) {
                    sizes.push(size);
                }
            }
        }
    }
    sizes
}

/// Whether the value names a size instead of giving it.
pub fn is_from_layout(value: &StyleValue) -> bool {
    matches!(value, StyleValue::Keyword { value } if value != "none")
}

/// The still screen in which the node has the size.
pub fn with_size(model: &SourceModel, size: &LayoutSize) -> SourceModel {
    let mut model = model.clone();
    for component in &mut model.components {
        set(&mut component.root, size);
    }
    model
}

fn set(node: &mut Node, size: &LayoutSize) {
    if let Node::Element(element) = node
        && element.id == size.node
    {
        let from = (element.style.iter())
            .find(|declaration| declaration.property == size.property)
            .or(element.style.first())
            .map(|declaration| declaration.from.clone());
        element
            .style
            .retain(|declaration| declaration.property != size.property);
        element.style.extend(from.map(|from| StyleDeclaration {
            property: size.property,
            value: size.value.clone(),
            important: None,
            when: None,
            provenance: None,
            cascade: None,
            font_size_evidence: None,
            from,
        }));
        return;
    }
    for child in node.children_mut() {
        set(child, size);
    }
}

/// Puts the laid-out length in place of the size.
pub fn settle(model: &mut SourceModel, size: &LayoutSize, px: f64) {
    let settled = StyleValue::Length {
        value: px,
        unit: LengthUnit::Px,
    };
    let animations = model.animations.iter_mut();
    for animation in animations.filter(|animation| animation.target == size.node) {
        let tracks = animation.tracks.iter_mut();
        for track in tracks.filter(|track| track.layout_sizes && track.property == size.property) {
            for keyframe in &mut track.keyframes {
                if keyframe.value.as_ref() == Some(&size.value) {
                    keyframe.value = Some(settled.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_size_that_is_not_given_comes_from_layout() {
        let keyword = |value: &str| StyleValue::Keyword {
            value: value.into(),
        };
        assert!(is_from_layout(&keyword("auto")));
        assert!(is_from_layout(&keyword("min-content")));
        assert!(!is_from_layout(&keyword("none")));
        assert!(!is_from_layout(&StyleValue::Length {
            value: 4.0,
            unit: LengthUnit::Px
        }));
    }
}
