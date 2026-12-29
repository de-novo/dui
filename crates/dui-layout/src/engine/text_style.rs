//! The text style, line height and font units an element lays its text out with.

use super::{
    element_style::compute_element_style,
    font_size,
    output::LayoutInput,
    style_values::{keyword, length_contains_percentage, number},
    text_rules,
    zoom::apply_element_zoom,
};
use crate::{
    measure::{TextFont, TextMeasurer, TextStyle},
    style::{ComputedStyle, FontUnitMetrics, LayoutEnvironment, RootFontUnits, value_length_px},
};
use dui_core::source_model as sm;

pub(super) fn font_size_state_of(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    inherited_size: f64,
) -> (f64, f64) {
    if let Some(evidence) = style.font_size_evidence {
        return (evidence.specified_px, evidence.computed_px);
    }
    let px = style
        .values
        .get(&sm::StyleProperty::FontSize)
        .and_then(|value| value_length_px(value, env.without_zoom(), inherited_size, 0.0))
        .unwrap_or(inherited_size)
        .max(0.1);
    (px, px)
}

pub(super) fn specified_font_size_of(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    inherited_size: f64,
) -> f64 {
    font_size_state_of(style, env, inherited_size).0
}

/// Keep the line height inside `minLineBoxHeight` and `maxLineBoxHeight`. The minimum wins
/// when they cross. A normal line height is bounded once the font has proven it.
fn bounded_line_height(
    style: &ComputedStyle,
    env: LayoutEnvironment,
    line_height: Option<f64>,
) -> Option<f64> {
    let bound = |property| {
        style
            .values
            .get(&property)
            .and_then(|value| value_length_px(value, env, 0.0, 0.0))
    };
    let least = bound(sm::StyleProperty::MinLineBoxHeight);
    let most = bound(sm::StyleProperty::MaxLineBoxHeight);
    if least.is_none() && most.is_none() {
        return line_height;
    }
    let height = line_height.or(env.font.lh)?;
    let height = most.map_or(height, |most| height.min(most));
    Some(least.map_or(height, |least| height.max(least)))
}

pub(super) fn text_style(style: &ComputedStyle, env: LayoutEnvironment) -> TextStyle {
    let inherited = env.root_font_size;
    let (specified_size, computed_size) = font_size_state_of(style, env, inherited);
    let zoom = if env.zoom.is_finite() && env.zoom > 0.0 {
        env.zoom
    } else {
        1.0
    };
    let zoom = zoom * super::text_scale::factor(style);
    let size = computed_size * zoom;
    let glyph_size = style
        .font_state
        .adjusted_size
        .map_or(size, |adjusted| adjusted * zoom);
    let line_height = match style.values.get(&sm::StyleProperty::LineHeight) {
        Some(sm::StyleValue::Number { value }) => Some(value * size),
        other => other.and_then(|value| value_length_px(value, env, specified_size, size)),
    };
    let line_height = line_height
        .filter(|_| !super::line_height_multiple::is_between(style))
        .or_else(|| super::line_height_multiple::used(style, zoom))
        .or_else(|| super::font_leading::used(style, zoom));
    let line_height = bounded_line_height(style, env, line_height);
    let line_height =
        line_height.map(|height| super::line_height_mode::at_least_normal(style, height, zoom));
    let family = match style.values.get(&sm::StyleProperty::FontFamily) {
        Some(sm::StyleValue::Keyword { value }) => value.clone(),
        _ => "sans-serif".to_owned(),
    };
    let weight = number(&style.values, sm::StyleProperty::FontWeight).unwrap_or(400.0);
    let italic = keyword(&style.values, sm::StyleProperty::FontStyle) == Some("italic");
    let word_spacing = style
        .values
        .get(&sm::StyleProperty::WordSpacing)
        .and_then(|value| value_length_px(value, env, specified_size, size))
        .unwrap_or(0.0);
    let letter_spacing = style
        .values
        .get(&sm::StyleProperty::LetterSpacing)
        .and_then(|value| value_length_px(value, env, specified_size, size))
        .unwrap_or(0.0);
    let white_space = keyword(&style.values, sm::StyleProperty::WhiteSpace)
        .unwrap_or("normal")
        .to_owned();
    // CSS Text 3 §5.2: the deprecated `word-break: break-word` has the same effect as
    // `word-break: normal` with `overflow-wrap: anywhere`, whatever overflow-wrap says.
    let overflow_wrap =
        if keyword(&style.values, sm::StyleProperty::WordBreak) == Some("break-word") {
            "anywhere"
        } else {
            keyword(&style.values, sm::StyleProperty::OverflowWrap).unwrap_or("normal")
        }
        .to_owned();
    let features = match style.values.get(&sm::StyleProperty::FontFeatures) {
        Some(sm::StyleValue::FontFeatures { settings }) => settings.clone(),
        _ => Vec::new(),
    };
    let variation_axes =
        super::optical_size::variation_axes(style, env, (specified_size, size, zoom));
    let mut font = TextFont {
        family,
        size: glyph_size,
        weight,
        italic,
        letter_spacing,
        word_spacing,
        features,
        variation_axes,
        variant_numeric: None,
        synthesis: font_synthesis(style, italic),
        palette: keyword(&style.values, sm::StyleProperty::FontPalette)
            .filter(|palette| *palette != "normal")
            .map(str::to_owned),
        fit_scale: None,
        glyphs: text_rules::glyph_shape(style, env, size),
    };
    super::text_scale::apply(style, &mut font);
    TextStyle {
        font,
        line_height,
        white_space,
        overflow_wrap,
    }
}

