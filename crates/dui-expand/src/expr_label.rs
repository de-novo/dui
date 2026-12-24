//! Short labels for expressions no value was proven for.

use dui_core::source_model as sm;
use serde_json::Value;

pub(crate) fn source_excerpt(text: &str, limit: usize) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.chars().count() <= limit {
        return compact;
    }
    let mut out: String = compact.chars().take(limit.saturating_sub(1)).collect();
    out.push('…');
    out
}

pub(crate) fn expr_label(expr: &sm::Expr) -> String {
    match expr {
        sm::Expr::Literal { value } => Value::clone(value).to_string(),
        sm::Expr::StaticAsset { path, .. } => format!("static asset {path}"),
        sm::Expr::Environment { fact, .. } => match fact {
            sm::EnvironmentFact::Language => "language".to_owned(),
            sm::EnvironmentFact::Languages => "languages".to_owned(),
            sm::EnvironmentFact::ResourceAvailability => "resource availability".to_owned(),
        },
        sm::Expr::ViewportMatches { .. } | sm::Expr::ViewportMedia { .. } => {
            "viewport media query".to_owned()
        }
        sm::Expr::ViewportWidth | sm::Expr::ViewportHeight => "viewport size".to_owned(),
        sm::Expr::Template { .. } => "render function".to_owned(),
        sm::Expr::RegistryClass { registry_class } => {
            format!("{} class helper", registry_class.package)
        }
        sm::Expr::NodeValue { .. } => "element".to_owned(),
        sm::Expr::Undefined => "undefined".to_owned(),
        sm::Expr::Entries { source } | sm::Expr::MapPairs { source } => expr_label(source),
        sm::Expr::Function { .. } => "pure function".to_owned(),
        sm::Expr::Program { .. } => "local program".to_owned(),
        sm::Expr::Call { callee, .. } => format!("{}()", expr_label(callee)),
        sm::Expr::Builtin { name, .. } => name.clone(),
        sm::Expr::SelectRows { source, first, .. } => {
            format!(
                "{}{}",
                expr_label(source),
                if *first { ".find" } else { ".filter" }
            )
        }
        sm::Expr::Project { source, .. } => format!("{}.map", expr_label(source)),
        sm::Expr::Array { items } => format!(
            "[{}]",
            items.iter().map(expr_label).collect::<Vec<_>>().join(", ")
        ),
        sm::Expr::Context { context, path, .. } => {
            let mut parts = vec![context.clone()];
            parts.extend(path.iter().cloned());
            parts.join(".")
        }
        sm::Expr::Record { .. } => "record".to_owned(),
        sm::Expr::Opaque { text, .. } => {
            if text.chars().count() > 42 {
                let mut out: String = text.chars().take(41).collect();
                out.push('…');
                out
            } else {
                text.clone()
            }
        }
        sm::Expr::Unary { operator, value } => format!("{operator}{}", expr_label(value)),
        sm::Expr::Conditional {
            condition,
            consequent,
            alternate,
        } => format!(
            "{} ? {} : {}",
            expr_label(condition),
            expr_label(consequent),
            expr_label(alternate)
        ),
        sm::Expr::Binary {
            operator,
            left,
            right,
        } => format!("{}{}{}", expr_label(left), operator, expr_label(right)),
        sm::Expr::Index { object, key } | sm::Expr::OptionalIndex { object, key } => {
            format!("{}[{}]", expr_label(object), expr_label(key))
        }
        sm::Expr::Object { properties } => format!(
            "{{{}}}",
            properties
                .iter()
                .map(|(key, value)| format!("{key}:{}", expr_label(value)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        sm::Expr::Slot { slot, path }
        | sm::Expr::Item { list: slot, path }
        | sm::Expr::Binding { name: slot, path } => {
            let base = slot
                .rsplit('#')
                .next()
                .and_then(|part| part.rsplit('.').next())
                .unwrap_or(slot);
            if path.is_empty() {
                base.to_owned()
            } else {
                format!("{}.{}", base, path.join("."))
            }
        }
    }
}

fn opaque_subject(text: &str) -> String {
    let trimmed = text.trim_start_matches(['!', '(', '+', '-', '~', ' ']);
    let mut end = 0;
    for (index, ch) in trimmed.char_indices() {
        if ch == '_' || ch == '$' || ch.is_alphanumeric() {
            end = index + ch.len_utf8();
        } else {
            break;
        }
    }
    if end > 0 {
        source_excerpt(&trimmed[..end], 42)
    } else if trimmed.starts_with(['\'', '"', '`']) {
        "text".to_owned()
    } else {
        "expression".to_owned()
    }
}

/// Short renderer-facing label for an unresolved expression. This is structural model
/// data, never recovered by parsing the diagnostic reason string.
pub(crate) fn placeholder_subject(expr: &sm::Expr) -> String {
    match expr {
        sm::Expr::Slot { .. } | sm::Expr::Item { .. } | sm::Expr::Binding { .. } => {
            expr_label(expr)
        }
        sm::Expr::Context { context, .. } => source_excerpt(context, 42),
        sm::Expr::Opaque { text, .. } => opaque_subject(text),
        sm::Expr::Conditional { condition, .. } => placeholder_subject(condition),
        sm::Expr::Unary { value, .. } => placeholder_subject(value),
        sm::Expr::Binary { left, right, .. } => {
            let subject = placeholder_subject(left);
            if matches!(subject.as_str(), "value" | "number" | "expression") {
                placeholder_subject(right)
            } else {
                subject
            }
        }
        sm::Expr::Index { object, .. } | sm::Expr::OptionalIndex { object, .. } => {
            placeholder_subject(object)
        }
        sm::Expr::SelectRows { source, .. }
        | sm::Expr::Project { source, .. }
        | sm::Expr::Entries { source }
        | sm::Expr::MapPairs { source } => placeholder_subject(source),
        sm::Expr::Array { .. } => "array".to_owned(),
        sm::Expr::Object { .. } | sm::Expr::Record { .. } => "record".to_owned(),
        sm::Expr::Template { .. } => "render".to_owned(),
        sm::Expr::NodeValue { .. } => "element".to_owned(),
        sm::Expr::ViewportMatches { .. } | sm::Expr::ViewportMedia { .. } => "viewport".to_owned(),
        sm::Expr::ViewportWidth | sm::Expr::ViewportHeight => "viewport".to_owned(),
        sm::Expr::RegistryClass { .. } => "class".to_owned(),
        sm::Expr::Literal { .. } => "value".to_owned(),
        sm::Expr::StaticAsset { .. } => "static asset".to_owned(),
        sm::Expr::Environment { .. } => "environment".to_owned(),
        sm::Expr::Function { .. } => "function".to_owned(),
        sm::Expr::Program { .. } => "value".to_owned(),
        sm::Expr::Call { callee, .. } => placeholder_subject(callee),
        sm::Expr::Builtin { .. } => "value".to_owned(),
        sm::Expr::Undefined => "undefined".to_owned(),
    }
}
