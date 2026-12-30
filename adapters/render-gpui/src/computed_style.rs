//! The computed style of a model element: its declarations resolved against the environment,
//! tokens and inherited values, with user-agent defaults.

use crate::{
    LengthValue, RValue, RenderEnv, RenderIssue, calculation, dark_page, decoration, issue,
    orient_paint_images, parse_color, px_length_value, shared, text_shadow, unsupported,
};
use dui_core::source_model::{SIMPLE_STYLES, SimpleStyle, StyleProperty};
use serde::Deserialize;
use serde_json::Value;
use shared::paint_units::ElementUnits;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::LazyLock,
};

#[derive(Clone, Debug, Default)]
pub(crate) struct ComputedStyle {
    pub(crate) values: BTreeMap<String, RValue>,
    pub(crate) issues: Vec<RenderIssue>,
    pub(crate) declared: BTreeSet<String>,
}

pub(crate) fn property_name(value: &Value) -> String {
    value
        .get("property")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn eval_expr(expr: &Value) -> Option<Value> {
    match expr.get("kind").and_then(Value::as_str)? {
        "literal" => expr.get("value").cloned(),
        "undefined" => None,
        "array" => Some(Value::Array(
            expr.get("items")?
                .as_array()?
                .iter()
                .map(eval_expr)
                .collect::<Option<Vec<_>>>()?,
        )),
        "object" => {
            let mut out = serde_json::Map::new();
            for (key, value) in expr.get("properties")?.as_object()? {
                out.insert(key.clone(), eval_expr(value)?);
            }
            Some(Value::Object(out))
        }
        "unary" => {
            let value = eval_expr(expr.get("value")?)?;
            match expr.get("operator").and_then(Value::as_str)? {
                "!" => Some(Value::Bool(!truthy(&value))),
                "-" => value.as_f64().map(|n| Value::from(-n)),
                "+" => value.as_f64().map(Value::from),
                _ => None,
            }
        }
        "binary" => {
            let left = eval_expr(expr.get("left")?)?;
            let right = eval_expr(expr.get("right")?)?;
            let op = expr.get("operator").and_then(Value::as_str)?;
            match op {
                "===" => Some(Value::Bool(left == right)),
                "!==" => Some(Value::Bool(left != right)),
                "<" => Some(Value::Bool(left.as_f64()? < right.as_f64()?)),
                "<=" => Some(Value::Bool(left.as_f64()? <= right.as_f64()?)),
                ">" => Some(Value::Bool(left.as_f64()? > right.as_f64()?)),
                ">=" => Some(Value::Bool(left.as_f64()? >= right.as_f64()?)),
                "&&" => Some(if truthy(&left) { right } else { left }),
                "||" => Some(if truthy(&left) { left } else { right }),
                "??" => Some(if left.is_null() { right } else { left }),
                "+" if left.is_string() || right.is_string() => Some(Value::String(format!(
                    "{}{}",
                    left.as_str().unwrap_or_default(),
                    right.as_str().unwrap_or_default()
                ))),
                "+" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l + r))),
                "-" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l - r))),
                "*" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l * r))),
                "/" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l / r))),
                "%" => left
                    .as_f64()
                    .and_then(|l| right.as_f64().map(|r| Value::from(l % r))),
                _ => None,
            }
        }
        "conditional" => {
            let condition = eval_expr(expr.get("condition")?)?;
            if truthy(&condition) {
                eval_expr(expr.get("consequent")?)
            } else {
                eval_expr(expr.get("alternate")?)
            }
        }
        _ => None,
    }
}