/// CSS Fonts 4 §5.3: `font-synthesis-weight: none` forbids a faked bold face, and
/// `font-synthesis-style` `none` or `oblique-only` a faked italic one.
fn font_synthesis(style: &ComputedStyle, italic: bool) -> crate::FontSynthesis {
    let slant = keyword(&style.values, sm::StyleProperty::FontSynthesisStyle);
    crate::FontSynthesis {
        weight: keyword(&style.values, sm::StyleProperty::FontSynthesisWeight) != Some("none"),
        style: match slant {
            Some("none") => false,
            Some("oblique-only") => !italic,
            Some(_) | None => true,
        },
    }
}

/// Resolve a single text run from an already cascaded element ancestry.
/// This uses the same inherited font metrics as ordinary box layout.
pub fn resolved_text_style(
    ancestors: &[&sm::Element],
    input: &LayoutInput,
    measurer: &mut dyn TextMeasurer,
) -> TextStyle {
    let mut env = LayoutEnvironment {
        width: input.width,
        height: input.height,
        viewport_gutter: 0.0,
        root_font_size: input.root_font_size.unwrap_or(16.0),
        font_scale: input.font_scale.unwrap_or(1.0),
        zoom: input.zoom.unwrap_or(1.0),
        dark: input.color_scheme.as_deref() == Some("dark"),
        font: FontUnitMetrics::default(),
    };
    let mut parent = ComputedStyle::default();
    let mut root_line_height = None;
    let mut root_units = RootFontUnits::default();
    for (index, element) in ancestors.iter().enumerate() {
        let mut style = compute_element_style(element, &parent, env);
        let element_env = apply_element_zoom(&mut style, env);
        let (next, line_height) = font_environment(
            &mut style,
            &parent,
            element_env,
            measurer,
            (root_line_height, root_units),
            index == 0,
        );
        if index == 0 {
            root_line_height = line_height;
            root_units = next.font.root;
        }
        env = next;
        parent = style;
    }
    text_style(&parent, env)
}

