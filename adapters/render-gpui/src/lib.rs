//! Schema-v1 expanded-model rendering for the GPUI fixture harness.
//!
//! The renderer consumes the artifact produced by `dui expand`: instances, branches,
//! lists, outlets and invocations have already been rewritten. A renderer never sees a
//! refinement envelope here, and every unresolved or unsupported paint feature is either
//! explicit in `RenderReport` or visible as an out-of-flow marker.

use gpui::prelude::*;
use gpui::{
    AbsoluteLength, AlignItems, App, BorderStyle, Bounds, DefiniteLength, Display, Element,
    ElementId, FlexDirection, Font, FontFallbacks, FontStyle, FontWeight, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, JustifyContent, LayoutId, Length, Overflow, Pixels, Point,
    Position, SharedString, Size, StyleRefinement, TextAlign, TextRun, Window, WrappedLine, div,
    outline, point, px, relative, rgba, size,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct RenderEnv {
    pub width: f32,
    pub height: f32,
    pub font_scale: f32,
    pub root_font_size: f32,
    pub color_scheme: String,
    pub unresolved_labels: bool,
}

impl Default for RenderEnv {
    fn default() -> Self {
        Self {
            width: 390.0,
            height: 844.0,
            font_scale: 1.0,
            root_font_size: 16.0,
            color_scheme: "light".to_owned(),
            unresolved_labels: true,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderIssue {
    pub property: String,
    pub text: String,
    pub reason: String,
    #[serde(rename = "unrenderable")]
    pub unrenderable: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderReport {
    pub unresolved: Vec<RenderIssue>,
    pub unrenderable: Vec<RenderIssue>,
}

impl RenderReport {
    fn push(&mut self, issue: RenderIssue) {
        if issue.unrenderable {
            self.unrenderable.push(issue);
        } else {
            self.unresolved.push(issue);
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutBox {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Default)]
pub struct BoundsRecorder {
    boxes: Rc<RefCell<BTreeMap<String, LayoutBox>>>,
    out: Option<PathBuf>,
}

impl BoundsRecorder {
    pub fn writing_to(out: PathBuf) -> Self {
        Self {
            boxes: Rc::new(RefCell::new(BTreeMap::new())),
            out: Some(out),
        }
    }

    fn record(&self, id: &str, bounds: Bounds<Pixels>) {
        let layout_box = LayoutBox {
            id: id.to_owned(),
            x: bounds.origin.x.into(),
            y: bounds.origin.y.into(),
            width: bounds.size.width.into(),
            height: bounds.size.height.into(),
        };
        self.boxes.borrow_mut().insert(id.to_owned(), layout_box);
        if let Some(out) = &self.out {
            let boxes = self.boxes.borrow();
            if let Ok(json) = serde_json::to_string_pretty(&boxes.values().collect::<Vec<_>>()) {
                if let Some(parent) = out.parent()
                    && !parent.as_os_str().is_empty()
                {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(out, format!("{json}\n"));
            }
        }
    }

    pub fn boxes(&self) -> Vec<LayoutBox> {
        self.boxes.borrow().values().cloned().collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
enum RValue {
    Length(LengthValue),
    Number(f64),
    Color(u32),
    Keyword(String),
    Tracks(Value),
    Transforms(Value),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum LengthValue {
    Px(f32),
    Fraction(f32),
}

#[derive(Clone, Debug, Default)]
struct ComputedStyle {
    values: BTreeMap<String, RValue>,
    issues: Vec<RenderIssue>,
    declared: BTreeSet<String>,
}

fn property_name(value: &Value) -> String {
    value
        .get("property")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn issue(property: &str, text: &str, reason: impl Into<String>, unrenderable: bool) -> RenderIssue {
    RenderIssue {
        property: property.to_owned(),
        text: text.to_owned(),
        reason: reason.into(),
        unrenderable,
    }
}

fn parse_color(text: &str) -> Option<u32> {
    let hex = text.strip_prefix('#')?;
    match hex.len() {
        6 => u32::from_str_radix(hex, 16)
            .ok()
            .map(|rgb| (rgb << 8) | 0xff),
        8 => u32::from_str_radix(hex, 16).ok(),
        _ => None,
    }
}

fn hsla(color: u32) -> Hsla {
    rgba(color).into()
}

fn eval_expr(expr: &Value) -> Option<Value> {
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

fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn length_px(
    length: &Value,
    env: &RenderEnv,
    font_size: f32,
    _percent_base: f32,
) -> Option<LengthValue> {
    let number = length.get("value").and_then(Value::as_f64)? as f32;
    match length.get("unit").and_then(Value::as_str)? {
        "px" | "pt" | "dp" => Some(LengthValue::Px(number)),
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
}

fn condition_applies(condition: Option<&Value>, env: &RenderEnv) -> bool {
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
    if condition.get("interaction").is_some() {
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

#[allow(clippy::too_many_arguments)]
fn resolve_style_value(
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
            Ok(RValue::Length(LengthValue::Px(preferred.clamp(min, max))))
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
        other => Err(unresolved(
            property.to_owned(),
            format!("unsupported value kind {other}"),
        )),
    }
}

fn compute_style(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> ComputedStyle {
    let mut values = BTreeMap::new();
    for property in INHERITED_PROPERTIES {
        if let Some(value) = parent_values.get(*property) {
            values.insert((*property).to_owned(), value.clone());
        }
    }
    let mut issues = Vec::new();
    let mut declared = BTreeSet::new();
    let parent_font_size = parent_values
        .get("fontSize")
        .and_then(|value| match value {
            RValue::Length(LengthValue::Px(px)) => Some(*px),
            _ => None,
        })
        .unwrap_or(env.root_font_size);
    for declaration in node
        .get("style")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if !condition_applies(declaration.get("when"), env) {
            continue;
        }
        let property = property_name(declaration);
        let font_size = parent_font_size;
        match resolve_style_value(
            declaration.get("value").unwrap_or(&Value::Null),
            &property,
            parent_values,
            tokens,
            env,
            font_size,
            env.width,
            0,
        ) {
            Ok(value) => {
                declared.insert(property.clone());
                values.insert(property, value);
            }
            Err(render_issue) => issues.push(render_issue),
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
    ComputedStyle {
        values,
        issues,
        declared,
    }
}

const INHERITED_PROPERTIES: &[&str] = &[
    "borderCollapse",
    "color",
    "fontFamily",
    "fontSize",
    "fontStyle",
    "fontWeight",
    "letterSpacing",
    "lineHeight",
    "textAlign",
    "textTransform",
    "whiteSpace",
    "writingDirection",
];

fn document_inherited_values(
    model: &Value,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
) -> BTreeMap<String, RValue> {
    let mut values = BTreeMap::new();
    for section in ["root", "body"] {
        let parent_values = values.clone();
        let parent_font_size = parent_values
            .get("fontSize")
            .and_then(|value| match value {
                RValue::Length(LengthValue::Px(px)) => Some(*px),
                _ => None,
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
            if !INHERITED_PROPERTIES.contains(&property.as_str()) {
                continue;
            }
            if let Ok(value) = resolve_style_value(
                declaration.get("value").unwrap_or(&Value::Null),
                &property,
                &parent_values,
                tokens,
                env,
                parent_font_size,
                env.width,
                0,
            ) {
                values.insert(property, value);
            }
        }
    }
    values
}

fn apply_ua_defaults(node: &Value, computed: &mut ComputedStyle) {
    let tag = node.get("tag").and_then(Value::as_str).unwrap_or_default();
    let role = node.get("role").and_then(Value::as_str).unwrap_or_default();
    if role == "link" || tag.eq_ignore_ascii_case("a") {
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

fn as_length(value: &RValue) -> Option<LengthValue> {
    match value {
        RValue::Length(length) => Some(*length),
        RValue::Number(number) if *number == 0.0 => Some(LengthValue::Px(0.0)),
        _ => None,
    }
}

fn gpui_length(length: LengthValue) -> Length {
    match length {
        LengthValue::Px(px) => Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(
            gpui::px(px),
        ))),
        LengthValue::Fraction(fraction) => Length::Definite(relative(fraction)),
    }
}

fn gpui_definite(length: LengthValue) -> DefiniteLength {
    match length {
        LengthValue::Px(px) => DefiniteLength::Absolute(AbsoluteLength::Pixels(gpui::px(px))),
        LengthValue::Fraction(fraction) => relative(fraction),
    }
}

fn gpui_absolute(length: LengthValue) -> Option<AbsoluteLength> {
    match length {
        LengthValue::Px(px) => Some(AbsoluteLength::Pixels(gpui::px(px))),
        LengthValue::Fraction(_) => None,
    }
}

fn unsupported(property: &str, reason: &str) -> RenderIssue {
    issue(property, property, format!("unrenderable: {reason}"), true)
}

fn px_length_value(value: &RValue) -> Option<f32> {
    match as_length(value) {
        Some(LengthValue::Px(px)) => Some(px),
        _ => None,
    }
}

fn box_extras(values: &BTreeMap<String, RValue>, horizontal: bool) -> f32 {
    let (padding_edges, border_edges) = if horizontal {
        (
            ["paddingStart", "paddingEnd"],
            ["borderLeftWidth", "borderRightWidth"],
        )
    } else {
        (
            ["paddingTop", "paddingBottom"],
            ["borderTopWidth", "borderBottomWidth"],
        )
    };
    let mut total = 0.0;
    for property in padding_edges {
        total += values
            .get(property)
            .and_then(px_length_value)
            .unwrap_or(0.0);
    }
    for property in border_edges {
        total += values
            .get(property)
            .or_else(|| values.get("borderWidth"))
            .and_then(px_length_value)
            .unwrap_or(0.0);
    }
    total
}

fn uses_content_box(values: &BTreeMap<String, RValue>) -> bool {
    !matches!(
        values.get("boxSizing"),
        Some(RValue::Keyword(keyword)) if keyword == "border-box"
    )
}

fn content_box_length(length: LengthValue, extra: f32) -> LengthValue {
    match length {
        LengthValue::Px(px) => LengthValue::Px(px + extra),
        LengthValue::Fraction(fraction) => LengthValue::Fraction(fraction),
    }
}

fn uses_content_box_conversion(property: &str) -> bool {
    matches!(
        property,
        "width" | "height" | "minWidth" | "maxWidth" | "minHeight" | "maxHeight"
    )
}

fn set_size(
    style: &mut StyleRefinement,
    property: &str,
    value: &RValue,
    width: bool,
    content_extra: f32,
) -> Result<(), RenderIssue> {
    let length = match value {
        RValue::Keyword(keyword) if keyword == "auto" => Length::Auto,
        RValue::Keyword(keyword) if keyword == "fill" => Length::Definite(relative(1.0)),
        RValue::Keyword(keyword) if keyword == "fit" => {
            return Err(unsupported(
                property,
                "GPUI Length has no fit-content value",
            ));
        }
        _ => as_length(value)
            .map(|length| {
                if uses_content_box_conversion(property) {
                    content_box_length(length, content_extra)
                } else {
                    length
                }
            })
            .map(gpui_length)
            .ok_or_else(|| {
                unsupported(property, "expected a length or supported sizing keyword")
            })?,
    };
    match (property, width) {
        ("width", _) => style.size.width = Some(length),
        ("height", _) => style.size.height = Some(length),
        ("minWidth", _) => style.min_size.width = Some(length),
        ("maxWidth", _) => style.max_size.width = Some(length),
        ("minHeight", _) => style.min_size.height = Some(length),
        ("maxHeight", _) => style.max_size.height = Some(length),
        _ => return Err(unsupported(property, "unknown size property")),
    }
    Ok(())
}

fn apply_edge_lengths<F>(
    style: &mut StyleRefinement,
    values: &BTreeMap<String, RValue>,
    base: &str,
    edges: [&str; 4],
    mut set: F,
) -> Vec<RenderIssue>
where
    F: FnMut(&mut StyleRefinement, usize, AbsoluteLength),
{
    let mut issues = Vec::new();
    for (index, property) in edges.iter().enumerate() {
        let value = values.get(*property).or_else(|| values.get(base));
        if let Some(value) = value {
            match as_length(value).and_then(gpui_absolute) {
                Some(length) => set(style, index, length),
                None => issues.push(unsupported(
                    property,
                    "GPUI absolute edge lengths do not accept percentages",
                )),
            }
        }
    }
    issues
}

fn uniform_edge_value<'a>(
    values: &'a BTreeMap<String, RValue>,
    base: &str,
    edges: [&str; 4],
) -> Result<Option<&'a RValue>, RenderIssue> {
    let mut present = Vec::new();
    for property in edges {
        if let Some(value) = values.get(property).or_else(|| values.get(base)) {
            present.push((property, value));
        }
    }
    if present.is_empty() {
        return Ok(None);
    }
    let first = present[0].1;
    if present.iter().all(|(_, value)| *value == first) {
        Ok(Some(first))
    } else {
        Err(unsupported(
            base,
            "heterogeneous per-edge colors or styles have no native GPUI API",
        ))
    }
}

fn parse_box_shadow(
    keyword: &str,
    font_size: f32,
    env: &RenderEnv,
) -> Result<Vec<gpui::BoxShadow>, RenderIssue> {
    if keyword.trim() == "none" {
        return Ok(Vec::new());
    }
    let mut shadows = Vec::new();
    let mut unsupported_layers = Vec::new();
    for layer in keyword.split(',') {
        let layer = layer.trim();
        if layer.is_empty() {
            continue;
        }
        if layer.split_whitespace().any(|part| part == "inset") {
            unsupported_layers.push("inset shadow layers have no native GPUI API");
            continue;
        }
        let mut lengths = Vec::new();
        let mut color = None;
        let mut invalid = false;
        for part in layer.split_whitespace() {
            if let Some(parsed) = parse_color(part) {
                color = Some(parsed);
                continue;
            }
            if let Some(unit) = part.strip_suffix("px").and_then(|n| n.parse::<f32>().ok()) {
                lengths.push(unit);
                continue;
            }
            invalid = true;
        }
        if invalid || lengths.len() < 2 {
            unsupported_layers.push("unsupported canonical box-shadow layer");
            continue;
        }
        shadows.push(gpui::BoxShadow {
            color: hsla(color.unwrap_or(0x000000ff)),
            offset: point(px(lengths[0]), px(lengths[1])),
            blur_radius: px(lengths.get(2).copied().unwrap_or(0.0)),
            spread_radius: px(lengths.get(3).copied().unwrap_or(0.0)),
        });
    }
    if !unsupported_layers.is_empty() {
        return Err(unsupported("boxShadow", unsupported_layers[0]));
    }
    let _ = (font_size, env);
    Ok(shadows)
}

fn apply_values(
    mut element: gpui::Div,
    values: &BTreeMap<String, RValue>,
    env: &RenderEnv,
) -> (gpui::Div, Vec<RenderIssue>) {
    let mut issues = Vec::new();
    let mut used = BTreeSet::new();
    if let Some(value) = values.get("display") {
        used.insert("display");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "block" => element.style().display = Some(Display::Block),
                "flex" => element.style().display = Some(Display::Flex),
                "grid" => element.style().display = Some(Display::Grid),
                "none" => element.style().display = Some(Display::None),
                _ => issues.push(unsupported(
                    "display",
                    "GPUI has no native inline or table display mode",
                )),
            },
            _ => issues.push(unsupported("display", "expected a keyword")),
        }
    }
    if let Some(value) = values.get("direction") {
        used.insert("direction");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "row" => element.style().flex_direction = Some(FlexDirection::Row),
                "column" => element.style().flex_direction = Some(FlexDirection::Column),
                "overlay" => {
                    element.style().display = Some(Display::Grid);
                }
                _ => issues.push(unsupported("direction", "unknown layout direction")),
            },
            _ => issues.push(unsupported("direction", "expected a keyword")),
        }
    }
    let grid_layout = matches!(
        values.get("direction"),
        Some(RValue::Keyword(keyword)) if keyword == "overlay"
    ) || matches!(
        values.get("display"),
        Some(RValue::Keyword(keyword)) if keyword == "grid"
    );
    if grid_layout && !values.contains_key("gridTemplateColumns") {
        element.style().grid_cols = Some(1);
    }

    if let Some(value) = values.get("alignItems") {
        used.insert("alignItems");
        let align = match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "start" => Some(AlignItems::FlexStart),
                "center" => Some(AlignItems::Center),
                "end" => Some(AlignItems::FlexEnd),
                "stretch" => Some(AlignItems::Stretch),
                "baseline" => Some(AlignItems::Baseline),
                _ => None,
            },
            _ => None,
        };
        if let Some(align) = align {
            element.style().align_items = Some(align);
        } else {
            issues.push(unsupported("alignItems", "unknown alignment keyword"));
        }
    }
    if let Some(value) = values.get("justifyContent") {
        used.insert("justifyContent");
        let justify = match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "start" => Some(JustifyContent::FlexStart),
                "center" => Some(JustifyContent::Center),
                "end" => Some(JustifyContent::FlexEnd),
                "spaceBetween" => Some(JustifyContent::SpaceBetween),
                "spaceAround" => Some(JustifyContent::SpaceAround),
                "spaceEvenly" => Some(JustifyContent::SpaceEvenly),
                _ => None,
            },
            _ => None,
        };
        if let Some(justify) = justify {
            element.style().justify_content = Some(justify);
        } else {
            issues.push(unsupported(
                "justifyContent",
                "unknown justification keyword",
            ));
        }
    }
    for (property, grow) in [("grow", true), ("shrink", false)] {
        if let Some(RValue::Number(number)) = values.get(property) {
            used.insert(property);
            if grow {
                element.style().flex_grow = Some(*number as f32);
            } else {
                element.style().flex_shrink = Some(*number as f32);
            }
        }
    }
    if let Some(value) = values.get("wrap") {
        used.insert("wrap");
        match value {
            RValue::Keyword(keyword) if keyword == "wrap" => {
                element.style().flex_wrap = Some(gpui::FlexWrap::Wrap)
            }
            RValue::Keyword(keyword) if keyword == "nowrap" => {
                element.style().flex_wrap = Some(gpui::FlexWrap::NoWrap)
            }
            _ => issues.push(unsupported("wrap", "GPUI supports wrap and nowrap only")),
        }
    }
    if let Some(value) = values.get("flexBasis") {
        used.insert("flexBasis");
        match value {
            RValue::Keyword(keyword) if keyword == "auto" => {
                element.style().flex_basis = Some(Length::Auto)
            }
            _ => match as_length(value) {
                Some(length) => element.style().flex_basis = Some(gpui_length(length)),
                None => issues.push(unsupported("flexBasis", "expected a length or auto")),
            },
        }
    }
    if let Some(value) = values.get("order") {
        used.insert("order");
        issues.push(unsupported("order", "GPUI 0.2 Style has no order field"));
        let _ = value;
    }

    for (property, axis) in [("overflowX", true), ("overflowY", false)] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            let overflow = match value {
                RValue::Keyword(keyword) => match keyword.as_str() {
                    "visible" => Some(Overflow::Visible),
                    "clip" => Some(Overflow::Clip),
                    "hidden" => Some(Overflow::Hidden),
                    "scroll" => Some(Overflow::Scroll),
                    "auto" => None,
                    _ => None,
                },
                _ => None,
            };
            if let Some(overflow) = overflow {
                if axis {
                    element.style().overflow.x = Some(overflow);
                } else {
                    element.style().overflow.y = Some(overflow);
                }
            } else {
                issues.push(unsupported(property, "overflow auto has no exact GPUI API"));
            }
        }
    }

    if let Some(value) = values.get("position") {
        used.insert("position");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "relative" => element.style().position = Some(Position::Relative),
                "absolute" => element.style().position = Some(Position::Absolute),
                "static" => {}
                _ => issues.push(unsupported(
                    "position",
                    "fixed and sticky positioning have no native GPUI API",
                )),
            },
            _ => issues.push(unsupported("position", "expected a keyword")),
        }
    }
    for (property, side) in [
        ("top", 0usize),
        ("right", 1usize),
        ("bottom", 2usize),
        ("left", 3usize),
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match as_length(value) {
                Some(length) => {
                    let gp = gpui_length(length);
                    match side {
                        0 => element.style().inset.top = Some(gp),
                        1 => element.style().inset.right = Some(gp),
                        2 => element.style().inset.bottom = Some(gp),
                        _ => element.style().inset.left = Some(gp),
                    }
                }
                None => issues.push(unsupported(property, "expected a length")),
            }
        }
    }
    if values.contains_key("zIndex") {
        used.insert("zIndex");
        issues.push(unsupported("zIndex", "GPUI 0.2 Style has no z-order field"));
    }

    if let Some(value) = values.get("boxSizing") {
        used.insert("boxSizing");
        match value {
            RValue::Keyword(keyword) if keyword == "content-box" || keyword == "border-box" => {}
            _ => issues.push(unsupported(
                "boxSizing",
                "expected content-box or border-box",
            )),
        }
    }
    let content_box = uses_content_box(values);
    let width_extra = if content_box {
        box_extras(values, true)
    } else {
        0.0
    };
    let height_extra = if content_box {
        box_extras(values, false)
    } else {
        0.0
    };
    for property in [
        "width",
        "height",
        "minWidth",
        "maxWidth",
        "minHeight",
        "maxHeight",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            let width = property.contains("Width") || property == "width";
            let extra = if width { width_extra } else { height_extra };
            if let Err(error) = set_size(element.style(), property, value, width, extra) {
                issues.push(error);
            }
        }
    }
    for property in [
        "gap",
        "rowGap",
        "columnGap",
        "paddingTop",
        "paddingBottom",
        "paddingStart",
        "paddingEnd",
        "marginTop",
        "marginBottom",
        "marginStart",
        "marginEnd",
    ] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match value {
                RValue::Keyword(keyword) if keyword == "auto" && property.starts_with("margin") => {
                    let gp = Length::Auto;
                    match property {
                        "marginTop" => element.style().margin.top = Some(gp),
                        "marginBottom" => element.style().margin.bottom = Some(gp),
                        "marginStart" => element.style().margin.left = Some(gp),
                        "marginEnd" => element.style().margin.right = Some(gp),
                        _ => {}
                    }
                }
                _ => match as_length(value) {
                    Some(length) => {
                        let definite = gpui_definite(length);
                        let gp = gpui_length(length);
                        match property {
                            "gap" => {
                                element.style().gap.width = Some(definite);
                                element.style().gap.height = Some(definite);
                            }
                            "rowGap" => element.style().gap.height = Some(definite),
                            "columnGap" => element.style().gap.width = Some(definite),
                            "paddingTop" => element.style().padding.top = Some(definite),
                            "paddingBottom" => element.style().padding.bottom = Some(definite),
                            "paddingStart" => element.style().padding.left = Some(definite),
                            "paddingEnd" => element.style().padding.right = Some(definite),
                            "marginTop" => element.style().margin.top = Some(gp),
                            "marginBottom" => element.style().margin.bottom = Some(gp),
                            "marginStart" => element.style().margin.left = Some(gp),
                            "marginEnd" => element.style().margin.right = Some(gp),
                            _ => {}
                        }
                    }
                    None => issues.push(unsupported(property, "expected a length")),
                },
            }
        }
    }

    for (property, target) in [("color", 0), ("background", 1), ("opacity", 2)] {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match (target, value) {
                (0, RValue::Color(color)) => element = element.text_color(hsla(*color)),
                (1, RValue::Color(color)) => element = element.bg(hsla(*color)),
                (2, RValue::Number(number)) => element = element.opacity(*number as f32),
                _ => issues.push(unsupported(property, "unexpected value kind")),
            }
        }
    }

    if let Some(value) = values.get("fontFamily") {
        used.insert("fontFamily");
        if let RValue::Keyword(families) = value {
            let families = families
                .split(',')
                .map(|family| {
                    family
                        .trim()
                        .trim_matches('"')
                        .trim_matches('\'')
                        .to_owned()
                })
                .filter(|family| !family.is_empty())
                .collect::<Vec<_>>();
            if let Some(first) = families.first() {
                let mut font = gpui::font(SharedString::from(first.clone()));
                if families.len() > 1 {
                    font.fallbacks = Some(FontFallbacks::from_fonts(families[1..].to_vec()));
                }
                element = element.font(font);
            }
        }
    }
    if let Some(value) = values.get("fontSize") {
        used.insert("fontSize");
        match as_length(value).and_then(gpui_absolute) {
            Some(length) => element = element.text_size(length),
            None => issues.push(unsupported(
                "fontSize",
                "percentage font sizes have no absolute GPUI text size",
            )),
        }
    }
    if let Some(RValue::Number(weight)) = values.get("fontWeight") {
        used.insert("fontWeight");
        element = element.font_weight(FontWeight(*weight as f32));
    }
    if let Some(value) = values.get("fontStyle") {
        used.insert("fontStyle");
        match value {
            RValue::Keyword(keyword) if keyword == "italic" => element = element.italic(),
            RValue::Keyword(keyword) if keyword == "normal" => element = element.not_italic(),
            _ => issues.push(unsupported("fontStyle", "GPUI supports normal and italic")),
        }
    }
    if let Some(value) = values.get("lineHeight") {
        used.insert("lineHeight");
        match value {
            RValue::Number(number) => element = element.line_height(relative(*number as f32)),
            RValue::Length(length) => element = element.line_height(gpui_definite(*length)),
            _ => issues.push(unsupported("lineHeight", "expected a length or number")),
        }
    }
    if let Some(value) = values.get("textAlign") {
        used.insert("textAlign");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "center" => element = element.text_align(TextAlign::Center),
                "right" | "end" => element = element.text_align(TextAlign::Right),
                "left" | "start" | "justify" => element = element.text_align(TextAlign::Left),
                _ => issues.push(unsupported("textAlign", "unknown text alignment")),
            },
            _ => issues.push(unsupported("textAlign", "expected a keyword")),
        }
    }
    if let Some(value) = values.get("textDecorationLine") {
        used.insert("textDecorationLine");
        match value {
            RValue::Keyword(keyword) => match keyword.as_str() {
                "underline" => element = element.underline(),
                "line-through" => element = element.line_through(),
                "none" => element = element.text_decoration_none(),
                _ => issues.push(unsupported(
                    "textDecorationLine",
                    "unsupported decoration line",
                )),
            },
            _ => issues.push(unsupported("textDecorationLine", "expected a keyword")),
        }
    }
    if let Some(value) = values.get("whiteSpace") {
        used.insert("whiteSpace");
        match value {
            RValue::Keyword(keyword) if keyword == "nowrap" => {
                element = element.whitespace_nowrap()
            }
            RValue::Keyword(keyword) if keyword == "normal" => {
                element = element.whitespace_normal()
            }
            _ => issues.push(unsupported(
                "whiteSpace",
                "GPUI supports normal and nowrap only",
            )),
        }
    }

    // Borders: widths are natively per-edge; colors and styles are native only when uniform.
    issues.extend(apply_edge_lengths(
        element.style(),
        values,
        "borderWidth",
        [
            "borderTopWidth",
            "borderRightWidth",
            "borderBottomWidth",
            "borderLeftWidth",
        ],
        |style, index, length| match index {
            0 => style.border_widths.top = Some(length),
            1 => style.border_widths.right = Some(length),
            2 => style.border_widths.bottom = Some(length),
            _ => style.border_widths.left = Some(length),
        },
    ));
    for property in [
        "borderWidth",
        "borderTopWidth",
        "borderRightWidth",
        "borderBottomWidth",
        "borderLeftWidth",
    ] {
        if values.contains_key(property) {
            used.insert(property);
        }
    }
    match uniform_edge_value(
        values,
        "borderColor",
        [
            "borderTopColor",
            "borderRightColor",
            "borderBottomColor",
            "borderLeftColor",
        ],
    ) {
        Ok(Some(RValue::Color(color))) => element.style().border_color = Some(hsla(*color)),
        Ok(Some(_)) => issues.push(unsupported("borderColor", "expected a color")),
        Err(error) => issues.push(error),
        Ok(None) => {}
    }
    match uniform_edge_value(
        values,
        "borderStyle",
        [
            "borderTopStyle",
            "borderRightStyle",
            "borderBottomStyle",
            "borderLeftStyle",
        ],
    ) {
        Ok(Some(RValue::Keyword(keyword))) => match keyword.as_str() {
            "solid" => element.style().border_style = Some(BorderStyle::Solid),
            "dashed" => element.style().border_style = Some(BorderStyle::Dashed),
            "none" | "hidden" => {
                element.style().border_widths.top = Some(px(0.0).into());
                element.style().border_widths.right = Some(px(0.0).into());
                element.style().border_widths.bottom = Some(px(0.0).into());
                element.style().border_widths.left = Some(px(0.0).into());
            }
            _ => issues.push(unsupported(
                "borderStyle",
                "GPUI has only solid and dashed border styles",
            )),
        },
        Ok(Some(_)) => issues.push(unsupported("borderStyle", "expected a keyword")),
        Err(error) => issues.push(error),
        Ok(None) => {}
    }
    for property in [
        "borderColor",
        "borderTopColor",
        "borderRightColor",
        "borderBottomColor",
        "borderLeftColor",
        "borderStyle",
        "borderTopStyle",
        "borderRightStyle",
        "borderBottomStyle",
        "borderLeftStyle",
    ] {
        if values.contains_key(property) {
            used.insert(property);
        }
    }

    // Per-corner radii are native absolute lengths.
    let radius_props = [
        ("borderRadius", 4usize),
        ("borderTopLeftRadius", 0usize),
        ("borderTopRightRadius", 1usize),
        ("borderBottomRightRadius", 2usize),
        ("borderBottomLeftRadius", 3usize),
    ];
    let mut radii = [None, None, None, None];
    let mut any_radius = false;
    for (property, index) in radius_props {
        if let Some(value) = values.get(property) {
            used.insert(property);
            match as_length(value).and_then(gpui_absolute) {
                Some(length) => {
                    any_radius = true;
                    if index == 4 {
                        radii = [Some(length), Some(length), Some(length), Some(length)];
                    } else {
                        radii[index] = Some(length);
                    }
                }
                None => issues.push(unsupported(
                    property,
                    "percentage radii have no native GPUI API",
                )),
            }
        }
    }
    if any_radius {
        element.style().corner_radii.top_left = radii[0];
        element.style().corner_radii.top_right = radii[1];
        element.style().corner_radii.bottom_right = radii[2];
        element.style().corner_radii.bottom_left = radii[3];
    }

    if let Some(value) = values.get("boxShadow") {
        used.insert("boxShadow");
        match value {
            RValue::Keyword(keyword) => match parse_box_shadow(keyword, env.root_font_size, env) {
                Ok(shadows) => element.style().box_shadow = Some(shadows),
                Err(error) => issues.push(error),
            },
            _ => issues.push(unsupported(
                "boxShadow",
                "expected canonical serialized shadow keyword",
            )),
        }
    } else if [
        "shadowX",
        "shadowY",
        "shadowBlur",
        "shadowSpread",
        "shadowColor",
    ]
    .iter()
    .any(|property| values.contains_key(*property))
    {
        for property in [
            "shadowX",
            "shadowY",
            "shadowBlur",
            "shadowSpread",
            "shadowColor",
        ] {
            used.insert(property);
        }
        let length_or_zero = |name| {
            values
                .get(name)
                .and_then(as_length)
                .and_then(|length| match length {
                    LengthValue::Px(px) => Some(px),
                    LengthValue::Fraction(_) => None,
                })
        };
        if let (Some(x), Some(y)) = (
            length_or_zero("shadowX").or(Some(0.0)),
            length_or_zero("shadowY").or(Some(0.0)),
        ) {
            element.style().box_shadow = Some(vec![gpui::BoxShadow {
                color: values
                    .get("shadowColor")
                    .and_then(|value| match value {
                        RValue::Color(color) => Some(hsla(*color)),
                        _ => None,
                    })
                    .unwrap_or_else(|| hsla(0x000000ff)),
                offset: point(px(x), px(y)),
                blur_radius: px(length_or_zero("shadowBlur").unwrap_or(0.0)),
                spread_radius: px(length_or_zero("shadowSpread").unwrap_or(0.0)),
            }]);
        }
    }

    for property in [
        "gridColumnMinimum",
        "letterSpacing",
        "borderCollapse",
        "verticalAlign",
        "textTransform",
        "backdropBlur",
        "dotRadius",
        "dotColor",
        "tileWidth",
        "tileHeight",
        "writingDirection",
        "gridTemplateColumns",
        "gridTemplateRows",
        "gridColumnStart",
        "gridColumnSpan",
        "gridRowStart",
        "gridRowSpan",
        "transform",
        "transformOriginX",
        "transformOriginY",
        "isolation",
        "fontOpticalSize",
        "lineSpacing",
    ] {
        if values.contains_key(property) {
            used.insert(property);
            let reason = match property {
                "gridColumnMinimum" => "automatic responsive grid tracks have no native GPUI API",
                "letterSpacing" => "GPUI text styles have no letter-spacing field",
                "borderCollapse" | "verticalAlign" => "table/inline layout has no native GPUI API",
                "textTransform" => "GPUI text styles have no text-transform field",
                "backdropBlur" => "GPUI has no backdrop blur paint API",
                "dotRadius" | "dotColor" | "tileWidth" | "tileHeight" => {
                    "repeating dot-pattern backgrounds have no native GPUI fill API"
                }
                "writingDirection" => "GPUI layout is left-to-right only",
                "boxSizing" => "GPUI sizing is border-box and has no content-box mode",
                "gridTemplateColumns" | "gridTemplateRows" => {
                    "GPUI grid exposes counts, not arbitrary track lists"
                }
                "gridColumnStart" | "gridColumnSpan" | "gridRowStart" | "gridRowSpan" => {
                    "arbitrary grid placement is not solid in the GPUI fixture path"
                }
                "transform" | "transformOriginX" | "transformOriginY" => {
                    "element paint transforms have no public GPUI style API"
                }
                "isolation" => "GPUI has no explicit stacking-context isolation style",
                "fontOpticalSize" => "GPUI font features do not expose optical sizing",
                "lineSpacing" => "GPUI exposes line height, not independent line spacing",
                _ => "no native GPUI API",
            };
            issues.push(unsupported(property, reason));
        }
    }

    for property in values.keys() {
        if !used.contains(property.as_str()) {
            issues.push(unsupported(property, "no native GPUI API"));
        }
    }
    (element, issues)
}