pub(crate) fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub(crate) fn length_px(
    length: &Value,
    env: &RenderEnv,
    font_size: f32,
    _percent_base: f32,
) -> Option<LengthValue> {
    let number = length.get("value").and_then(Value::as_f64)? as f32;
    match length.get("unit").and_then(Value::as_str)? {
        "px" | "dp" => Some(LengthValue::Px(number)),
        "pt" => Some(LengthValue::Px(number * 96.0 / 72.0)),
        "rem" => Some(LengthValue::Px(number * env.root_font_size)),
        "em" => Some(LengthValue::Px(number * font_size)),
        "sp" => Some(LengthValue::Px(number * env.font_scale)),
        "percent" => Some(LengthValue::Fraction(number / 100.0)),
        "vw" | "svw" | "lvw" | "dvw" => Some(LengthValue::Px(number * env.width / 100.0)),
        "vh" | "svh" | "lvh" | "dvh" => Some(LengthValue::Px(number * env.height / 100.0)),
        "vmin" => Some(LengthValue::Px(number * env.width.min(env.height) / 100.0)),
        "vmax" => Some(LengthValue::Px(number * env.width.max(env.height) / 100.0)),
        _ => None,
    }
    .filter(|length| match length {
        LengthValue::Px(px) | LengthValue::Fraction(px) => px.is_finite(),
    })
}

pub(crate) fn condition_applies(condition: Option<&Value>, env: &RenderEnv) -> bool {
    let Some(condition) = condition else {
        return true;
    };
    if let Some(min) = condition.get("minWidth") {
        let Some(LengthValue::Px(min)) = length_px(min, env, env.root_font_size, env.width) else {
            return false;
        };
        if env.width < min {
            return false;
        }
    }
    if let Some(max) = condition.get("maxWidth") {
        let Some(LengthValue::Px(max)) = length_px(max, env, env.root_font_size, env.width) else {
            return false;
        };
        if env.width > max {
            return false;
        }
    }
    if let Some(scheme) = condition.get("colorScheme").and_then(Value::as_str)
        && scheme != env.color_scheme
    {
        return false;
    }
    // A highlight style applies to part of the text, never to the element itself.
    if condition.get("interaction").is_some() || condition.get("highlight").is_some() {
        return false;
    }
    if let Some(expr) = condition.get("expr") {
        let Some(value) = eval_expr(expr) else {
            return false;
        };
        if let Some(equals) = condition.get("equals") {
            return &value == equals;
        }
        return truthy(&value);
    }
    true
}

/// The properties whose calculations may count from the size of the box.
const RADII: [&str; 9] = [
    "borderRadius",
    "borderTopLeftRadius",
    "borderTopLeftRadiusY",
    "borderTopRightRadius",
    "borderTopRightRadiusY",
    "borderBottomRightRadius",
    "borderBottomRightRadiusY",
    "borderBottomLeftRadius",
    "borderBottomLeftRadiusY",
];

