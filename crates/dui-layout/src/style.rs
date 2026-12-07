use crate::measure::FontMetrics;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutEnvironment {
    pub width: f64,
    pub height: f64,
    pub root_font_size: f64,
    pub font_scale: f64,
    pub dark: bool,
    /// Font-relative unit metrics for the element whose length is being resolved.
    pub font: FontUnitMetrics,
}

/// Element font metrics after line-height resolution. Each value is the CSS-pixel
/// length of one unit; absent values mean the metric is unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FontUnitMetrics {
    pub ch: Option<f64>,
    pub ex: Option<f64>,
    pub cap: Option<f64>,
    pub ic: Option<f64>,
    pub lh: Option<f64>,
    pub rlh: Option<f64>,
}

impl FontUnitMetrics {
    pub fn from_font_metrics(
        metrics: FontMetrics,
        line_height: Option<f64>,
        root_line_height: Option<f64>,
    ) -> Self {
        Self {
            ch: metrics.zero_advance,
            ex: metrics.x_height,
            cap: metrics.cap_height,
            ic: metrics.water_advance,
            lh: line_height,
            rlh: root_line_height,
        }
    }
}

pub fn font_relative_unit(unit: sm::LengthUnit) -> bool {
    matches!(
        unit,
        sm::LengthUnit::Ch
            | sm::LengthUnit::Ex
            | sm::LengthUnit::Cap
            | sm::LengthUnit::Ic
            | sm::LengthUnit::Lh
            | sm::LengthUnit::Rlh
    )
}

#[derive(Clone, Debug, Default)]
pub struct ComputedStyle {
    pub values: BTreeMap<sm::StyleProperty, sm::StyleValue>,
    pub unresolved: Vec<String>,
    /// Winning declarations that stayed unresolved. They are evidence for later layout-time
    /// resolution only; they are not part of `values`, so the cascade fallback is unchanged.
    pub unresolved_values: BTreeMap<sm::StyleProperty, sm::StyleValue>,
}

pub fn inherited(property: sm::StyleProperty) -> bool {
    matches!(
        property,
        sm::StyleProperty::BorderCollapse
            | sm::StyleProperty::Color
            | sm::StyleProperty::FontFamily
            | sm::StyleProperty::FontSize
            | sm::StyleProperty::FontStyle
            | sm::StyleProperty::FontWeight
            | sm::StyleProperty::LetterSpacing
            | sm::StyleProperty::LineHeight
            | sm::StyleProperty::TextAlign
            | sm::StyleProperty::TextTransform
            | sm::StyleProperty::WhiteSpace
            | sm::StyleProperty::WritingDirection
            | sm::StyleProperty::Visibility
            | sm::StyleProperty::TabSize
    )
}