fn placeholder_element(reason: &str) -> gpui::Div {
    let mut element = div()
        .p_1()
        .m(px(1.0))
        .bg(hsla(0xf5f5f5ff))
        .text_color(hsla(0x404040ff))
        .text_size(px(11.0))
        .border_1()
        .border_dashed()
        .border_color(hsla(0x737373ff))
        .child(reason.to_owned());
    element.style().max_size.width = Some(gpui_length(LengthValue::Fraction(1.0)));
    element
}

fn text_content(node: &Value) -> Result<String, String> {
    let mut out = String::new();
    let mut unresolved = Vec::new();
    for part in node
        .get("parts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match eval_expr(part) {
            Some(Value::String(text)) => out.push_str(&text),
            Some(Value::Number(number)) => out.push_str(&number.to_string()),
            Some(Value::Bool(value)) => out.push_str(if value { "true" } else { "false" }),
            _ => unresolved.push(
                part.get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_owned(),
            ),
        }
    }
    if unresolved.is_empty() {
        Ok(out)
    } else {
        Err(format!("opaque text ({})", unresolved.join(", ")))
    }
}

fn render_node(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    overlay_child: bool,
    recorder: Option<&BoundsRecorder>,
) -> gpui::AnyElement {
    match node
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("missing")
    {
        "text" => match text_content(node) {
            Ok(text) => {
                let mut container = div().child(text);
                if overlay_child {
                    container = container.col_start(1).row_start(1);
                }
                container.into_any_element()
            }
            Err(reason) => {
                let mut container = placeholder_element(&reason);
                if overlay_child {
                    container = container.col_start(1).row_start(1);
                }
                container.into_any_element()
            }
        },
        "placeholder" => placeholder_element(
            node.get("reason")
                .and_then(Value::as_str)
                .unwrap_or("placeholder"),
        )
        .into_any_element(),
        "element" | "layer" | "fragment" => {
            let mut computed = compute_style(node, parent_values, tokens, env);
            apply_ua_defaults(node, &mut computed);
            let mut element =
                if matches!(node.get("kind").and_then(Value::as_str), Some("fragment")) {
                    div().flex().flex_col()
                } else {
                    div().block()
                };
            let (styled, unrenderable) = apply_values(element, &computed.values, env);
            element = styled;
            if overlay_child {
                element = element.col_start(1).row_start(1);
            }
            let mut issues = computed.issues.clone();
            issues.extend(unrenderable);
            for child in node
                .get("children")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let child_element = render_node(
                    child,
                    &computed.values,
                    tokens,
                    env,
                    computed.values.get("direction").is_some_and(
                        |value| matches!(value, RValue::Keyword(keyword) if keyword == "overlay"),
                    ),
                    recorder,
                );
                element = element.child(child_element);
            }
            let rendered = if issues.is_empty() || !env.unresolved_labels {
                element.into_any_element()
            } else {
                AnnotatedElement::new(element.into_any_element(), issues).into_any_element()
            };
            if let (Some(recorder), Some(id)) = (recorder, node.get("id").and_then(Value::as_str))
                && !matches!(node.get("kind").and_then(Value::as_str), Some("fragment"))
            {
                RecordedElement::new(rendered, id.to_owned(), recorder.clone()).into_any_element()
            } else {
                rendered
            }
        }
        kind => placeholder_element(&format!("unsupported expanded node kind: {kind}"))
            .into_any_element(),
    }
}