const CALCULATION: &str = "a length calculation the painter cannot resolve";

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_style_value(
    value: &Value,
    property: &str,
    parent: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    font_size: f32,
    percent_base: f32,
    depth: usize,
) -> Result<RValue, RenderIssue> {
    let unresolved = |text: String, reason: String| issue(property, &text, reason, false);
    match value
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        "unresolved" => Err(unresolved(
            value
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or(property)
                .to_owned(),
            value
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("unresolved")
                .to_owned(),
        )),
        "token" => {
            if depth > 8 {
                return Err(unresolved(
                    property.to_owned(),
                    "token recursion".to_owned(),
                ));
            }
            let token = value
                .get("token")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let resolved = value.get("resolved").cloned().or_else(|| {
                tokens
                    .get(token)
                    .and_then(|entry| entry.get("value").cloned())
            });
            let Some(resolved) = resolved else {
                return Err(unresolved(token.to_owned(), "missing token".to_owned()));
            };
            resolve_style_value(
                &resolved,
                property,
                parent,
                tokens,
                env,
                font_size,
                percent_base,
                depth + 1,
            )
        }
        "keyword" => {
            let keyword = value
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if keyword == "inherit" {
                return parent.get(property).cloned().ok_or_else(|| {
                    unresolved(property.to_owned(), "no inherited value".to_owned())
                });
            }
            Ok(RValue::Keyword(keyword))
        }
        "length" => length_px(value, env, font_size, percent_base)
            .map(RValue::Length)
            .ok_or_else(|| unresolved(property.to_owned(), "unsupported length unit".to_owned())),
        // Both radii of a corner count from the sides of the box, which the painter knows.
        "clamp" if RADII.contains(&property) => calculation::read(value, env, font_size)
            .ok_or_else(|| unresolved(property.to_owned(), CALCULATION.to_owned())),
        "lengthExpression" => match calculation::read(value, env, font_size) {
            Some(value) if RADII.contains(&property) || matches!(value, RValue::Length(_)) => {
                Ok(value)
            }
            _ => Err(unresolved(property.to_owned(), CALCULATION.to_owned())),
        },
        "clamp" => {
            let px = |key: &str| -> Option<f32> {
                match length_px(value.get(key)?, env, font_size, percent_base)? {
                    LengthValue::Px(px) => Some(px),
                    LengthValue::Fraction(fraction) => Some(fraction * percent_base),
                }
            };
            let (Some(min), Some(preferred), Some(max)) = (px("min"), px("preferred"), px("max"))
            else {
                return Err(unresolved(
                    property.to_owned(),
                    "unsupported clamp operand".to_owned(),
                ));
            };
            Ok(RValue::Length(LengthValue::Px(preferred.min(max).max(min))))
        }
        "number" => value
            .get("value")
            .and_then(Value::as_f64)
            .map(RValue::Number)
            .ok_or_else(|| unresolved(property.to_owned(), "invalid number".to_owned())),
        "color" => value
            .get("value")
            .and_then(Value::as_str)
            .and_then(parse_color)
            .map(RValue::Color)
            .ok_or_else(|| unresolved(property.to_owned(), "invalid color".to_owned())),
        "tracks" => Ok(RValue::Tracks(value.clone())),
        "transforms" => Ok(RValue::Transforms(value.clone())),
        // The layout gives the font features to the text lines.
        "fontFeatures" => Ok(RValue::Transforms(value.clone())),
        // A motion path is a paint-transform input that layout turns into the box
        // matrix; it is kept as JSON like a transform list.
        // So is a clip shape, which the painter measures against the laid out box, and a
        // float shape of a map saved earlier, which `style_issues` reports as retired.
        "clipShape"
            if matches!(
                property,
                "offsetPath"
                    | "clipShape"
                    | "wrapShape"
                    | "imageCrop"
                    | "decorationArea"
                    | "boxShape"
                    | "shadowOutline"
            ) =>
        {
            Ok(RValue::Transforms(value.clone()))
        }
        "fillLayers" => Ok(RValue::FillLayers(font_relative_px(value, font_size))),
        // A filter list is a structured value like fill layers; `effects` reads it.
        "filters" => Ok(RValue::FillLayers(font_relative_px(value, font_size))),
        "nineSlice" => Ok(RValue::NineSlice(font_relative_px(value, font_size))),
        // A content image's nine-part cut has the slice and repeat of a nine-slice value.
        "imageSlice" if property == "imageSlice" => Ok(RValue::NineSlice(value.clone())),
        // A reflection is a structured value like a filter list; `shared::group` reads it.
        "reflection" => Ok(RValue::FillLayers(font_relative_px(value, font_size))),
        "textShadows" if property == "textShadow" => {
            let layers = value
                .get("layers")
                .filter(|v| {
                    v.as_array().is_some_and(|layers| {
                        layers.len() <= dui_core::source_model::MAX_TEXT_SHADOWS
                    })
                })
                .and_then(|v| Vec::<dui_core::source_model::TextShadowLayer>::deserialize(v).ok())
                .ok_or_else(|| unresolved(property.into(), "invalid text shadow list".into()))?;
            let viewport = dui_layout::Size2 {
                width: env.width.into(),
                height: env.height.into(),
            };
            text_shadow::resolve(
                &layers,
                |length| {
                    dui_layout::paint_length_px(
                        length,
                        viewport,
                        env.root_font_size.into(),
                        env.font_scale.into(),
                        Some(font_size.into()),
                    )
                    .map(|px| px as f32)
                },
                parse_color,
            )
            .map(RValue::TextShadows)
            .ok_or_else(|| {
                unsupported(
                    property,
                    "text shadow requires finite lengths, a nonnegative blur and a known color",
                )
            })
        }
        // Scroll indicator colors are a structured value; `shared::scroll_indicators` reads it.
        "scrollbarColor" => Ok(RValue::FillLayers(value.clone())),
        "position" => Ok(RValue::Position(value.clone())),
        // A marker image is placed by `dui-layout` and drawn there, and the image of
        // a float shape is one of a map saved earlier (`style_issues`). Other image values are
        // real paint requests too, unrenderable rather than an unrecognized value kind.
        "image" if matches!(property, "listStyleImage" | "wrapShape") => {
            Ok(RValue::Image(value.clone()))
        }
        "image" => Err(unsupported(
            property,
            "image values have no native GPUI paint API",
        )),
        other => Err(unresolved(
            property.to_owned(),
            format!("unsupported value kind {other}"),
        )),
    }
}