fn length_px(
    length: &sm::Length,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> Option<f64> {
    Some(match length.unit {
        sm::LengthUnit::Px | sm::LengthUnit::Dp => length.value,
        sm::LengthUnit::Sp => length.value * env.font_scale,
        sm::LengthUnit::Rem => length.value * env.root_font_size,
        sm::LengthUnit::Em => length.value * font_size,
        sm::LengthUnit::Pt => length.value * 96.0 / 72.0,
        sm::LengthUnit::Percent => length.value * percent_base / 100.0,
        sm::LengthUnit::Vw | sm::LengthUnit::Svw | sm::LengthUnit::Lvw | sm::LengthUnit::Dvw => {
            length.value * env.width / 100.0
        }
        sm::LengthUnit::Vh | sm::LengthUnit::Svh | sm::LengthUnit::Lvh | sm::LengthUnit::Dvh => {
            length.value * env.height / 100.0
        }
        sm::LengthUnit::Vmin => length.value * env.width.min(env.height) / 100.0,
        sm::LengthUnit::Vmax => length.value * env.width.max(env.height) / 100.0,
        sm::LengthUnit::Ch => length.value * env.font.ch?,
        sm::LengthUnit::Ex => length.value * env.font.ex?,
        sm::LengthUnit::Cap => length.value * env.font.cap?,
        sm::LengthUnit::Ic => length.value * env.font.ic?,
        sm::LengthUnit::Lh => length.value * env.font.lh?,
        sm::LengthUnit::Rlh => length.value * env.font.rlh?,
    })
}

pub fn length_px_public(length: &sm::Length, font_size: f64, percent_base: f64) -> Option<f64> {
    let env = LayoutEnvironment {
        width: percent_base,
        height: percent_base,
        root_font_size: 16.0,
        font_scale: 1.0,
        dark: false,
        font: FontUnitMetrics::default(),
    };
    length_px(length, env, font_size, percent_base)
}

pub fn value_length_px(
    value: &sm::StyleValue,
    env: LayoutEnvironment,
    font_size: f64,
    percent_base: f64,
) -> Option<f64> {
    match value {
        sm::StyleValue::Length { value, unit } => length_px(
            &sm::Length {
                value: *value,
                unit: *unit,
            },
            env,
            font_size,
            percent_base,
        ),
        sm::StyleValue::Clamp {
            min,
            preferred,
            max,
        } => Some(length_px(preferred, env, font_size, percent_base)?.clamp(
            length_px(min, env, font_size, percent_base)?,
            length_px(max, env, font_size, percent_base)?,
        )),
        sm::StyleValue::Number { value } => Some(*value),
        sm::StyleValue::Token { resolved, .. } => resolved
            .as_deref()
            .and_then(|v| value_length_px(v, env, font_size, percent_base)),
        sm::StyleValue::Unresolved { refinement, .. } => refinement
            .as_deref()
            .and_then(|v| value_length_px(v, env, font_size, percent_base)),
        sm::StyleValue::Color { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. } => None,
    }
}

pub fn condition_holds(condition: Option<&sm::Condition>, env: LayoutEnvironment) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if condition.interaction.is_some() || condition.expr.is_some() {
        return false;
    }
    if let Some(scheme) = &condition.color_scheme {
        let dark = matches!(scheme, sm::ColorScheme::Dark);
        if dark != env.dark {
            return false;
        }
    }
    if let Some(min) = &condition.min_width
        && env.width + f64::EPSILON < value_length_pixels_condition(min, env)
    {
        return false;
    }
    if let Some(max) = &condition.max_width
        && env.width - f64::EPSILON > value_length_pixels_condition(max, env)
    {
        return false;
    }
    true
}

fn value_length_pixels_condition(length: &sm::Length, env: LayoutEnvironment) -> f64 {
    // Media conditions only gate whether a rule applies. An unknown font metric cannot
    // prove a minimum or maximum, so the condition does not hold.
    length_px(length, env, env.root_font_size, env.width).unwrap_or(f64::INFINITY)
}

fn resolve_value(
    value: &sm::StyleValue,
    parent: &ComputedStyle,
    property: sm::StyleProperty,
    depth: usize,
) -> Result<Option<sm::StyleValue>, String> {
    if depth > 8 {
        return Err("token recursion".to_owned());
    }
    match value {
        sm::StyleValue::Unresolved { reason, .. } => Err(reason.clone()),
        sm::StyleValue::Token { token, resolved } => {
            if let Some(resolved) = resolved {
                resolve_value(resolved, parent, property, depth + 1)
            } else {
                Err(format!("missing token {token}"))
            }
        }
        sm::StyleValue::Keyword { value } if value == "inherit" => {
            Ok(parent.values.get(&property).cloned())
        }
        sm::StyleValue::Length { .. }
        | sm::StyleValue::Clamp { .. }
        | sm::StyleValue::Color { .. }
        | sm::StyleValue::Number { .. }
        | sm::StyleValue::Keyword { .. }
        | sm::StyleValue::Tracks { .. }
        | sm::StyleValue::Transforms { .. }
        | sm::StyleValue::FillLayers { .. } => Ok(Some(value.clone())),
    }
}