pub(super) fn font_environment(
    style: &mut ComputedStyle,
    inherited: &ComputedStyle,
    env: LayoutEnvironment,
    measurer: &mut dyn TextMeasurer,
    (root_line_height, root_units): (Option<f64>, RootFontUnits),
    is_root: bool,
) -> (LayoutEnvironment, Option<f64>) {
    // Font-relative units in `font-size` are relative to the parent's unzoomed
    // computed font. Zoom is applied once when a used text style or used length is
    // produced, never baked into the inherited computed size.
    let unit_env = env.without_zoom();
    let parent_text = text_style(inherited, unit_env);
    let parent_metrics = measurer.font_metrics(&parent_text);
    let parent_line_height = parent_text
        .line_height
        .or(parent_metrics.normal_line_height);
    let mut parent_env = unit_env;
    parent_env.font =
        FontUnitMetrics::from_font_metrics(parent_metrics, parent_line_height, root_line_height);
    parent_env.font.root = root_units;
    let containers = font_size::container_bases(style.font_state.containers, unit_env);
    parent_env.font.cqi = containers.inline;
    parent_env.font.cqb = containers.block;

    let parent_specified_size = specified_font_size_of(inherited, env, env.root_font_size);
    let math_scale = super::math::depth::font_scale(style, inherited, unit_env, measurer);
    let sizes = (parent_specified_size, math_scale);
    font_size::resolve_font_size(style, inherited, parent_env, sizes);
    font_size::freeze_font_lengths(style, parent_env);
    let size_probe = text_style(style, parent_env);
    let mut metrics_style = size_probe.clone();
    metrics_style.line_height = None;
    let mut own_metrics = measurer.font_metrics(&metrics_style);
    if font_size::apply_size_adjust(style, own_metrics, size_probe.font.size) {
        metrics_style = text_style(style, parent_env);
        metrics_style.line_height = None;
        own_metrics = measurer.font_metrics(&metrics_style);
    }

    // Resolve line-height against the element's own font, except `lh`, which in
    // `line-height` is the parent's line height (CSS Values 4 §6.1.1).
    let mut line_env = unit_env;
    line_env.font =
        FontUnitMetrics::from_font_metrics(own_metrics, parent_line_height, root_line_height);
    line_env.font.root = root_units;
    line_env.font.cqi = containers.inline;
    line_env.font.cqb = containers.block;
    if let Some(value) = style.values.get(&sm::StyleProperty::LineHeight).cloned()
        && !matches!(value, sm::StyleValue::Number { .. })
        && !matches!(value, sm::StyleValue::Keyword { .. })
        && let (specified, computed) = font_size_state_of(style, line_env, size_probe.font.size)
        && let Some(px) = value_length_px(&value, line_env, specified, computed)
    {
        // Length line-heights compute to absolute lengths; number line-heights stay
        // numbers so descendants inherit the factor rather than the parent's pixels.
        style.values.insert(
            sm::StyleProperty::LineHeight,
            sm::StyleValue::Length {
                value: px,
                unit: sm::LengthUnit::Px,
            },
        );
    }
    freeze_line_bounds(style, line_env);
    let normal = own_metrics.normal_line_height;
    let natural = super::font_leading::natural_line_height(style, normal);
    super::font_leading::record(style, natural);
    super::line_height_multiple::record(style, natural.or(normal));
    super::line_height_mode::record(style, normal);
    let line_probe = text_style(style, line_env);
    let line_height = bounded_line_height(
        style,
        line_env,
        line_probe.line_height.or(own_metrics.normal_line_height),
    );
    if line_probe.line_height.is_none()
        && own_metrics.normal_line_height.is_none()
        && let Some(reason) = measurer.normal_line_height_unknown_reason(&metrics_style)
    {
        let message = format!("lineHeight: {reason}");
        if !style.unresolved.contains(&message) {
            style.unresolved.push(message);
        }
    }
    let resolved_root_line_height = if is_root {
        line_height.or(root_line_height)
    } else {
        root_line_height
    };

    // For a style that rounds a completed line, a box sized in lh follows that
    // single line. Round the unit before multiplying it, in logical pixels.
    // Keep the computed height for inherited text, font-relative declarations
    // on descendants and rlh. A normal line still follows its font metrics.
    let lh = if line_probe.line_height.is_some()
        && matches!(
            keyword(&style.values, sm::StyleProperty::FontMetricsRounding),
            Some("line" | "line-from-bottom")
        ) {
        line_height.map(f64::round)
    } else {
        line_height
    };
    let mut out = env;
    out.font = FontUnitMetrics::from_font_metrics(own_metrics, lh, resolved_root_line_height);
    out.font.root = if is_root {
        RootFontUnits::of(&out.font)
    } else {
        root_units
    };
    out.font.cqi = containers.inline;
    out.font.cqb = containers.block;
    font_size::freeze_inherited_lengths(style, out);
    use_border_widths(style, out);
    (out, line_height)
}