/// The computed style of an element whose lengths layout has not resolved, as the tests
/// read it.
#[cfg(test)]
pub(crate) fn compute_style(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> ComputedStyle {
    compute_style_in(node, parent_values, tokens, env, ElementUnits::Unknown)
}

/// The computed style of an element with the lengths layout resolved for it.
pub(crate) fn compute_style_in(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    units: ElementUnits<'_>,
) -> ComputedStyle {
    compute_wanted_style(node, parent_values, tokens, env, units, &|_| true, None)
}

/// Insets are consumed by layout. Only that layout can vouch for a
/// percentage expression. Never evaluate it against the paint viewport.
fn resolved_inset(
    placed: &dui_layout::InsetExpressions,
    declaration: &Value,
    env: &RenderEnv,
    font_size: f32,
) -> bool {
    use dui_core::source_model::StyleProperty as P;
    let Ok(side @ (P::Top | P::Right | P::Bottom | P::Left)) =
        P::deserialize(&declaration["property"])
    else {
        return false;
    };
    let Some(expression) = placed.get(&side) else {
        return false;
    };
    let value = &declaration["value"];
    value["kind"] == "lengthExpression"
        && matches!(
            calculation::read(value, env, font_size),
            Some(RValue::Calculation(_))
        )
        && dui_core::source_model::LengthExpressionNode::deserialize(&value["expression"])
            .is_ok_and(|stated| stated == *expression)
}

/// The same without the declarations of properties that are not `wanted`.
pub(crate) fn compute_wanted_style(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    units: ElementUnits<'_>,
    wanted: &dyn Fn(&str) -> bool,
    solved: Option<&dui_layout::InsetExpressions>,
) -> ComputedStyle {
    let mut values = BTreeMap::new();
    for (property, value) in parent_values {
        if is_inherited(property) {
            values.insert(property.clone(), value.clone());
        }
    }
    let mut issues = Vec::new();
    let mut declared = BTreeSet::new();
    let parent_font_size = parent_values
        .get("fontSize")
        .and_then(|value| match value {
            RValue::Length(LengthValue::Px(px)) => Some(*px),
            RValue::Length(_)
            | RValue::Calculation(_)
            | RValue::Number(_)
            | RValue::Color(_)
            | RValue::Keyword(_)
            | RValue::Tracks(_)
            | RValue::Transforms(_)
            | RValue::Position(_)
            | RValue::Image(_)
            | RValue::TextShadows(_)
            | RValue::FillLayers(_)
            | RValue::NineSlice(_) => None,
        })
        .unwrap_or(env.root_font_size);
    let mut shadow = None;
    // The picture of such an element has its own paint in it.
    let replaced = shared::replaced_element::replaces(node);
    let declarations = || {
        node.get("style")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|declaration| wanted(declaration["property"].as_str().unwrap_or_default()))
            .filter(|declaration| condition_applies(declaration.get("when"), env))
            .map(|declaration| (property_name(declaration), declaration))
            .filter(move |(property, _)| !replaced || shared::replaced_element::applies(property))
    };
    // An `em` counts from the element's own font size, wherever that is declared. Only
    // the font size itself counts from the parent's.
    let (sizes, others): (Vec<_>, Vec<_>) =
        declarations().partition(|(property, _)| property == "fontSize");
    let mut font_size = parent_font_size;
    for (index, (property, declaration)) in sizes.iter().chain(&others).enumerate() {
        if index == sizes.len() {
            font_size = values
                .get("fontSize")
                .and_then(px_length_value)
                .unwrap_or(parent_font_size);
        }
        // Resolve just the winning shadow.
        if property == "textShadow" {
            shadow = Some(*declaration);
            continue;
        }
        let value = declaration.get("value").unwrap_or(&Value::Null);
        let value = decoration::font_thickness(property, value).unwrap_or(value);
        match resolve_style_value(
            &units.settle(property, value, tokens),
            property,
            parent_values,
            tokens,
            env,
            font_size,
            env.width,
            0,
        ) {
            Ok(mut value) => {
                if property == "fontSize" {
                    value = crate::font_size::in_pixels(value, declaration, parent_font_size);
                }
                declared.insert(property.clone());
                values.insert(property.clone(), value);
            }
            Err(render_issue)
                if render_issue.reason == CALCULATION
                    && solved.is_some_and(|placed| {
                        resolved_inset(placed, declaration, env, font_size)
                    }) => {}
            Err(render_issue) => {
                // A failed replacement cannot supply an earlier list to an inheriting child.
                if StyleProperty::deserialize(&declaration["property"])
                    .is_ok_and(StyleProperty::requires_list)
                {
                    values.remove(property);
                    declared.remove(property);
                }
                issues.push(render_issue);
            }
        }
    }
    if let Some(shadow) = shadow {
        let value = shadow.get("value").unwrap_or(&Value::Null);
        match resolve_style_value(
            &units.settle("textShadow", value, tokens),
            "textShadow",
            parent_values,
            tokens,
            env,
            font_size,
            env.width,
            0,
        ) {
            Ok(value) => {
                declared.insert("textShadow".into());
                values.insert("textShadow".into(), value);
            }
            Err(render_issue) => {
                // A failed local shadow still overrides an inherited one.
                values.remove("textShadow");
                issues.push(render_issue);
            }
        }
    }
    for entry in node
        .get("unresolvedStyle")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        issues.push(issue(
            "unmappedStyle",
            entry
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or("unmapped style"),
            entry
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("unresolved style"),
            false,
        ));
    }
    orient_paint_images(&mut values);
    ComputedStyle {
        values,
        issues,
        declared,
    }
}