pub fn compute_style(
    declarations: &[sm::StyleDeclaration],
    parent: &ComputedStyle,
    env: LayoutEnvironment,
) -> ComputedStyle {
    let mut values = BTreeMap::new();
    for (property, value) in &parent.values {
        if inherited(*property) {
            values.insert(*property, value.clone());
        }
    }
    let mut unresolved = Vec::new();
    let mut unresolved_values = BTreeMap::new();
    for declaration in declarations {
        if !condition_holds(declaration.when.as_ref(), env) {
            continue;
        }
        match resolve_value(&declaration.value, parent, declaration.property, 0) {
            Ok(Some(value)) => {
                unresolved_values.remove(&declaration.property);
                values.insert(declaration.property, value);
            }
            Ok(None) => {
                unresolved.push(format!(
                    "{}: no proven inherited value",
                    declaration.property_name()
                ));
            }
            Err(reason) => {
                unresolved_values.insert(declaration.property, declaration.value.clone());
                unresolved.push(format!("{}: {reason}", declaration.property_name()));
            }
        }
    }
    ComputedStyle {
        values,
        unresolved,
        unresolved_values,
    }
}

pub trait PropertyName {
    fn property_name(&self) -> &'static str;
}

impl PropertyName for sm::StyleDeclaration {
    fn property_name(&self) -> &'static str {
        match self.property {
            sm::StyleProperty::Display => "display",
            sm::StyleProperty::GridColumnMinimum => "gridColumnMinimum",
            sm::StyleProperty::Order => "order",
            sm::StyleProperty::OverflowX => "overflowX",
            sm::StyleProperty::Direction => "direction",
            sm::StyleProperty::AlignItems => "alignItems",
            sm::StyleProperty::JustifyContent => "justifyContent",
            sm::StyleProperty::Wrap => "wrap",
            sm::StyleProperty::Grow => "grow",
            sm::StyleProperty::Shrink => "shrink",
            sm::StyleProperty::FlexBasis => "flexBasis",
            sm::StyleProperty::RowGap => "rowGap",
            sm::StyleProperty::ColumnGap => "columnGap",
            sm::StyleProperty::Gap => "gap",
            sm::StyleProperty::PaddingTop => "paddingTop",
            sm::StyleProperty::PaddingBottom => "paddingBottom",
            sm::StyleProperty::PaddingStart => "paddingStart",
            sm::StyleProperty::PaddingEnd => "paddingEnd",
            sm::StyleProperty::MarginTop => "marginTop",
            sm::StyleProperty::MarginBottom => "marginBottom",
            sm::StyleProperty::MarginStart => "marginStart",
            sm::StyleProperty::MarginEnd => "marginEnd",
            sm::StyleProperty::Width => "width",
            sm::StyleProperty::Height => "height",
            sm::StyleProperty::MinWidth => "minWidth",
            sm::StyleProperty::MaxWidth => "maxWidth",
            sm::StyleProperty::MinHeight => "minHeight",
            sm::StyleProperty::MaxHeight => "maxHeight",
            sm::StyleProperty::AspectRatio => "aspectRatio",
            sm::StyleProperty::Color => "color",
            sm::StyleProperty::Background => "background",
            sm::StyleProperty::BorderColor => "borderColor",
            sm::StyleProperty::Opacity => "opacity",
            sm::StyleProperty::FontFamily => "fontFamily",
            sm::StyleProperty::FontSize => "fontSize",
            sm::StyleProperty::FontWeight => "fontWeight",
            sm::StyleProperty::FontStyle => "fontStyle",
            sm::StyleProperty::LineHeight => "lineHeight",
            sm::StyleProperty::LetterSpacing => "letterSpacing",
            sm::StyleProperty::TextAlign => "textAlign",
            sm::StyleProperty::TextDecorationLine => "textDecorationLine",
            sm::StyleProperty::BorderCollapse => "borderCollapse",
            sm::StyleProperty::VerticalAlign => "verticalAlign",
            sm::StyleProperty::TextTransform => "textTransform",
            sm::StyleProperty::WhiteSpace => "whiteSpace",
            sm::StyleProperty::BackdropBlur => "backdropBlur",
            sm::StyleProperty::Position => "position",
            sm::StyleProperty::Top => "top",
            sm::StyleProperty::Right => "right",
            sm::StyleProperty::Bottom => "bottom",
            sm::StyleProperty::Left => "left",
            sm::StyleProperty::ZIndex => "zIndex",
            sm::StyleProperty::DotRadius => "dotRadius",
            sm::StyleProperty::DotColor => "dotColor",
            sm::StyleProperty::TileWidth => "tileWidth",
            sm::StyleProperty::TileHeight => "tileHeight",
            sm::StyleProperty::ShadowX => "shadowX",
            sm::StyleProperty::ShadowY => "shadowY",
            sm::StyleProperty::ShadowBlur => "shadowBlur",
            sm::StyleProperty::ShadowSpread => "shadowSpread",
            sm::StyleProperty::ShadowColor => "shadowColor",
            sm::StyleProperty::BoxShadow => "boxShadow",
            sm::StyleProperty::BorderTopLeftRadius => "borderTopLeftRadius",
            sm::StyleProperty::BorderTopRightRadius => "borderTopRightRadius",
            sm::StyleProperty::BorderBottomRightRadius => "borderBottomRightRadius",
            sm::StyleProperty::BorderBottomLeftRadius => "borderBottomLeftRadius",
            sm::StyleProperty::BorderStyle => "borderStyle",
            sm::StyleProperty::BorderTopWidth => "borderTopWidth",
            sm::StyleProperty::BorderTopColor => "borderTopColor",
            sm::StyleProperty::BorderTopStyle => "borderTopStyle",
            sm::StyleProperty::BorderRightWidth => "borderRightWidth",
            sm::StyleProperty::BorderRightColor => "borderRightColor",
            sm::StyleProperty::BorderRightStyle => "borderRightStyle",
            sm::StyleProperty::BorderBottomWidth => "borderBottomWidth",
            sm::StyleProperty::BorderBottomColor => "borderBottomColor",
            sm::StyleProperty::BorderBottomStyle => "borderBottomStyle",
            sm::StyleProperty::BorderLeftWidth => "borderLeftWidth",
            sm::StyleProperty::BorderLeftColor => "borderLeftColor",
            sm::StyleProperty::BorderLeftStyle => "borderLeftStyle",
            sm::StyleProperty::BorderRadius => "borderRadius",
            sm::StyleProperty::BorderWidth => "borderWidth",
            sm::StyleProperty::OverflowY => "overflowY",
            sm::StyleProperty::WritingDirection => "writingDirection",
            sm::StyleProperty::BoxSizing => "boxSizing",
            sm::StyleProperty::GridTemplateColumns => "gridTemplateColumns",
            sm::StyleProperty::GridTemplateRows => "gridTemplateRows",
            sm::StyleProperty::GridColumnStart => "gridColumnStart",
            sm::StyleProperty::GridColumnEnd => "gridColumnEnd",
            sm::StyleProperty::GridColumnSpan => "gridColumnSpan",
            sm::StyleProperty::GridRowStart => "gridRowStart",
            sm::StyleProperty::GridRowEnd => "gridRowEnd",
            sm::StyleProperty::GridRowSpan => "gridRowSpan",
            sm::StyleProperty::Transform => "transform",
            sm::StyleProperty::TransformOriginX => "transformOriginX",
            sm::StyleProperty::TransformOriginY => "transformOriginY",
            sm::StyleProperty::Isolation => "isolation",
            sm::StyleProperty::FontOpticalSize => "fontOpticalSize",
            sm::StyleProperty::LineSpacing => "lineSpacing",
            sm::StyleProperty::ColorScheme => "colorScheme",
            sm::StyleProperty::JustifyItems => "justifyItems",
            sm::StyleProperty::JustifySelf => "justifySelf",
            sm::StyleProperty::AlignSelf => "alignSelf",
            sm::StyleProperty::AlignContent => "alignContent",
            sm::StyleProperty::FillLayers => "fillLayers",
            sm::StyleProperty::BackgroundClip => "backgroundClip",
            sm::StyleProperty::Appearance => "appearance",
            sm::StyleProperty::Visibility => "visibility",
            sm::StyleProperty::TabSize => "tabSize",
        }
    }
}
