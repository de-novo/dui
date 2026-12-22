//! The proven content width of a container.

use super::establishment::{
    display_has_inner_type, display_preserves_fixed_width_child, query_length_px,
};
use super::layout_evidence::{
    container_compile_animation_uncertain, container_scrollbar_may_consume_inline_space,
    container_unmodeled_animation_layout_uncertain, container_unmodeled_layout_uncertain,
};
use super::size::{container_horizontal_side_decision, container_side_decision};
use crate::cascade::animation_override::css_animation_may_override;
use crate::cascade::element_tree::ElementTree;
use crate::cascade::evidence::Decision;
use crate::options::Viewport;
use dui_core::source_model as sm;

/// Prove the content-box inline size of a query container whose writing mode is horizontal.
/// Returns `None` whenever any participating fact is unproven. Width may clamp through
/// min/max-width, padding and border subtract under border-box sizing, and flex/grid item
/// shrink makes a fixed width only a maximum rather than the final size.
pub(super) fn proven_container_content_width(
    table: &sm::BuiltCssCascade,
    tree: &ElementTree,
    container: usize,
    root_font_size: Option<f64>,
    viewport: Option<Viewport>,
    color_scheme: Option<sm::ColorScheme>,
) -> Option<f64> {
    let record = tree.element(container);
    if record.inline_style_possible
        || record.attrs_open
        || container_compile_animation_uncertain(table, tree, container, viewport, color_scheme)
        || container_unmodeled_animation_layout_uncertain(
            table,
            tree,
            container,
            viewport,
            color_scheme,
        )
        || container_unmodeled_layout_uncertain(table, tree, container, viewport, color_scheme)
    {
        return None;
    }
    let length_of = |decision: Decision, none_is_absent: bool| -> Option<Option<f64>> {
        // Outer None: unproven. Inner None: no declaration applies (zero or absent).
        match decision {
            Decision::Absent => Some(None),
            Decision::Winner {
                value: sm::StyleValue::Length { value, unit },
                ..
            } => query_length_px(&sm::Length { value, unit }, root_font_size, viewport).map(Some),
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } if none_is_absent && value == "none" => Some(None),
            _ => None,
        }
    };
    let width = match container_horizontal_side_decision(
        table,
        tree,
        container,
        "width",
        viewport,
        color_scheme,
    ) {
        Decision::Winner {
            value: sm::StyleValue::Length { value, unit },
            ..
        } => query_length_px(&sm::Length { value, unit }, root_font_size, viewport)?,
        _ => return None,
    };
    if container_scrollbar_may_consume_inline_space(table, tree, container, viewport, color_scheme)
    {
        return None;
    }
    // A fixed width is only the final inline size when the box exists and nothing can
    // squeeze it. `display: contents` ancestors do not generate a protecting box, so the
    // first generated ancestor decides whether the container is a flex/grid item; every
    // ancestor still has to be checked for a proven non-`none` display.
    let mut formatting_display = None;
    let mut current = tree.element(container).parent;
    while let Some(index) = current {
        let record = tree.element(index);
        if record.inline_style_possible
            || record.attrs_open
            || css_animation_may_override(
                table,
                tree,
                index,
                viewport,
                color_scheme,
                false,
                "display",
            )
        {
            return None;
        }
        match container_side_decision(table, tree, index, "display", viewport, color_scheme) {
            Decision::Winner {
                value: sm::StyleValue::Keyword { value },
                ..
            } => {
                let value = value.to_ascii_lowercase();
                if value == "none" {
                    return None;
                }
                if formatting_display.is_none() && value != "contents" {
                    formatting_display = Some(value);
                }
            }
            // The initial display is inline. An inline context does not squeeze a block
            // child with a definite width, but ancestors above it still need the `none`
            // scan.
            Decision::Absent => {}
            _ => return None,
        }
        current = record.parent;
    }
    if let Some(display) = formatting_display {
        if display_has_inner_type(&display, "flex") || display_has_inner_type(&display, "grid") {
            match container_horizontal_side_decision(
                table,
                tree,
                container,
                "min-width",
                viewport,
                color_scheme,
            ) {
                Decision::Winner {
                    value: sm::StyleValue::Length { .. },
                    ..
                } => {}
                _ => return None,
            }
            let shrink = container_horizontal_side_decision(
                table,
                tree,
                container,
                "flex-shrink",
                viewport,
                color_scheme,
            );
            match shrink {
                Decision::Winner {
                    value: sm::StyleValue::Number { value: 0.0 },
                    ..
                } => {}
                Decision::Winner {
                    value: sm::StyleValue::Keyword { value },
                    ..
                } if value == "0" => {}
                _ => return None,
            }
            if display_has_inner_type(&display, "flex") {
                // Positive growth can enlarge the preferred size, while a non-auto
                // basis replaces it as the item's preferred main-axis size (Flexbox
                // §7.2.3). Direction and writing-mode proof live in the layout bridge,
                // so the compile-time subset stays conservative here.
                for property in ["flex-grow", "flex-basis"] {
                    match container_horizontal_side_decision(
                        table,
                        tree,
                        container,
                        property,
                        viewport,
                        color_scheme,
                    ) {
                        Decision::Absent => {}
                        Decision::Winner {
                            value: sm::StyleValue::Number { value },
                            ..
                        } if property == "flex-grow" && value == 0.0 => {}
                        Decision::Winner {
                            value: sm::StyleValue::Keyword { value },
                            ..
                        } if (property == "flex-grow" && value == "0")
                            || (property == "flex-basis" && value == "auto") => {}
                        _ => return None,
                    }
                }
            }
        } else if !display_preserves_fixed_width_child(&display) {
            return None;
        }
    }
    let mut width = width;
    let mut minimum = None;
    let mut maximum = None;
    for (property, is_min) in [("min-width", true), ("max-width", false)] {
        match container_horizontal_side_decision(
            table,
            tree,
            container,
            property,
            viewport,
            color_scheme,
        ) {
            Decision::Absent => {}
            decision => {
                let limit = length_of(decision, !is_min)?;
                if is_min {
                    minimum = limit;
                } else {
                    maximum = limit;
                }
            }
        }
    }
    if let Some(maximum) = maximum {
        width = width.min(maximum);
    }
    if let Some(minimum) = minimum {
        width = width.max(minimum);
    }
    let sizing = container_horizontal_side_decision(
        table,
        tree,
        container,
        "box-sizing",
        viewport,
        color_scheme,
    );
    let border_box = match sizing {
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if matches!(value.as_str(), "border-box") => true,
        Decision::Winner {
            value: sm::StyleValue::Keyword { value },
            ..
        } if value == "content-box" => false,
        Decision::Absent => false,
        _ => return None,
    };
    let mut content = width;
    if border_box {
        for property in [
            "padding-left",
            "padding-right",
            "border-left-width",
            "border-right-width",
        ] {
            // Border widths collapse to zero when the matching style is none or hidden.
            let deduction = if matches!(property, "border-left-width" | "border-right-width") {
                let style_property = property.replace("-width", "-style");
                match container_horizontal_side_decision(
                    table,
                    tree,
                    container,
                    &style_property,
                    viewport,
                    color_scheme,
                ) {
                    Decision::Absent => Some(0.0),
                    Decision::Winner {
                        value: sm::StyleValue::Keyword { value },
                        ..
                    } if matches!(value.as_str(), "none" | "hidden") => Some(0.0),
                    Decision::Winner {
                        value: sm::StyleValue::Keyword { value },
                        ..
                    } if matches!(
                        value.as_str(),
                        "dotted"
                            | "dashed"
                            | "solid"
                            | "double"
                            | "groove"
                            | "ridge"
                            | "inset"
                            | "outset"
                    ) =>
                    {
                        match container_horizontal_side_decision(
                            table,
                            tree,
                            container,
                            property,
                            viewport,
                            color_scheme,
                        ) {
                            Decision::Absent => Some(3.0),
                            Decision::Winner {
                                value: sm::StyleValue::Length { value, unit },
                                ..
                            } => query_length_px(
                                &sm::Length { value, unit },
                                root_font_size,
                                viewport,
                            ),
                            Decision::Winner {
                                value: sm::StyleValue::Keyword { value },
                                ..
                            } => dui_css::value::border_width_keyword_px(&value),
                            _ => None,
                        }
                    }
                    Decision::Winner { .. } | Decision::Unresolved { .. } => None,
                }
            } else {
                match length_of(
                    container_horizontal_side_decision(
                        table,
                        tree,
                        container,
                        property,
                        viewport,
                        color_scheme,
                    ),
                    false,
                ) {
                    Some(length) => length.or(Some(0.0)),
                    None => None,
                }
            }?;
            content -= deduction;
        }
    }
    content = content.max(0.0);
    Some(content)
}