pub(crate) const INHERITED_PROPERTIES: &[&str] = &[
    "borderCollapse",
    "color",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "letterSpacing",
    "wordSpacing",
    "textShadow",
    "lineHeight",
    "textAlign",
    "textTransform",
    "textUnderlineOffset",
    "textUnderlinePosition",
    "textDecorationSkipInk",
    "whiteSpace",
    "writingDirection",
];

/// Whether a child without its own value uses its parent's.
pub(crate) fn is_inherited(property: &str) -> bool {
    // Every inherited value of every element of a page asks this.
    static INHERITED: LazyLock<HashSet<&str>> = LazyLock::new(|| {
        let simple = SIMPLE_STYLES.iter().filter(|row| row.inherited);
        let own = INHERITED_PROPERTIES.iter().copied();
        own.chain(shared::vector_values::INHERITED)
            .chain(simple.map(|row| row.name))
            .collect()
    });
    INHERITED.contains(property)
}

pub(crate) fn simple_inherited(property: &str) -> bool {
    simple_style(property).is_some_and(|row| row.inherited)
}

/// The row of a simple style by the name of its property.
pub(crate) fn simple_style(property: &str) -> Option<&'static SimpleStyle> {
    static ROWS: LazyLock<HashMap<&str, &SimpleStyle>> =
        LazyLock::new(|| SIMPLE_STYLES.iter().map(|row| (row.name, row)).collect());
    ROWS.get(property).copied()
}