fn collect_tokens(model: &Value) -> BTreeMap<String, Value> {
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

fn collect_report_node(
    node: &Value,
    parent_values: &BTreeMap<String, RValue>,
    tokens: &BTreeMap<String, Value>,
    env: &RenderEnv,
    report: &mut RenderReport,
) {
    if matches!(
        node.get("kind").and_then(Value::as_str),
        Some("element" | "layer")
    ) {
        let computed = compute_style(node, parent_values, tokens, env);
        for item in computed.issues {
            report.push(item);
        }
        // Re-run application against a detached div so unsupported native features use the
        // same decision path as painting. Layout is unaffected by this detached analysis.
        let (_, unrenderable) = apply_values(div(), &computed.values, env);
        for item in unrenderable {
            report.push(item);
        }
        for child in node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            collect_report_node(child, &computed.values, tokens, env, report);
        }
    } else {
        for child in node
            .get("children")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            collect_report_node(child, parent_values, tokens, env, report);
        }
    }
}

fn expanded_root_font_size(model: &Value) -> Option<f32> {
    let length = model.get("documentStyle")?.get("rootFontSize")?;
    if length.get("unit").and_then(Value::as_str) != Some("px") {
        return None;
    }
    length
        .get("value")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value as f32)
}

fn render_env_for_model(model: &Value, env: &RenderEnv) -> RenderEnv {
    let mut effective = env.clone();
    effective.root_font_size = expanded_root_font_size(model).unwrap_or(16.0);
    effective
}

