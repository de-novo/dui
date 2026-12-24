//! Expands the documents inside the frames of an expanded page. A frame's document is a page
//! of its own: it inherits nothing, and its viewport is the content box of the frame.

use crate::motion::probe::Marks;
use crate::options::{ExpandError, ExpandOptions, InputValues, Viewport, error};
use dui_core::source_model as sm;

/// The size of a frame without one of its own (CSS 2.2 §10.3.2).
const DEFAULT: (f64, f64) = (300.0, 150.0);

pub(crate) fn expand_documents(
    node: &mut sm::Node,
    options: &ExpandOptions,
) -> Result<(), ExpandError> {
    if let sm::Node::Element(element) = node {
        let size = content_size(&element.style);
        if let Some(document) = &mut element.embedded_document {
            **document = expanded(document, size, options)?;
        }
    }
    for child in node.children_mut() {
        expand_documents(child, options)?;
    }
    Ok(())
}

fn expanded(
    document: &sm::SourceModel,
    size: Option<(f64, f64)>,
    page: &ExpandOptions,
) -> Result<sm::SourceModel, ExpandError> {
    let page_of = |component: &&sm::Component| matches!(&component.root, sm::Node::Element(root) if root.tag == "html");
    let component = (document.components.iter().find(page_of))
        .ok_or_else(|| error("the document inside a frame has no page".to_owned()))?;
    let options = ExpandOptions {
        component: component.id.clone(),
        values: InputValues {
            environment: page.values.environment.clone(),
            ..InputValues::default()
        },
        // Without a size that is known here, what follows from the viewport stays unresolved.
        viewport: page.viewport.zip(size).map(|(viewport, size)| Viewport {
            width: size.0,
            height: Some(size.1),
            color_scheme: None,
            ..viewport
        }),
        root_font_size: None,
        settled_execution: false,
        proven_container_inline_sizes: Default::default(),
    };
    let inside = crate::expansion::expand_model_inner(document, &options, false, &Marks::default());
    Ok(inside?.model)
}

/// The content box of a frame whose lengths are all in px.
fn content_size(style: &[sm::StyleDeclaration]) -> Option<(f64, f64)> {
    use sm::StyleProperty as P;
    let last = |property| style.iter().rfind(|entry| entry.property == property);
    let length = |property, or: f64| match last(property).map(|entry| &entry.value) {
        None => Some(or),
        Some(sm::StyleValue::Keyword { value }) if value == "auto" => Some(or),
        Some(sm::StyleValue::Length { value, unit }) => {
            (*unit == sm::LengthUnit::Px).then_some(*value)
        }
        Some(_) => None,
    };
    let border_box = matches!(last(P::BoxSizing).map(|entry| &entry.value),
        Some(sm::StyleValue::Keyword { value }) if value == "border-box");
    let inside = |size, or: f64, around: [P; 4]| {
        let full = length(size, or)?;
        if !border_box || last(size).is_none() {
            return Some(full);
        }
        let sides: Option<Vec<f64>> = around.into_iter().map(|side| length(side, 0.0)).collect();
        Some((full - sides?.iter().sum::<f64>()).max(0.0))
    };
    Some((
        inside(
            P::Width,
            DEFAULT.0,
            [
                P::BorderLeftWidth,
                P::BorderRightWidth,
                P::PaddingStart,
                P::PaddingEnd,
            ],
        )?,
        inside(
            P::Height,
            DEFAULT.1,
            [
                P::BorderTopWidth,
                P::BorderBottomWidth,
                P::PaddingTop,
                P::PaddingBottom,
            ],
        )?,
    ))
}

#[cfg(test)]
mod tests {
    use super::content_size;
    use dui_core::source_model::StyleDeclaration;
    use serde_json::json;

    fn style(entries: &[(&str, serde_json::Value)]) -> Vec<StyleDeclaration> {
        let location = json!({"file":"a.html","line":1,"column":1,"start":0,"end":1});
        let entry = |(property, value): &(&str, serde_json::Value)| {
            serde_json::from_value(json!({
                "property": property,
                "value": value,
                "from": {"syntax": "inline", "text": "test", "location": location},
            }))
            .expect("declaration")
        };
        entries.iter().map(entry).collect()
    }

    #[test]
    fn the_viewport_is_the_content_box_of_the_frame() {
        let px = |value: f64| json!({"kind": "length", "value": value, "unit": "px"});
        assert_eq!(content_size(&[]), Some((300.0, 150.0)));
        let mut frame = vec![
            ("width", px(200.0)),
            ("borderLeftWidth", px(2.0)),
            ("paddingEnd", px(8.0)),
        ];
        assert_eq!(content_size(&style(&frame)), Some((200.0, 150.0)));
        frame.push((
            "boxSizing",
            json!({"kind": "keyword", "value": "border-box"}),
        ));
        assert_eq!(content_size(&style(&frame)), Some((190.0, 150.0)));
        let half = json!({"kind": "length", "value": 50.0, "unit": "percent"});
        assert_eq!(content_size(&style(&[("width", half)])), None);
    }
}