pub(crate) fn document_inherited_values(
    model: &Value,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> BTreeMap<String, RValue> {
    let mut values = BTreeMap::new();
    if dark_page::is_dark(model, env) {
        // CSS Color 4 §6.1: the initial color is `CanvasText`.
        values.insert("color".to_owned(), RValue::Color(dark_page::TEXT));
    }
    for section in ["root", "body"] {
        let parent_values = values.clone();
        let parent_font_size = parent_values
            .get("fontSize")
            .and_then(|value| match value {
                RValue::Length(LengthValue::Px(px)) => Some(*px),
                RValue::Length(_)
                | RValue::Calculation(_)
                | RValue::Number(_)
                | RValue::Color(_)
                | RValue::Keyword(_)
                | RValue::Tracks(_)
                | RValue::Transforms(_)
                | RValue::Position(_)
                | RValue::Image(_)
                | RValue::TextShadows(_)
                | RValue::FillLayers(_)
                | RValue::NineSlice(_) => None,
            })
            .unwrap_or(env.root_font_size);
        for declaration in model
            .get("documentStyle")
            .and_then(|style| style.get(section))
            .and_then(|section| section.get("style"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if !condition_applies(declaration.get("when"), env) {
                continue;
            }
            let property = property_name(declaration);
            if !is_inherited(&property) {
                continue;
            }
            if let Ok(mut value) = resolve_style_value(
                declaration.get("value").unwrap_or(&Value::Null),
                &property,
                &parent_values,
                tokens,
                env,
                parent_font_size,
                env.width,
                0,
            ) {
                if property == "fontSize" {
                    value = crate::font_size::in_pixels(value, declaration, parent_font_size);
                }
                values.insert(property, value);
            }
        }
    }
    values
}

/// Whether the UA sheet styles `node` as a link: `:any-link` matches only an anchor that
/// has an `href` (HTML §4.16.3), and the link role is drawn the same way.
pub(crate) fn is_link(node: &Value) -> bool {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    node.get("role").and_then(Value::as_str) == Some("link")
        || tag.eq_ignore_ascii_case("a")
            && node
                .get("props")
                .is_some_and(|props| props.get("href").is_some())
}

pub(crate) fn apply_ua_defaults(node: &Value, computed: &mut ComputedStyle) {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    if matches!(tag, "button" | "input" | "select" | "textarea")
        && !computed.declared.contains("boxSizing")
    {
        // HTML form controls use border-box sizing in the browser UA stylesheet.
        computed.values.insert(
            "boxSizing".to_owned(),
            RValue::Keyword("border-box".to_owned()),
        );
    }
    if is_link(node) {
        if !computed.declared.contains("color") {
            // WHATWG HTML Rendering §15.3.4: `:link { color: LinkText; }`.
            // The web reference realizes the light-scheme Chromium system color as #0000ee.
            computed
                .values
                .insert("color".to_owned(), RValue::Color(0x0000eeff));
        }
        if !computed.declared.contains("textDecorationLine") {
            // WHATWG HTML Rendering §15.3.4: `:any-link { text-decoration: underline; }`.
            computed.values.insert(
                "textDecorationLine".to_owned(),
                RValue::Keyword("underline".to_owned()),
            );
        }
    }
}

/// Nested `em` lengths depend on the element's own font size, which the painter no longer
/// knows.
pub(crate) fn font_relative_px(value: &Value, font_size: f32) -> Value {
    match value {
        Value::Object(fields) => {
            if fields.get("unit").and_then(Value::as_str) == Some("em")
                && let Some(number) = fields.get("value").and_then(Value::as_f64)
            {
                return serde_json::json!({"value": number * f64::from(font_size), "unit": "px"});
            }
            fields
                .iter()
                .map(|(name, value)| (name.clone(), font_relative_px(value, font_size)))
                .collect()
        }
        Value::Array(items) => items
            .iter()
            .map(|item| font_relative_px(item, font_size))
            .collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

pub(crate) fn collect_tokens(model: &Value) -> BTreeMap<String, Value> {
    model
        .get("tokens")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|token| {
            token
                .get("id")
                .and_then(Value::as_str)
                .map(|id| (id.to_owned(), token.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests;