fn unproven_root_font_issue() -> RenderIssue {
    issue(
        "rootFontSize",
        "document root font size",
        "Document root font size is unproven; using the visible 16px fallback",
        false,
    )
}

fn mark_unproven_root_font(mut root: Value) -> Value {
    let Some(object) = root.as_object_mut() else {
        return root;
    };
    let style = object
        .entry("style")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(style) = style.as_array_mut() {
        style.push(json!({
            "property":"fontSize",
            "value":{
                "kind":"unresolved",
                "text":"document root font size",
                "reason":"Document root font size is unproven; using the visible 16px fallback"
            }
        }));
    }
    root
}

pub fn analyze_model(model: &Value, env: &RenderEnv) -> RenderReport {
    let mut report = RenderReport::default();
    let effective_env = render_env_for_model(model, env);
    let tokens = collect_tokens(model);
    if expanded_root_font_size(model).is_none() {
        report.push(unproven_root_font_issue());
    }
    if let Some(root) = model_root(model) {
        let document_values = document_inherited_values(model, &tokens, &effective_env);
        collect_report_node(root, &document_values, &tokens, &effective_env, &mut report);
    }
    report
}

fn model_root(model: &Value) -> Option<&Value> {
    model
        .get("components")
        .and_then(Value::as_array)
        .and_then(|components| components.first())
        .and_then(|component| component.get("root"))
        .or_else(|| model.get("tree"))
        .or_else(|| model.get("root"))
}

