//! Elements whose boxes HTML arranges in a way no CSS property says: `<fieldset>` with its
//! `<legend>` on the border (HTML §15.3.13), a closed `<details>` (§15.5.4) and an image
//! without a picture (§15.4.2).

use super::{
    element_style::compute_element_style,
    model_text::literal_expr,
    output::BoxNode,
    style_values::{keyword, non_percent_style_length_px},
    table::BoxArea,
    text_style::{specified_font_size_of, use_border_widths},
    zoom::{apply_element_zoom, unzoomed_used_length},
};
use crate::style::{ComputedStyle, LayoutEnvironment};
use dui_core::source_model as sm;
use std::collections::{BTreeMap, BTreeSet};

/// The id of the box that holds everything in a fieldset but its legend.
pub fn fieldset_content_id(fieldset: &str) -> String {
    format!("{fieldset}/fieldset-content")
}

/// The element as its boxes are built, when that differs from the document.
pub(super) fn rearranged(
    element: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> Option<sm::Element> {
    match element.tag.as_str() {
        "fieldset" => fieldset(element, inherited, env),
        "details" => closed_details(element),
        _ => None,
    }
}

/// The id of the picture of a broken image that stands before the alternative text.
pub fn broken_image_id(image: &str) -> String {
    format!("{image}/broken-image")
}

/// The side of the picture of a broken image in CSS pixels.
const BROKEN_IMAGE_SIDE: f64 = 16.0;

/// The model as its boxes are built, where an element takes something from the rest of the
/// document or stands in a line: images without a picture are their words, and sliders know
/// whether they have suggestions. Nothing when a component has no such element.
pub(super) fn arranged_model(model: &sm::SourceModel, component: &str) -> Option<sm::SourceModel> {
    let place = model
        .components
        .iter()
        .position(|own| own.id == component)?;
    let mut lists = BTreeSet::new();
    suggestion_lists(&model.components[place].root, &mut lists);
    fn any(node: &sm::Node, lists: &BTreeSet<String>) -> bool {
        matches!(node, sm::Node::Element(element) if arranged(element, lists).is_some())
            || node.children().into_iter().any(|child| any(child, lists))
    }
    fn change(node: &mut sm::Node, lists: &BTreeSet<String>) {
        if let sm::Node::Element(element) = node
            && let Some(shown) = arranged(element, lists)
        {
            *element = shown;
            return;
        }
        for child in node.children_mut() {
            change(child, lists);
        }
    }
    if !any(&model.components[place].root, &lists) {
        return None;
    }
    let mut shown = model.clone();
    change(&mut shown.components[place].root, &lists);
    Some(shown)
}

/// The ids of the lists of suggestions.
fn suggestion_lists(node: &sm::Node, lists: &mut BTreeSet<String>) {
    if let sm::Node::Element(element) = node
        && element.tag == "datalist"
    {
        lists.extend(crate::controls::attribute(element, "id"));
    }
    for child in node.children() {
        suggestion_lists(child, lists);
    }
}

fn arranged(element: &sm::Element, lists: &BTreeSet<String>) -> Option<sm::Element> {
    let kind = (element.tag == "input")
        .then(|| crate::controls::attribute(element, "type"))
        .flatten()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match (element.tag.as_str(), kind.as_str()) {
        ("img", _) | ("input", "image") => image_without_picture(element),
        ("input", "range") => {
            let list = crate::controls::attribute(element, "list")?;
            lists.contains(&list).then(|| {
                let mut slider = element.clone();
                slider.props.insert(
                    super::controls::SUGGESTIONS_PROP.to_owned(),
                    sm::Expr::Literal { value: true.into() },
                );
                slider
            })
        }
        ("input", "checkbox" | "radio")
            if declared(element, sm::StyleProperty::Appearance) != Some("none") =>
        {
            unframed(element)
        }
        ("textarea", _) if declared(element, sm::StyleProperty::FieldSizing) == Some("content") => {
            text_area_of_its_text(element)
        }
        _ => None,
    }
}

/// The id of the text that gives a text area its size. The control draws the text itself.
pub fn control_text_id(control: &str) -> String {
    format!("{control}/control-text")
}

/// CSS UI 4 §4.4 `field-sizing: content`: a text area is as large as its text, its
/// placeholder when it is empty, and never less than one line and its text cursor.
fn text_area_of_its_text(element: &sm::Element) -> Option<sm::Element> {
    fn words(node: &sm::Node) -> Option<String> {
        let sm::Node::Text(text) = node else {
            return None;
        };
        text.parts.iter().map(literal_expr).collect()
    }
    let sample = element.style.first()?.clone();
    let written: Option<String> = element.children.iter().map(words).collect();
    let mut text = match crate::controls::attribute(element, "data-dui-control-value")
        .or_else(|| crate::controls::attribute(element, "value"))
    {
        Some(value) => value,
        None => written?,
    };
    if text.is_empty() {
        text = crate::controls::attribute(element, "placeholder").unwrap_or_default();
    }
    let empty = text.is_empty();
    if empty || text.ends_with('\n') {
        // The text cursor stands on a line of its own.
        text.push('\n');
    }
    let mut shown = element.clone();
    shown.tag = "div".to_owned();
    shown.role = None;
    let mut with = |property, value| {
        shown.style.push(sm::StyleDeclaration {
            property,
            value,
            when: None,
            ..sample.clone()
        });
    };
    let says = |property| element.style.iter().any(|own| own.property == property);
    if !says(sm::StyleProperty::Display) {
        let value = "inline-block".to_owned();
        with(
            sm::StyleProperty::Display,
            sm::StyleValue::Keyword { value },
        );
    }
    if empty
        && !says(sm::StyleProperty::MinWidth)
        && declared(element, sm::StyleProperty::BoxSizing) != Some("border-box")
    {
        let cursor = sm::StyleValue::Length {
            value: 1.0,
            unit: sm::LengthUnit::Px,
        };
        with(sm::StyleProperty::MinWidth, cursor);
    }
    shown.children = vec![sm::Node::Text(sm::Text {
        id: control_text_id(&element.id),
        parts: vec![sm::Expr::Literal { value: text.into() }],
        location: element.location.clone(),
    })];
    Some(shown)
}

/// A native check box or radio button has no border and no padding, whatever a page says.
fn unframed(element: &sm::Element) -> Option<sm::Element> {
    let frame = |property: sm::StyleProperty| {
        matches!(
            property,
            sm::StyleProperty::BorderWidth
                | sm::StyleProperty::BorderTopWidth
                | sm::StyleProperty::BorderRightWidth
                | sm::StyleProperty::BorderBottomWidth
                | sm::StyleProperty::BorderLeftWidth
                | sm::StyleProperty::BorderStyle
                | sm::StyleProperty::BorderTopStyle
                | sm::StyleProperty::BorderRightStyle
                | sm::StyleProperty::BorderBottomStyle
                | sm::StyleProperty::BorderLeftStyle
                | sm::StyleProperty::PaddingTop
                | sm::StyleProperty::PaddingBottom
                | sm::StyleProperty::PaddingStart
                | sm::StyleProperty::PaddingEnd
        )
    };
    let mut own = element.clone();
    own.style.retain(|declaration| !frame(declaration.property));
    (own.style.len() < element.style.len()).then_some(own)
}

/// HTML §15.4.2: an image without a picture is an element with its alternative text. Chrome
/// puts a small picture before the text, and keeps a box of a given size for an image that
/// says nothing about itself.
fn image_without_picture(element: &sm::Element) -> Option<sm::Element> {
    let button = element.tag == "input";
    let address = element.props.contains_key("src") || element.props.contains_key("srcSet");
    // Set for a page that names no picture, or one that is not there.
    crate::controls::attribute(element, "imageBroken")?;
    if !element.children.is_empty() {
        return None;
    }
    let sample = element.style.first()?.clone();
    let with = |property, value: sm::StyleValue| sm::StyleDeclaration {
        property,
        value,
        when: None,
        ..sample.clone()
    };
    let word = |text: &str| sm::StyleValue::Keyword {
        value: text.to_owned(),
    };
    let sized = |property, name: &str| {
        element.props.contains_key(name)
            || element.style.iter().any(|declaration| {
                declaration.property == property
                    && !matches!(&declaration.value, sm::StyleValue::Keyword { value } if value == "auto")
            })
    };
    let sized =
        sized(sm::StyleProperty::Width, "width") && sized(sm::StyleProperty::Height, "height");
    let words = crate::controls::attribute(element, "alt").or_else(|| {
        button.then(|| {
            crate::controls::attribute(element, "value").unwrap_or_else(|| "Submit".to_owned())
        })
    });
    let silent = words.as_ref().is_none_or(String::is_empty);
    if silent && sized && address {
        return None;
    }
    let mut shown = element.clone();
    shown.tag = "span".to_owned();
    shown.role = None;
    let display = declared(element, sm::StyleProperty::Display).unwrap_or("inline");
    if !button && display != "inline" {
        for property in [sm::StyleProperty::OverflowX, sm::StyleProperty::OverflowY] {
            shown.style.push(with(property, word("hidden")));
        }
    }
    let words = match words {
        Some(words) if words.is_empty() => {
            // Nothing to see, and still a box in the line: the spaces around it both stay.
            if display == "inline" {
                shown
                    .style
                    .push(with(sm::StyleProperty::Display, word("inline-block")));
            }
            return Some(shown);
        }
        None if !address => return Some(shown),
        words => words,
    };
    let mut icon = element.clone();
    icon.id = broken_image_id(&element.id);
    icon.tag = "img".to_owned();
    icon.props = BTreeMap::from([(
        "imageBroken".to_owned(),
        sm::Expr::Literal { value: true.into() },
    )]);
    icon.style = [sm::StyleProperty::Width, sm::StyleProperty::Height]
        .map(|property| {
            let side = sm::StyleValue::Length {
                value: BROKEN_IMAGE_SIDE,
                unit: sm::LengthUnit::Px,
            };
            with(property, side)
        })
        .to_vec();
    if words.is_some() {
        icon.style
            .push(with(sm::StyleProperty::VerticalAlign, word("text-top")));
    } else if display != "inline" {
        icon.style
            .push(with(sm::StyleProperty::Display, word("block")));
    }
    shown.children.push(sm::Node::Element(icon));
    if let Some(words) = words {
        shown.children.push(sm::Node::Text(sm::Text {
            id: format!("{}/alternative-text", element.id),
            parts: vec![sm::Expr::Literal {
                value: words.into(),
            }],
            location: element.location.clone(),
        }));
    }
    Some(shown)
}

/// A closed `<details>` shows its summary alone. A style sheet hides its other elements; it
/// has no way to hide text.
fn closed_details(element: &sm::Element) -> Option<sm::Element> {
    let open = element.props.contains_key("open")
        && crate::controls::attribute(element, "open").is_none_or(|value| value != "false");
    let text = |child: &sm::Node| matches!(child, sm::Node::Text(_));
    if open || !element.children.iter().any(text) {
        return None;
    }
    let mut closed = element.clone();
    closed.children.retain(|child| !text(child));
    Some(closed)
}

fn declared(element: &sm::Element, property: sm::StyleProperty) -> Option<&str> {
    element
        .style
        .iter()
        .rev()
        .find(|declaration| declaration.property == property)
        .and_then(|declaration| match &declaration.value {
            sm::StyleValue::Keyword { value } => Some(value.as_str()),
            _ => None,
        })
}

/// Whether the element can be the legend on the border: a child in the flow.
fn stands_on_border(element: &sm::Element) -> bool {
    element.tag == "legend"
        && declared(element, sm::StyleProperty::Float).is_none_or(|side| side == "none")
        && !matches!(
            declared(element, sm::StyleProperty::Position),
            Some("absolute" | "fixed")
        )
        && declared(element, sm::StyleProperty::Display) != Some("none")
}

/// The properties of a fieldset that lay out its content, which is a box of its own.
const CONTENT_PROPERTIES: [sm::StyleProperty; 20] = [
    sm::StyleProperty::Display,
    sm::StyleProperty::Direction,
    sm::StyleProperty::Wrap,
    sm::StyleProperty::AlignItems,
    sm::StyleProperty::AlignContent,
    sm::StyleProperty::JustifyItems,
    sm::StyleProperty::JustifyContent,
    sm::StyleProperty::Gap,
    sm::StyleProperty::RowGap,
    sm::StyleProperty::ColumnGap,
    sm::StyleProperty::ColumnCount,
    sm::StyleProperty::ColumnWidth,
    sm::StyleProperty::GridColumnMinimum,
    sm::StyleProperty::GridTemplateColumns,
    sm::StyleProperty::GridTemplateRows,
    sm::StyleProperty::GridTemplateAreas,
    sm::StyleProperty::GridAutoFlow,
    sm::StyleProperty::GridAutoColumns,
    sm::StyleProperty::GridAutoRows,
    sm::StyleProperty::TextAlign,
];

/// The margins of a legend that take the free room beside it: the obsolete `align` attribute
/// places the legend itself.
fn legend_auto_margins(legend: &sm::Element, right_to_left: bool) -> &'static [sm::StyleProperty] {
    let align = crate::controls::attribute(legend, "align").unwrap_or_default();
    match (align.to_ascii_lowercase().as_str(), right_to_left) {
        ("center", _) => &[sm::StyleProperty::MarginStart, sm::StyleProperty::MarginEnd],
        ("right", false) | ("left", true) => &[sm::StyleProperty::MarginStart],
        _ => &[],
    }
}

