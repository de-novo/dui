//! Layout decisions from measured surroundings. No toolkit or source handles
//! cross the boundary. Positions refer to the host's original facts.
use crate::{
    FactValue as F,
    foundation::number::{js_text, six_decimals},
};
use serde::Deserialize;
mod compose;
mod constraints;
#[cfg(test)]
mod declaration_tests;
mod display;
mod frames;
mod gtk;
mod relative;
#[cfg(test)]
mod tests;
mod viewport;
type Result<T> = std::result::Result<T, String>;
fn obj<const N: usize>(fields: [(&str, F); N]) -> F {
    F::object(fields)
}
fn text(v: impl Into<String>) -> F {
    F::Text(v.into())
}
fn n(x: f64) -> F {
    F::numeric(x)
}
fn declaration(property: &str, kind: &str, value: F) -> F {
    obj([
        ("property", text(property)),
        ("value", obj([("kind", text(kind)), ("value", value)])),
    ])
}
fn dp(x: f64) -> F {
    obj([("value", n(x)), ("unit", text("dp"))])
}
fn point(x: f64, y: f64) -> F {
    obj([("x", dp(x)), ("y", dp(y))])
}
fn yes(v: &F, k: &str) -> bool {
    v.at(k) == &F::Bool(true)
}
fn val(v: &F, k: &str) -> f64 {
    v.at(k).number().unwrap_or(0.)
}
fn number(v: &F, key: &str) -> Result<f64> {
    v.field("value")
        .unwrap_or(v)
        .number()
        .ok_or_else(|| format!("{key} is not one number"))
}
fn last(s: &str) -> &str {
    s.rsplit('.').next().unwrap_or_default()
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    RelativeNames,
    Margins,
    Relative,
    SiblingEdges,
    Frames,
    CollectionViews,
    Constraints,
    ConstraintSettings,
    ConstraintNames,
    Dimensions,
    Compose(compose::Kind),
    Display(display::Kind),
    Gtk(gtk::Kind),
    Viewport(viewport::Kind),
}
impl Action {
    pub fn read(self, v: &F) -> F {
        let result = match self {
            Self::RelativeNames => Ok(relative::names()),
            Self::Margins => Ok(relative::margins(v)),
            Self::Relative => Ok(relative::constraint(v).unwrap_or(F::Null)),
            Self::SiblingEdges => Ok(relative::edges(v).unwrap_or(F::Null)),
            Self::CollectionViews => frames::views(v),
            Self::Frames => frames::place(v),
            Self::Constraints => Ok(constraints::distribute(v)),
            Self::ConstraintSettings => Ok(constraints::settings(v)),
            Self::ConstraintNames => Ok(constraints::model_names(v)),
            Self::Dimensions => Ok(constraints::dimensions(v)),
            Self::Compose(k) => compose::read(k, v),
            Self::Display(k) => display::read(k, v),
            Self::Gtk(k) => gtk::read(k, v),
            Self::Viewport(k) => viewport::read(k, v),
        };
        result.unwrap_or_else(|s| obj([("error", text(s))]))
    }
}