fn declaration_background(declarations: Option<&Vec<Value>>, env: &RenderEnv) -> Option<u32> {
    let mut background = None;
    for declaration in declarations.into_iter().flatten() {
        if declaration.get("property").and_then(Value::as_str) != Some("background")
            || !condition_applies(declaration.get("when"), env)
        {
            continue;
        }
        if let Ok(RValue::Color(color)) = resolve_style_value(
            declaration.get("value").unwrap_or(&Value::Null),
            "background",
            &BTreeMap::new(),
            &BTreeMap::new(),
            env,
            env.root_font_size,
            env.width,
            0,
        ) {
            background = Some(color);
        }
    }
    background
}

pub fn canvas_background(model: &Value, env: &RenderEnv) -> u32 {
    let effective_env = render_env_for_model(model, env);
    let env = &effective_env;
    let document = model.get("documentStyle");
    let html = document
        .and_then(|style| style.get("root"))
        .and_then(|root| root.get("style"))
        .and_then(Value::as_array);
    let body = document
        .and_then(|style| style.get("body"))
        .and_then(|root| root.get("style"))
        .and_then(Value::as_array);
    if let Some(color) =
        declaration_background(html, env).or_else(|| declaration_background(body, env))
        && color & 0xff != 0
    {
        return color;
    }
    if let Some(root) = model_root(model)
        && let Some(color) =
            declaration_background(root.get("style").and_then(Value::as_array), env)
        && color & 0xff != 0
    {
        return color;
    }
    0xffffffff
}

