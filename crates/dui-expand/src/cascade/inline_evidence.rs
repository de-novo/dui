//! What an element's `style` attribute may declare: custom properties, sizes, containers and
//! animations.

use super::property_names::canonical_animation_property;
use super::shadow::declaration_value_without_importance;
use super::value_text::custom_declaration_raw_text;
use dui_core::source_model as sm;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn literal(expr: &sm::Expr) -> Option<&Value> {
    match expr {
        sm::Expr::Literal { value } => Some(value),
        _ => None,
    }
}

pub(super) fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        Value::Bool(true) => Some(String::new()),
        _ => None,
    }
}

fn inline_custom_scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

fn inline_style_possible(element: &sm::Element) -> bool {
    element.props.contains_key("style")
        || !element.prop_sources.is_empty()
        || element
            .style
            .iter()
            .any(|style| style.from.syntax == sm::StyleSyntax::Inline)
        || element
            .unmodeled_style
            .iter()
            .any(|style| style.syntax == sm::StyleSyntax::Inline)
        || element
            .unresolved_style
            .iter()
            .any(|style| style.syntax == sm::StyleSyntax::Inline)
}

fn inline_style_token(name: &str) -> String {
    name.chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(super) fn inline_declaration_text_property(text: &str) -> Option<String> {
    let (property, _) = text.split_once(':')?;
    let property = property.trim();
    (!property.is_empty()).then(|| inline_style_token(property))
}

fn inline_style_property_evidence(element: &sm::Element) -> (bool, BTreeSet<String>) {
    let mut open = !element.prop_sources.is_empty();
    let mut properties = BTreeSet::new();
    if let Some(expr) = element.props.get("style") {
        match expr {
            sm::Expr::Undefined => {}
            sm::Expr::Literal {
                value: Value::Null | Value::String(_),
            } => {}
            sm::Expr::Literal {
                value: Value::Object(values),
            } => {
                properties.extend(values.keys().map(|key| inline_style_token(key)));
            }
            sm::Expr::Object { properties: values } => {
                properties.extend(values.keys().map(|key| inline_style_token(key)));
            }
            _ => open = true,
        }
    }
    for style in element
        .style
        .iter()
        .filter(|style| style.from.syntax == sm::StyleSyntax::Inline)
    {
        if style.property == sm::StyleProperty::WritingDirection {
            properties.insert("direction".into());
        }
        if let Some(property) = inline_declaration_text_property(&style.from.text) {
            properties.insert(property);
        } else {
            open = true;
        }
    }
    for style in element
        .unmodeled_style
        .iter()
        .filter(|style| style.syntax == sm::StyleSyntax::Inline)
    {
        properties.insert(inline_style_token(&style.css_property));
    }
    for style in element
        .unresolved_style
        .iter()
        .filter(|style| style.syntax == sm::StyleSyntax::Inline)
    {
        if let Some(property) = inline_declaration_text_property(&style.text) {
            properties.insert(property);
        } else {
            open = true;
        }
    }
    (open, properties)
}

/// Which properties the `style` attribute of an element may declare.
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct InlinePossible {
    pub(super) style: bool,
    pub(super) axis: bool,
    pub(super) animation: bool,
    pub(super) logical_size: bool,
    pub(super) container_type: bool,
    pub(super) container_name: bool,
    pub(super) font_size: bool,
}

impl InlinePossible {
    pub(super) fn all(possible: bool) -> Self {
        Self {
            style: possible,
            axis: possible,
            animation: possible,
            logical_size: possible,
            container_type: possible,
            container_name: possible,
            font_size: possible,
        }
    }

    pub(super) fn of(element: &sm::Element) -> Self {
        let (open, properties) = inline_style_property_evidence(element);
        let declares = |names: &[&str]| open || names.iter().any(|name| properties.contains(*name));
        Self {
            style: inline_style_possible(element),
            axis: declares(&["all", "direction", "writingmode", "webkitwritingmode"]),
            // An inline animation keeps the forwards-filled value from being the settled value
            // unless its own proof names the value a finished animation leaves on it. Other
            // inline declarations leave the proof alone.
            animation: open
                || properties.iter().any(|property| {
                    property == "all"
                        || property.starts_with("animation")
                        || property.starts_with("webkitanimation")
                }),
            logical_size: declares(&[
                "inlinesize",
                "blocksize",
                "mininlinesize",
                "minblocksize",
                "maxinlinesize",
                "maxblocksize",
            ]),
            container_type: declares(&["container", "containertype"]),
            container_name: declares(&["container", "containername"]),
            font_size: declares(&["all", "font", "fontsize"]),
        }
    }

    pub(super) fn or(self, other: Self) -> Self {
        Self {
            style: self.style || other.style,
            axis: self.axis || other.axis,
            animation: self.animation || other.animation,
            logical_size: self.logical_size || other.logical_size,
            container_type: self.container_type || other.container_type,
            container_name: self.container_name || other.container_name,
            font_size: self.font_size || other.font_size,
        }
    }
}

pub(super) fn inline_animation_declarations(element: &sm::Element) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    if let Some(sm::Expr::Literal {
        value: Value::String(raw),
    }) = element.props.get("data-dui-execution-inline-style")
    {
        if raw.contains("/*") || raw.contains('\\') {
            return Vec::new();
        }
        for part in dui_css::split_declarations(raw) {
            let Some((key, value)) = part.split_once(':') else {
                return Vec::new();
            };
            let key = key.trim().to_ascii_lowercase();
            if key == "all" {
                return Vec::new();
            }
            let canonical = canonical_animation_property(&key);
            if canonical == "animation" || canonical.starts_with("animation-") {
                let trimmed = value.trim();
                let stripped = declaration_value_without_importance(trimmed);
                let important = stripped.len() < trimmed.len();
                out.push((key, stripped.to_owned(), important));
            }
        }
        return out;
    }
    if !element.prop_sources.is_empty()
        || element
            .unresolved_style
            .iter()
            .any(|style| style.syntax == sm::StyleSyntax::Inline)
        || element
            .props
            .get("style")
            .is_some_and(|expr| !matches!(expr, sm::Expr::Literal { .. }))
    {
        return Vec::new();
    }
    for style in &element.unmodeled_style {
        if style.syntax != sm::StyleSyntax::Inline {
            continue;
        }
        if style.css_property.eq_ignore_ascii_case("all") {
            return Vec::new();
        }
        let canonical = canonical_animation_property(&style.css_property);
        if canonical == "animation" || canonical.starts_with("animation-") {
            let Some(raw) = custom_declaration_raw_text(&style.text) else {
                return Vec::new();
            };
            let trimmed = raw.trim();
            let stripped = declaration_value_without_importance(trimmed);
            let important = stripped.len() < trimmed.len();
            out.push((
                style.css_property.to_ascii_lowercase(),
                stripped.to_owned(),
                important,
            ));
        }
    }
    out
}

/// The inline values an element hands down that decide how others are read: its custom
/// properties, and `color-scheme` under its CSS name.
pub(super) fn inline_custom_properties(element: &sm::Element) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for declaration in &element.style {
        let name = match declaration.property {
            sm::StyleProperty::ColorScheme => "color-scheme",
            _ => continue,
        };
        if declaration.from.syntax == sm::StyleSyntax::Inline
            && declaration.when.is_none()
            && let sm::StyleValue::Keyword { value } = &declaration.value
        {
            out.insert(name.to_owned(), value.clone());
        }
    }
    let Some(expr) = element.props.get("style") else {
        return out;
    };
    match expr {
        sm::Expr::Literal {
            value: Value::Object(properties),
        } => {
            for (name, value) in properties {
                if name.starts_with("--")
                    && let Some(value) = inline_custom_scalar(value)
                {
                    out.insert(name.clone(), value);
                }
            }
        }
        sm::Expr::Object { properties } => {
            for (name, value) in properties {
                if name.starts_with("--")
                    && let Some(value) = literal(value).and_then(inline_custom_scalar)
                {
                    out.insert(name.clone(), value);
                }
            }
        }
        _ => {}
    }
    out
}