/// The box under the legend of a fieldset, which holds its other children.
fn fieldset_content(
    fieldset: &sm::Element,
    legend: &sm::Element,
    style: Vec<sm::StyleDeclaration>,
    children: Vec<sm::Node>,
) -> sm::Element {
    let mut content = legend.clone();
    content.id = fieldset_content_id(&fieldset.id);
    content.tag = "div".to_owned();
    content.role = None;
    content.props.clear();
    content.unresolved_style.clear();
    content.unmodeled_style.clear();
    content.marker = None;
    content.generated_text = None;
    content.generated_boxes = None;
    content.style = style;
    content.children = children;
    content
}

/// HTML §15.3.13: the legend takes the place of the top border and the rest is a box under
/// it, inside the padding of the fieldset.
fn fieldset(
    element: &sm::Element,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
) -> Option<sm::Element> {
    let place = element
        .children
        .iter()
        .position(|child| matches!(child, sm::Node::Element(child) if stands_on_border(child)))?;
    let mut style = compute_element_style(element, inherited, env);
    let own = apply_element_zoom(&mut style, env);
    use_border_widths(&mut style, own);
    let font_size = specified_font_size_of(&style, own, own.root_font_size);
    let used = |property| {
        non_percent_style_length_px(style.values.get(&property), own, font_size).unwrap_or(0.0)
    };
    let padding = used(sm::StyleProperty::PaddingTop);
    let above = used(sm::StyleProperty::BorderTopWidth) + padding;
    let mut children = element.children.clone();
    let sm::Node::Element(mut legend) = children.remove(place) else {
        return None;
    };
    let sample = legend.style.first().or(element.style.first())?.clone();
    let with = |property, value: sm::StyleValue| sm::StyleDeclaration {
        property,
        value,
        when: None,
        ..sample.clone()
    };
    let word = |text: &str| sm::StyleValue::Keyword {
        value: text.to_owned(),
    };
    let pixels = |value: f64| sm::StyleValue::Length {
        value: unzoomed_used_length(value, own.zoom),
        unit: sm::LengthUnit::Px,
    };
    let wide = |value: &sm::StyleValue| !matches!(value, sm::StyleValue::Keyword { value } if value == "auto");
    let sized = legend.style.iter().any(|declaration| {
        declaration.property == sm::StyleProperty::Width && wide(&declaration.value)
    });
    if !sized {
        legend
            .style
            .push(with(sm::StyleProperty::Width, word("fit")));
    }
    legend
        .style
        .push(with(sm::StyleProperty::Display, word("block")));
    legend
        .style
        .push(with(sm::StyleProperty::MarginTop, pixels(-above)));
    legend
        .style
        .push(with(sm::StyleProperty::MarginBottom, pixels(padding)));
    let right_to_left = keyword(&style.values, sm::StyleProperty::WritingDirection) == Some("rtl");
    for property in legend_auto_margins(&legend, right_to_left) {
        legend.style.push(with(*property, word("auto")));
    }

    let (mut content_style, frame_style): (Vec<_>, Vec<_>) = element
        .style
        .iter()
        .cloned()
        .partition(|declaration| CONTENT_PROPERTIES.contains(&declaration.property));
    let mut frame = element.clone();
    frame.style = frame_style;
    let display = declared(element, sm::StyleProperty::Display).unwrap_or("block");
    let outside = if display.starts_with("inline") {
        "inline-block"
    } else {
        "block"
    };
    frame
        .style
        .push(with(sm::StyleProperty::Display, word(outside)));
    let inside = match display {
        "inline-flex" => "flex",
        "inline-grid" => "grid",
        "flex" | "grid" => display,
        _ => "flow-root",
    };
    content_style.push(with(sm::StyleProperty::Display, word(inside)));
    let content = fieldset_content(element, &legend, content_style, children);
    frame.children = vec![sm::Node::Element(legend), sm::Node::Element(content)];
    Some(frame)
}

/// Where the border and the background of a fieldset are: from the middle of its legend, or
/// from the top when the border is thicker than the legend.
pub(super) fn place_borders(node: &mut BoxNode) {
    if node.tag.as_deref() == Some("fieldset")
        && let [legend, content, ..] = node.children.as_slice()
        && legend.tag.as_deref() == Some("legend")
        && content.id == fieldset_content_id(&node.id)
    {
        let down = ((legend.height - node.border.top) / 2.0).max(0.0);
        node.decoration_area = Some(BoxArea {
            x: 0.0,
            y: down,
            width: node.width,
            height: (node.height - down).max(0.0),
        });
    }
    for child in &mut node.children {
        place_borders(child);
    }
}