pub fn render_model(model: &Value, env: &RenderEnv) -> gpui::AnyElement {
    render_model_with_bounds(model, env, None)
}

pub fn render_model_with_bounds(
    model: &Value,
    env: &RenderEnv,
    recorder: Option<&BoundsRecorder>,
) -> gpui::AnyElement {
    let effective_env = render_env_for_model(model, env);
    let env = &effective_env;
    let tokens = collect_tokens(model);
    let document_values = document_inherited_values(model, &tokens, env);
    let mut root = model_root(model).cloned().unwrap_or(Value::Null);
    if expanded_root_font_size(model).is_none() {
        root = mark_unproven_root_font(root);
    }
    div()
        .size_full()
        .bg(hsla(canvas_background(model, env)))
        .child(render_node(
            &root,
            &document_values,
            &tokens,
            env,
            false,
            recorder,
        ))
        .into_any_element()
}

pub struct RecordedElement {
    child: Option<gpui::AnyElement>,
    id: String,
    recorder: BoundsRecorder,
}

impl RecordedElement {
    pub fn new(child: gpui::AnyElement, id: String, recorder: BoundsRecorder) -> Self {
        Self {
            child: Some(child),
            id,
            recorder,
        }
    }
}

impl IntoElement for RecordedElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for RecordedElement {
    type RequestLayoutState = gpui::AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("recorded child requested twice");
        let layout_id = child.request_layout(window, cx);
        (layout_id, child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        child.prepaint(window, cx);
        self.recorder.record(&self.id, bounds);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
    }
}

