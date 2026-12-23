//! The styles and containers around the component in its document.

use super::{
    element_style::default_display, output::LayoutInput, text_style::font_environment, units,
    zoom::apply_element_zoom,
};
use crate::{
    measure::TextMeasurer,
    style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment, RootFontUnits, compute_style},
};
use dui_core::source_model as sm;

/// What the document around a component gives it.
pub(super) struct DocumentScope {
    pub(super) env: LayoutEnvironment,
    pub(super) inherited: ComputedStyle,
    /// The line height and the font units of the root element, when it is not in the component.
    pub(super) root: Option<(Option<f64>, RootFontUnits)>,
}

pub(super) fn document_scope(
    model: &sm::SourceModel,
    component_root: &sm::Node,
    input: &LayoutInput,
    outer: Option<units::Outer<'_>>,
    measurer: &mut dyn TextMeasurer,
) -> DocumentScope {
    let root_font_size = input
        .root_font_size
        .or_else(|| {
            model.document_style.as_ref().and_then(|style| {
                style.root_font_size.as_ref().and_then(|length| {
                    if length.unit == sm::LengthUnit::Px {
                        Some(length.value)
                    } else {
                        None
                    }
                })
            })
        })
        .unwrap_or(16.0);
    let dark = input
        .color_scheme
        .as_deref()
        .map(|scheme| scheme == "dark")
        .or_else(|| {
            model.document_style.as_ref().and_then(|style| {
                style
                    .color_scheme
                    .map(|scheme| matches!(scheme, sm::ColorScheme::Dark))
            })
        })
        .unwrap_or(false);
    let mut env = LayoutEnvironment {
        width: input.width,
        height: input.height,
        root_font_size,
        font_scale: input.font_scale.unwrap_or(1.0),
        zoom: input.zoom.unwrap_or(1.0),
        dark,
        font: FontUnitMetrics::default(),
    };
    if let Some(outer) = outer {
        let mut inherited = outer.inherited.clone();
        // The reasons belong to the parent, which reports them.
        inherited.unresolved.clear();
        return DocumentScope {
            env,
            inherited,
            root: Some((outer.line_height, outer.font)),
        };
    }
    let component_root_element = match component_root {
        sm::Node::Element(element) => Some(element),
        _ => None,
    };
    let root_is = |tag: &str| {
        component_root_element.is_some_and(|element| element.tag.eq_ignore_ascii_case(tag))
    };

    let mut document_values = ComputedStyle::default();
    let mut document_root = None;
    if let Some(document) = &model.document_style {
        // Document-shell declarations provide the missing ancestry of a component.
        // A full document already contains those elements, so applying their zoom
        // again here would scale the same element twice. The remaining inherited
        // document values stay available to components without their own shell.
        let component_has_root = root_is("html");
        let component_has_body = root_is("body")
            || (component_has_root
                && component_root_element.is_some_and(|html| {
                    html.children.iter().any(|child| {
                        matches!(
                            child,
                            sm::Node::Element(element) if element.tag.eq_ignore_ascii_case("body")
                        )
                    })
                }));
        if let Some(root) = &document.root {
            let mut root_values = compute_style(&root.style, &document_values, env);
            crate::style::record_element_display(&mut root_values, default_display("html"));
            if !component_has_root {
                env = apply_element_zoom(&mut root_values, env);
                // The font size of the root element is the one `rem` stands for.
                root_values.values.insert(
                    sm::StyleProperty::FontSize,
                    sm::StyleValue::Length {
                        value: root_font_size,
                        unit: sm::LengthUnit::Px,
                    },
                );
                let line_height;
                (env, line_height) = font_environment(
                    &mut root_values,
                    &document_values,
                    env,
                    measurer,
                    (None, RootFontUnits::default()),
                    true,
                );
                document_root = Some((line_height, env.font.root));
            }
            document_values = root_values;
        }
        if let Some(body) = &document.body {
            let mut body_values = compute_style(&body.style, &document_values, env);
            crate::style::record_element_display(&mut body_values, default_display("body"));
            if !component_has_body {
                env = apply_element_zoom(&mut body_values, env);
                (env, _) = font_environment(
                    &mut body_values,
                    &document_values,
                    env,
                    measurer,
                    document_root.unwrap_or_default(),
                    false,
                );
            }
            document_values = body_values;
        }
    }
    DocumentScope {
        env,
        inherited: document_values,
        root: document_root,
    }
}
