//! The root font size and colour scheme a document proves.

use crate::options::Viewport;
use dui_core::source_model as sm;

#[derive(Clone, Copy)]
pub(crate) enum RootFontSize {
    Explicit(f64),
    Document(f64),
    Executed(f64),
}

impl RootFontSize {
    pub(crate) fn px(self) -> f64 {
        match self {
            Self::Explicit(px) | Self::Document(px) | Self::Executed(px) => px,
        }
    }
}

fn viewport_length_px(
    length: &sm::Length,
    viewport: Option<Viewport>,
    initial_font_size: f64,
    font_size: f64,
) -> Option<f64> {
    match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Pt | sm::LengthUnit::Dp | sm::LengthUnit::Rem => {
            dui_css::evaluation::media_length_px(length, initial_font_size)
        }
        sm::LengthUnit::Em | sm::LengthUnit::Sp => Some(length.value * font_size),
        sm::LengthUnit::Percent => Some(length.value * font_size / 100.0),
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            viewport.map(|viewport| length.value * viewport.width / 100.0)
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            viewport
                .and_then(|viewport| viewport.height)
                .map(|height| length.value * height / 100.0)
        }
        sm::LengthUnit::Vmin => viewport.map(|viewport| {
            let height = viewport.height.unwrap_or(viewport.width);
            length.value * viewport.width.min(height) / 100.0
        }),
        sm::LengthUnit::Vmax => viewport.map(|viewport| {
            let height = viewport.height.unwrap_or(viewport.width);
            length.value * viewport.width.max(height) / 100.0
        }),
        // Element font metrics and query-container geometry are only available in layout.
        // A document condition using one of these units cannot be proven during expansion.
        sm::LengthUnit::Cqw
        | sm::LengthUnit::Cqh
        | sm::LengthUnit::Cqi
        | sm::LengthUnit::Cqb
        | sm::LengthUnit::Cqmin
        | sm::LengthUnit::Cqmax
        | sm::LengthUnit::Ch
        | sm::LengthUnit::Ex
        | sm::LengthUnit::Cap
        | sm::LengthUnit::Ic
        | sm::LengthUnit::Lh
        | sm::LengthUnit::Rlh
        | sm::LengthUnit::Rex
        | sm::LengthUnit::Rch
        | sm::LengthUnit::Rcap
        | sm::LengthUnit::Ric => None,
    }
}

fn document_condition_matches(
    condition: Option<&sm::Condition>,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if condition.interaction.is_some()
        || condition.color_scheme.is_some()
        || condition.expr.is_some()
        || condition.equals.is_some()
        || condition.highlight.is_some()
    {
        return false;
    }
    let Some(viewport) = viewport else {
        return condition.min_width.is_none() && condition.max_width.is_none();
    };
    if let Some(min) = &condition.min_width {
        let Some(px) =
            viewport_length_px(min, Some(viewport), initial_font_size, initial_font_size)
        else {
            return false;
        };
        if viewport.width < px {
            return false;
        }
    }
    if let Some(max) = &condition.max_width {
        let Some(px) =
            viewport_length_px(max, Some(viewport), initial_font_size, initial_font_size)
        else {
            return false;
        };
        if viewport.width > px {
            return false;
        }
    }
    true
}

fn root_font_value_px(
    value: &sm::StyleValue,
    viewport: Option<Viewport>,
    initial_font_size: f64,
    depth: usize,
) -> Option<f64> {
    if depth > 8 {
        return None;
    }
    match value {
        sm::StyleValue::Length { value, unit } => viewport_length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            viewport,
            initial_font_size,
            initial_font_size,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => {
            let font = initial_font_size;
            let min = viewport_length_px(min, viewport, initial_font_size, font)?;
            let preferred = viewport_length_px(preferred, viewport, initial_font_size, font)?;
            let max = viewport_length_px(max, viewport, initial_font_size, font)?;
            Some(sm::calculation::between(min, preferred, max))
        }
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|value| root_font_value_px(value, viewport, initial_font_size, depth + 1)),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::LengthExpression { .. }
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
        | sm::StyleValue::Position { .. }
        | sm::StyleValue::Unresolved { .. } => None,
    }
}

/// Select the effective root font size represented by documentStyle for one viewport.
/// Declarations are already emitted in cascade order, so every applicable proven value
/// replaces the previous one. An applicable unresolved or untranslatable winner blocks the
/// proof rather than revealing a lower value that cannot win.
pub(crate) fn proven_document_root_font_size(
    model: &sm::SourceModel,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> Option<f64> {
    let root = model.document_style.as_ref()?.root.as_ref()?;
    let mut selected = None;
    for declaration in root
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::FontSize)
    {
        if !document_condition_matches(declaration.when.as_ref(), viewport, initial_font_size) {
            continue;
        }
        selected = root_font_value_px(&declaration.value, viewport, initial_font_size, 0);
    }
    selected.filter(|value| value.is_finite() && *value > 0.0)
}

fn document_color_scheme_value(value: &sm::StyleValue, depth: usize) -> Option<sm::ColorScheme> {
    if depth > 8 {
        return None;
    }
    match value {
        sm::StyleValue::Keyword { value } if value == "light" => Some(sm::ColorScheme::Light),
        sm::StyleValue::Keyword { value } if value == "dark" => Some(sm::ColorScheme::Dark),
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|value| document_color_scheme_value(value, depth + 1)),
        _ => None,
    }
}

/// Select the document colour scheme proven by root `colorScheme` declarations.
/// Theme-dependent overlay declarations are inputs to that state, not evidence of the
/// document default, so conditions involving a colour scheme never prove this value.
/// An applicable unresolved, `normal`, or untranslatable winner blocks the proof rather
/// than revealing a lower declaration that cannot win.
pub(crate) fn proven_document_color_scheme(
    model: &sm::SourceModel,
    viewport: Option<Viewport>,
    initial_font_size: f64,
) -> Option<sm::ColorScheme> {
    let root = model.document_style.as_ref()?.root.as_ref()?;
    let mut selected = None;
    for declaration in root
        .style
        .iter()
        .filter(|declaration| declaration.property == sm::StyleProperty::ColorScheme)
    {
        if !document_condition_matches(declaration.when.as_ref(), viewport, initial_font_size) {
            continue;
        }
        selected = document_color_scheme_value(&declaration.value, 0);
    }
    selected
}

/// The scheme that the decided style of the `html` element names (CSS Color Adjustment 1
/// §2.2). The canvas and the document's own colors follow it.
pub(crate) fn html_color_scheme(
    output: &sm::SourceModel,
    viewport: Option<Viewport>,
) -> Option<sm::ColorScheme> {
    output.components.iter().find_map(|component| {
        let sm::Node::Element(root) = &component.root else {
            return None;
        };
        if !root.tag.eq_ignore_ascii_case("html") {
            return None;
        }
        let declaration = root
            .style
            .iter()
            .rfind(|declaration| declaration.property == sm::StyleProperty::ColorScheme)?;
        let sm::StyleValue::Keyword { value } = &declaration.value else {
            return None;
        };
        if declaration.when.is_some() {
            return None;
        }
        let named = |name: &str| value.split_ascii_whitespace().any(|part| part == name);
        match (named("light"), named("dark")) {
            (true, true) => viewport?.media.prefers_color_scheme,
            (false, true) => Some(sm::ColorScheme::Dark),
            (true, false) => Some(sm::ColorScheme::Light),
            (false, false) => None,
        }
    })
}