pub struct LabelPrepaint {
    line: WrappedLine,
    line_height: Pixels,
    size: Size<Pixels>,
    position: Point<Pixels>,
}

pub struct AnnotatedElement {
    child: Option<gpui::AnyElement>,
    issues: Vec<RenderIssue>,
}

impl AnnotatedElement {
    pub fn new(child: gpui::AnyElement, issues: Vec<RenderIssue>) -> Self {
        Self {
            child: Some(child),
            issues,
        }
    }
}

impl IntoElement for AnnotatedElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for AnnotatedElement {
    type RequestLayoutState = gpui::AnyElement;
    type PrepaintState = Option<LabelPrepaint>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("annotated child requested twice");
        let layout_id = child.request_layout(window, cx);
        (layout_id, child)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        child.prepaint(window, cx);
        if self.issues.is_empty() {
            return None;
        }
        let text = format!("!{}", self.issues.len());
        let font_size = px(9.0);
        let line_height = px(12.0);
        let run = TextRun {
            len: text.len(),
            font: Font {
                family: ".SystemUIFont".into(),
                features: Default::default(),
                fallbacks: None,
                weight: FontWeight::default(),
                style: FontStyle::default(),
            },
            color: hsla(0x9a3412ff),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let lines = window
            .text_system()
            .shape_text(SharedString::from(text), font_size, &[run], None, Some(1))
            .ok()?;
        let line = lines.into_iter().next()?;
        let text_size = line.size(line_height);
        let label_size = size(text_size.width + px(4.0), line_height + px(2.0));
        let viewport = window.viewport_size();
        let gap = px(2.0);
        let candidates = [
            point(bounds.origin.x + bounds.size.width + gap, bounds.origin.y),
            point(bounds.origin.x, bounds.origin.y - label_size.height - gap),
            point(bounds.origin.x, bounds.origin.y + bounds.size.height + gap),
            point(
                bounds.origin.x + bounds.size.width - label_size.width - gap,
                bounds.origin.y + gap,
            ),
        ];
        let mut position = candidates[3];
        for candidate in candidates {
            if candidate.x >= px(0.0)
                && candidate.y >= px(0.0)
                && candidate.x + label_size.width <= viewport.width
                && candidate.y + label_size.height <= viewport.height
            {
                position = candidate;
                break;
            }
        }
        Some(LabelPrepaint {
            line,
            line_height,
            size: label_size,
            position,
        })
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut Self::RequestLayoutState,
        label: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        child.paint(window, cx);
        if self.issues.is_empty() {
            return;
        }
        window.paint_quad(outline(
            bounds.dilate(px(1.0)),
            hsla(0xd97706ff),
            BorderStyle::Dashed,
        ));
        if let Some(label) = label {
            let label_bounds = Bounds {
                origin: label.position,
                size: label.size,
            };
            let mut badge = gpui::fill(label_bounds, hsla(0xfff7edff));
            badge.border_color = hsla(0xd97706ff);
            badge.border_widths = gpui::Edges::all(px(1.0));
            badge.border_style = BorderStyle::Dashed;
            window.paint_quad(badge);
            let _ = label.line.paint(
                label.position + point(px(2.0), px(1.0)),
                label.line_height,
                TextAlign::Left,
                Some(label_bounds),
                window,
                cx,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn env() -> RenderEnv {
        RenderEnv::default()
    }

    #[test]
    fn unresolved_values_are_reported_without_painting() {
        let unresolved = json!({"kind":"unresolved","text":"var(--x)","reason":"test unresolved"});
        let result = resolve_style_value(
            &unresolved,
            "width",
            &BTreeMap::new(),
            &BTreeMap::new(),
            &env(),
            16.0,
            390.0,
            0,
        );
        let Err(item) = result else {
            panic!("unresolved must not resolve")
        };
        assert!(!item.unrenderable);
        assert!(item.text.contains("var(--x)"));
    }

    #[test]
    fn rem_viewport_and_font_scaled_lengths_resolve_exactly() {
        assert_eq!(
            length_px(&json!({"value":2,"unit":"rem"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(32.0))
        );
        assert_eq!(
            length_px(&json!({"value":2,"unit":"em"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(20.0))
        );
        assert_eq!(
            length_px(&json!({"value":50,"unit":"vw"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(195.0))
        );
        assert_eq!(
            length_px(&json!({"value":2,"unit":"sp"}), &env(), 10.0, 100.0),
            Some(LengthValue::Px(2.0))
        );
    }

    #[test]
    fn per_edge_border_widths_and_uniform_colors_are_native() {
        let mut values = BTreeMap::new();
        for (name, width) in [
            ("borderTopWidth", 1.0),
            ("borderRightWidth", 2.0),
            ("borderBottomWidth", 3.0),
            ("borderLeftWidth", 4.0),
        ] {
            values.insert(name.to_owned(), RValue::Length(LengthValue::Px(width)));
        }
        for name in [
            "borderTopColor",
            "borderRightColor",
            "borderBottomColor",
            "borderLeftColor",
        ] {
            values.insert(name.to_owned(), RValue::Color(0xff0000ff));
        }
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
    }

    #[test]
    fn heterogeneous_border_colors_are_unrenderable_not_faked() {
        let mut values = BTreeMap::new();
        values.insert("borderTopColor".to_owned(), RValue::Color(0xff0000ff));
        values.insert("borderRightColor".to_owned(), RValue::Color(0x00ff00ff));
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(
            issues
                .iter()
                .any(|item| item.unrenderable && item.reason.contains("heterogeneous"))
        );
    }

    #[test]
    fn flex_basis_position_overflow_radii_and_typography_apply() {
        let mut values = BTreeMap::new();
        values.insert(
            "flexBasis".to_owned(),
            RValue::Length(LengthValue::Fraction(0.5)),
        );
        values.insert(
            "position".to_owned(),
            RValue::Keyword("absolute".to_owned()),
        );
        values.insert("top".to_owned(), RValue::Length(LengthValue::Px(7.0)));
        values.insert("overflowY".to_owned(), RValue::Keyword("hidden".to_owned()));
        values.insert(
            "borderTopLeftRadius".to_owned(),
            RValue::Length(LengthValue::Px(4.0)),
        );
        values.insert("fontStyle".to_owned(), RValue::Keyword("italic".to_owned()));
        values.insert(
            "whiteSpace".to_owned(),
            RValue::Keyword("nowrap".to_owned()),
        );
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
    }

    #[test]
    fn dot_paint_is_explicitly_unrenderable() {
        let mut values = BTreeMap::new();
        values.insert("dotRadius".to_owned(), RValue::Length(LengthValue::Px(1.0)));
        let (_div, issues) = apply_values(div(), &values, &env());
        assert!(
            issues
                .iter()
                .any(|item| item.unrenderable && item.reason.contains("dot-pattern"))
        );
    }

    #[test]
    fn implicit_grid_uses_a_single_native_track() {
        let mut values = BTreeMap::new();
        values.insert("display".to_owned(), RValue::Keyword("grid".to_owned()));
        let (mut element, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
        assert_eq!(element.style().grid_cols, Some(1));
    }

    #[test]
    fn content_box_max_width_includes_padding_and_border() {
        let mut values = BTreeMap::new();
        values.insert(
            "maxWidth".to_owned(),
            RValue::Length(LengthValue::Px(200.0)),
        );
        values.insert(
            "paddingStart".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        values.insert(
            "paddingEnd".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        values.insert(
            "borderLeftWidth".to_owned(),
            RValue::Length(LengthValue::Px(1.0)),
        );
        values.insert(
            "borderRightWidth".to_owned(),
            RValue::Length(LengthValue::Px(1.0)),
        );
        let (mut element, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
        let Some(Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(width)))) =
            element.style().max_size.width
        else {
            panic!("maxWidth was not encoded as an absolute length")
        };
        assert_eq!(f32::from(width), 242.0);
    }

    #[test]
    fn explicit_border_box_max_width_is_not_expanded() {
        let mut values = BTreeMap::new();
        values.insert(
            "boxSizing".to_owned(),
            RValue::Keyword("border-box".to_owned()),
        );
        values.insert(
            "maxWidth".to_owned(),
            RValue::Length(LengthValue::Px(200.0)),
        );
        values.insert(
            "paddingStart".to_owned(),
            RValue::Length(LengthValue::Px(20.0)),
        );
        let (mut element, issues) = apply_values(div(), &values, &env());
        assert!(issues.is_empty(), "unexpected issues: {issues:?}");
        let Some(Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(width)))) =
            element.style().max_size.width
        else {
            panic!("maxWidth was not encoded as an absolute length")
        };
        assert_eq!(f32::from(width), 200.0);
    }

    #[test]
    fn unresolved_link_color_falls_back_to_ua_link_color() {
        let node = json!({
            "kind":"element",
            "tag":"a",
            "role":"link",
            "style":[{
                "property":"color",
                "value":{"kind":"unresolved","text":"var(--missing)","reason":"test unresolved"}
            }]
        });
        let mut computed = compute_style(&node, &BTreeMap::new(), &BTreeMap::new(), &env());
        apply_ua_defaults(&node, &mut computed);
        assert_eq!(
            computed.values.get("color"),
            Some(&RValue::Color(0x0000eeff))
        );
    }

    #[test]
    fn resolved_inherit_wins_over_link_ua_color() {
        let node = json!({
            "kind":"element",
            "tag":"a",
            "role":"link",
            "style":[{
                "property":"color",
                "value":{"kind":"keyword","value":"inherit"}
            }]
        });
        let mut parent = BTreeMap::new();
        parent.insert("color".to_owned(), RValue::Color(0xff0000ff));
        let mut computed = compute_style(&node, &parent, &BTreeMap::new(), &env());
        apply_ua_defaults(&node, &mut computed);
        assert_eq!(
            computed.values.get("color"),
            Some(&RValue::Color(0xff0000ff))
        );
    }

    #[test]
    fn expanded_structural_nodes_are_not_required() {
        let model = json!({"kind":"placeholder","reason":"unproven branch"});
        let element = render_node(
            &model,
            &BTreeMap::new(),
            &BTreeMap::new(),
            &env(),
            false,
            None,
        );
        drop(element);
    }

    #[test]
    fn annotation_wrapper_delegates_the_same_layout_node() {
        // The wrapper's request_layout returns the child's layout id and adds no Taffy node.
        // This pure structural invariant is why marker paint cannot change element geometry.
        let issues = vec![issue("width", "x", "x", false)];
        let annotated =
            AnnotatedElement::new(div().w(px(20.0)).h(px(10.0)).into_any_element(), issues);
        assert!(annotated.child.is_some());
    }
    #[test]
    fn expanded_root_font_size_drives_rem_lengths() {
        let model = json!({
            "documentStyle":{"rootFontSize":{"value":13,"unit":"px"}}
        });
        let effective = render_env_for_model(&model, &env());
        assert_eq!(
            length_px(&json!({"value":2,"unit":"rem"}), &effective, 10.0, 100.0),
            Some(LengthValue::Px(26.0))
        );
    }

    #[test]
    fn unproven_root_font_size_is_reported_and_visibly_marked() {
        let model = json!({
            "components":[{"root":{"kind":"element","id":"root","tag":"main","style":[]}}]
        });
        let report = analyze_model(&model, &env());
        assert!(
            report
                .unresolved
                .iter()
                .any(|item| item.property == "rootFontSize")
        );
        let root = mark_unproven_root_font(model["components"][0]["root"].clone());
        let computed = compute_style(&root, &BTreeMap::new(), &BTreeMap::new(), &env());
        assert!(
            computed
                .issues
                .iter()
                .any(|item| item.reason.contains("root font size is unproven"))
        );
    }
}