/// Turns the bounds of the line height into pixels. They are part of the line height, so
/// their `lh` is the parent's, as it is in `line-height` (CSS Values 4 §6.1.1).
fn freeze_line_bounds(style: &mut ComputedStyle, line_env: LayoutEnvironment) {
    let (specified, computed) = font_size_state_of(style, line_env, line_env.root_font_size);
    for bound in [
        sm::StyleProperty::MinLineBoxHeight,
        sm::StyleProperty::MaxLineBoxHeight,
    ] {
        if let Some(value) = style.values.get(&bound)
            && let Some(px) = value_length_px(value, line_env, specified, computed)
        {
            let unit = sm::LengthUnit::Px;
            let px = sm::StyleValue::Length { value: px, unit };
            style.values.insert(bound, px);
        }
    }
}

/// A border width as it is used: a whole number of pixels, at least one when there is any
/// (CSS Values 4 §snap-a-length-as-a-border-width).
pub(super) fn border_width_px(width: f64) -> f64 {
    if width > 0.0 {
        width.floor().max(1.0)
    } else {
        0.0
    }
}

/// Replaces the border widths of an element with the widths it uses. A side without a line
/// style has no width, and a side with one but without a width is `medium` (CSS Backgrounds 3
/// §3.3). Widths that depend on a query container stay as they are until its size is known.
pub(super) fn use_border_widths(style: &mut ComputedStyle, env: LayoutEnvironment) {
    use sm::StyleProperty as P;
    let font_size = specified_font_size_of(style, env.without_zoom(), env.root_font_size);
    let mut used = Vec::new();
    for (side, (width, line)) in crate::style::BORDER_SIDES.into_iter().enumerate() {
        let line = style
            .values
            .get(&line)
            .or_else(|| style.values.get(&P::BorderStyle));
        // A line style that is not resolved may draw.
        let drawn = match line {
            Some(sm::StyleValue::Keyword { value }) => !matches!(value.as_str(), "none" | "hidden"),
            Some(_) => true,
            None => [crate::style::BORDER_SIDES[side].1, P::BorderStyle]
                .iter()
                .any(|property| style.unresolved_values.contains_key(property)),
        };
        if [width, P::BorderWidth]
            .iter()
            .any(|property| style.unresolved_values.contains_key(property))
            && !style.values.contains_key(&width)
        {
            continue;
        }
        // A percentage is not a border width, so such a declaration has no effect.
        let value = [width, P::BorderWidth]
            .iter()
            .filter_map(|property| style.values.get(property))
            .find(|value| !length_contains_percentage(value));
        let pixels = match value {
            Some(value) => value_length_px(value, env.without_zoom(), font_size, 0.0)
                .filter(|pixels| pixels.is_finite()),
            None => Some(crate::style::MEDIUM_BORDER),
        };
        style.font_state.border_widths[side] = pixels;
        let pixels = if drawn { pixels } else { Some(0.0) };
        let declared =
            style.values.contains_key(&width) || style.values.contains_key(&P::BorderWidth);
        if !declared && !drawn {
            continue;
        }
        let value = match (pixels, value) {
            // The zoom is applied again when the length is used.
            (Some(pixels), _) if env.zoom > 0.0 => sm::StyleValue::Length {
                value: border_width_px(pixels * env.zoom) / env.zoom,
                unit: sm::LengthUnit::Px,
            },
            (_, Some(value)) => value.clone(),
            (_, None) => continue,
        };
        used.push((width, value));
    }
    style.values.extend(used);
}

/// Vertical metrics of the first available font as line layout consumes them. Platform
/// font metrics are independently rounded like the reference engine's integer metrics;
/// shaped-run fallback values are already layout contributions and are not rounded a
/// second time.
pub(crate) fn first_font_layout_metrics(
    measurer: &mut dyn TextMeasurer,
    style: &TextStyle,
    fallback: (f64, f64),
) -> (f64, f64) {
    measurer
        .first_available_font_metrics(style)
        .map(|(ascent, descent)| (ascent.round(), descent.round()))
        .unwrap_or(fallback)
}

pub(super) fn effective_line_height(style: &TextStyle) -> f64 {
    style.line_height.unwrap_or(style.font.size * 1.2).max(0.0)
}

pub(super) fn container_fallback_line_height(
    style: &TextStyle,
    normal_line_height: Option<f64>,
) -> f64 {
    if let Some(explicit) = style.line_height {
        return explicit.max(0.0);
    }
    normal_line_height.unwrap_or_else(|| effective_line_height(style))
}
