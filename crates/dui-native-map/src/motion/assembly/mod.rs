//! Motion assembly. Resolve a whole resource or scene before asking
//! the host to animate any endpoints. Source handles stay in the adapter.
use super::{F, Read, curves, gap, number as n, numbers, overlay, prepare, text};
use crate::foundation::number::{js_text, six_decimals};
use serde::Deserialize;
use std::sync::LazyLock;
mod backdrop;
mod changes;
#[cfg(test)]
mod clock_tests;
mod delays;
mod drawables;
mod effects;
mod facts;
mod navigation;
mod reveal;
mod schedule;
#[cfg(test)]
mod tests;
mod transitions;
mod vectors;
mod views;
mod visibility;

static WINDOWS: LazyLock<serde_json::Result<F>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../rules/input/android-windows.v1.json"
    ))
});
fn windows() -> Read<&'static F> {
    WINDOWS.as_ref().map_err(ToString::to_string)
}
fn obj<const N: usize>(fields: [(&str, F); N]) -> F {
    F::object(fields)
}
fn name(v: &F) -> &str {
    v.string("type").unwrap_or_default()
}
fn args(v: &F) -> &F {
    v.at("arguments")
}
fn yes(v: &F, k: &str) -> bool {
    v.at(k) == &F::Bool(true)
}
fn no(v: &F, k: &str) -> bool {
    v.at(k) == &F::Bool(false)
}
fn exists(v: &F) -> bool {
    v != &F::Null
}
fn truth(v: &F) -> bool {
    exists(v) && v != &F::Bool(false) && v.text() != Some("") && v.number() != Some(0.)
}
fn label(v: &F) -> String {
    if let Some(s) = v.string("nonFinite").or_else(|| v.text()) {
        s.to_owned()
    } else if let Some(x) = v.number() {
        js_text(x)
    } else if v == &F::Bool(true) {
        "true".into()
    } else if v == &F::Bool(false) {
        "false".into()
    } else if v.is_object() {
        "[object Object]".into()
    } else {
        String::new()
    }
}
fn need<'a>(v: &'a F, k: &str, why: &str) -> Read<&'a F> {
    v.field(k)
        .filter(|x| exists(x))
        .ok_or_else(|| why.to_owned())
}
fn num(v: &F, k: &str, default: f64) -> f64 {
    v.at(k).number().unwrap_or(default)
}
fn children(v: &F) -> &[F] {
    v.at("children").items()
}
fn pair(v: &F) -> Option<[f64; 2]> {
    let [x, y] = v.items() else { return None };
    Some([x.number()?, y.number()?])
}
fn path(v: &F) -> String {
    v.items().iter().map(label).collect::<Vec<_>>().join("/")
}
fn held(property: &str, value: F) -> F {
    obj([
        ("property", text(property)),
        (
            "keyframes",
            F::List(
                [0., 1.]
                    .map(|offset| obj([("offset", n(offset)), ("value", value.clone())]))
                    .to_vec(),
            ),
        ),
    ])
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Widget,
    Endpoints,
    Output,
    Child,
    Turns,
    Resize,
    Stack,
    Effect,
    Window,
    Length,
    Scene,
    Shared,
    Popup,
    Move,
    Delay,
    LayoutStart,
    Navigation,
    Backdrop,
    Vector,
    Parts,
    Choose,
    Swap,
}
impl Action {
    pub(super) fn read(self, v: &F) -> Read<F> {
        match self {
            Self::Widget => facts::widget(v),
            Self::Endpoints => Ok(facts::endpoints(v)),
            Self::Output => Ok(facts::output(v)),
            Self::Child => Ok(facts::child(v)),
            Self::Turns => facts::turns(v),
            Self::Resize => Ok(facts::resize(v)),
            Self::Stack => facts::stack(v),
            Self::Effect => effects::effect(v),
            Self::Window
                if v.string("attribute")
                    .is_some_and(|a| a.contains("SharedElement")) =>
            {
                changes::shared(v)
            }
            Self::Window => transitions::window(v, false),
            Self::Length => transitions::window(v, true),
            Self::Scene => changes::scene(v),
            Self::Shared => changes::shared(v),
            Self::Popup => transitions::popup(v),
            Self::Move => navigation::movement(v),
            Self::Navigation => navigation::navigation(v),
            Self::Backdrop => backdrop::backdrop(v),
            Self::Delay => delays::delay(v),
            Self::LayoutStart => delays::start(v),
            Self::Vector => vectors::leaves(v),
            Self::Parts => drawables::parts(v),
            Self::Choose => Ok(drawables::choose(v)),
            Self::Swap => drawables::swap(v),
        }
    }
}
