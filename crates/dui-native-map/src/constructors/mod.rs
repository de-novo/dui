//! SDK constructors operate on ordered facts. A reference in a reply
//! addresses an original host argument, including its callback or SDK tag.
use crate::{FactValue as F, foundation::number::js_text, inputs};
use serde::Deserialize;
use serde_json::json;
use std::sync::LazyLock;

mod attributes;
mod binding;
mod faces;
mod fit;
mod fonts;
pub(crate) use fonts::weight;
pub(crate) mod gtk;
mod named;
mod paints;
mod tables;
#[cfg(test)]
mod tests;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Entries,
    Named,
    Bind,
    Defaults,
    Fit,
    Make,
    Font,
    Description,
    Picker,
}
impl Action {
    pub fn read(self, v: &F) -> Option<F> {
        match self {
            Self::Named => named::resolve(v),
            Self::Entries => tables::entries(),
            Self::Bind => binding::bind(v),
            Self::Defaults => binding::defaults(v),
            Self::Fit => fit::select(v),
            Self::Make => paints::make(v),
            Self::Font => fonts::make(v),
            Self::Description => gtk::description(v),
            Self::Picker => gtk::picker(v),
        }
    }
}

static MEASURED: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../rules/input/native-values/apple-measured.v1.json"
    ))
});
fn measured() -> Option<&'static F> {
    Some(MEASURED.as_ref().ok()?.at("platforms"))
}
fn num(n: f64) -> F {
    F::numeric(n)
}
fn text(s: &str) -> F {
    F::Text(s.into())
}
fn arg(v: F) -> F {
    F::object([("value", v)])
}
fn dp(x: f64) -> F {
    F::object([("value", num(x)), ("unit", text("dp"))])
}
fn problem(s: impl Into<String>) -> F {
    F::object([("reason", F::Text(s.into()))])
}
fn flag(v: &F, k: &str) -> bool {
    v.at(k) == &F::Bool(true)
}
fn value<'a>(args: &'a F, k: &str) -> &'a F {
    args.at(k).at("value")
}
fn optional<'a>(args: &'a F, k: &str) -> Option<&'a F> {
    args.field(k).filter(|a| a.field("value") != Some(&F::Null))
}
fn scalar(a: &F) -> Option<f64> {
    if a.has("unit") {
        None
    } else {
        a.at("value").number()
    }
}
fn length(a: &F) -> Option<f64> {
    if a.string("unit") == Some("dp") {
        a.at("value").number()
    } else {
        scalar(a)
    }
}
fn merge(dst: &mut F, source: &F) {
    for (key, v) in source.pairs() {
        dst.put(key, v.clone());
    }
}
fn omit(v: &mut F, keys: &[&str]) {
    for key in keys {
        v.assign(key, None);
    }
}
fn string(v: &F) -> String {
    match v {
        F::Text(t) => t.clone(),
        F::Null => "null".into(),
        F::Bool(b) => b.to_string(),
        F::Number(_) => js_text(v.number().unwrap_or_default()),
        F::List(parts) => parts
            .iter()
            .map(|part| {
                if part == &F::Null {
                    String::new()
                } else {
                    string(part)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        F::Record(_) => "[object Object]".into(),
    }
}
