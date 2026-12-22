//! Axis gap declarations renamed to the gap longhand they set.

use dui_core::source_model as sm;

fn axis_gap_longhand(text: &str) -> Option<sm::StyleProperty> {
    let (property, _) = text.split_once(':')?;
    match property.trim().to_ascii_lowercase().as_str() {
        "row-gap" | "grid-row-gap" => Some(sm::StyleProperty::RowGap),
        "column-gap" | "grid-column-gap" => Some(sm::StyleProperty::ColumnGap),
        _ => None,
    }
}

pub(super) fn canonicalize_axis_gap_declarations(node: &mut sm::Node) {
    if let sm::Node::Element(element) = node {
        let mut index = 0;
        while index < element.style.len() {
            let axis = if element.style[index].property == sm::StyleProperty::Gap
                && element.style[index].from.syntax == sm::StyleSyntax::Stylesheet
            {
                axis_gap_longhand(&element.style[index].from.text)
            } else {
                None
            };
            if let Some(axis) = axis {
                if element
                    .style
                    .iter()
                    .enumerate()
                    .any(|(other, declaration)| other != index && declaration.property == axis)
                {
                    element.style.remove(index);
                    continue;
                }
                element.style[index].property = axis;
            }
            index += 1;
        }
    }
    for child in node.children_mut() {
        canonicalize_axis_gap_declarations(child);
    }
}
