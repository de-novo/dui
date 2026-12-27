//! View-level decisions. A request for a surrounding fact stops evaluation
//! before the next observation, preserving the SDK reader's lazy order.
use super::*;
fn num(n: f64) -> F {
    F::numeric(n)
}
mod content;
mod filters;
mod geometry;
mod grids;
mod images;
mod masks;
mod roles;
mod tint;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Role,
    Tint,
    Shade,
    Collection,
    Grid,
    Content,
    View,
    Mask,
}

impl Action {
    pub(super) fn read(self, v: &F) -> Option<F> {
        match self {
            Self::Role => Some(roles::resolve(v).unwrap_or_else(|failure| failure)),
            Self::Tint => tint::resolve(v),
            Self::Shade => tint::shade(v.at("shade"), v.string("tint")?),
            Self::Collection => grids::collection(v),
            Self::Grid => grids::grid(v),
            Self::Content => content::resolve(v),
            Self::View => Some(geometry::resolve(v).unwrap_or_else(|failure| failure)),
            Self::Mask => Some(masks::resolve(v).unwrap_or_else(|failure| failure)),
        }
    }
}
type Plan = Result<F, F>;
fn fail(message: &str) -> F {
    F::object([("error", text(message))])
}
fn point(x: f64, y: f64) -> F {
    F::object([("x", num(x)), ("y", num(y))])
}
fn wrapped(value: F) -> F {
    F::object([("value", value)])
}
fn length(value: f64, unit: &str) -> F {
    F::object([("value", num(value)), ("unit", text(unit))])
}
fn dp(value: f64) -> F {
    length(value, "dp")
}
fn truthy(value: &F) -> bool {
    match value {
        F::Bool(b) => *b,
        F::Null => false,
        F::Number(n) => n.value != 0.,
        F::Text(s) => !s.is_empty(),
        F::List(_) | F::Record(_) => true,
    }
}
fn pair(key: &str, value: F) -> F {
    F::List(vec![text(key), value])
}
fn js(value: Option<&F>) -> String {
    match value {
        None => "undefined".into(),
        Some(F::Null) => "null".into(),
        Some(F::Bool(b)) => b.to_string(),
        Some(F::Number(n)) => crate::foundation::number::js_text(n.value),
        Some(F::Text(s)) => s.clone(),
        Some(F::Record(_)) => "[object Object]".into(),
        Some(F::List(values)) => values
            .iter()
            .map(|v| {
                if *v == F::Null {
                    String::new()
                } else {
                    js(Some(v))
                }
            })
            .collect::<Vec<_>>()
            .join(","),
    }
}
fn number(v: &F) -> f64 {
    match v {
        F::Number(n) => n.value,
        F::Null => 0.,
        F::Bool(b) => {
            if *b {
                1.
            } else {
                0.
            }
        }
        F::Text(_) | F::List(_) | F::Record(_) => {
            let s = js(Some(v));
            if s.trim().is_empty() {
                0.
            } else {
                s.trim().parse().unwrap_or(f64::NAN)
            }
        }
    }
}
fn measure(v: &F, k: &str) -> f64 {
    v.field(k).map_or(f64::NAN, number)
}
fn answer<'a>(v: &'a F, slot: &str, op: &str, key: &str, reason: &str) -> Result<&'a F, F> {
    if let Some(reply) = v.at("answers").field(slot) {
        return Ok(reply);
    }
    Err(F::object([
        ("slot", text(slot)),
        ("op", text(op)),
        ("key", text(key)),
        ("reason", text(reason)),
    ]))
}
fn around<'a>(v: &'a F, key: &str, reason: &str) -> Result<&'a F, F> {
    Ok(answer(v, key, "around", key, reason)?.at("value"))
}
fn gives(value: F) -> F {
    F::object([("value", value)])
}
fn model(property: &str, value: F) -> F {
    F::object([(
        "model",
        F::object([("property", text(property)), ("value", value)]),
    )])
}
