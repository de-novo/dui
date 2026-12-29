//! Ordered writes from a measured display. A missing measurement is distinct
//! from zero, a disabled rule and a non-finite result of arithmetic.
use super::*;

mod metrics;
mod modifiers;
#[cfg(test)]
mod tests;
mod toolbar;
mod window;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    LeastWidth,
    Floating,
    WindowInDisplay,
    FreeWindow,
    LauncherCells,
    Cutout,
    BetweenBars,
    SelectionToolbar,
    FitInside,
    FitOutside,
    AlignPlace,
    Pages,
    WindowWidth,
    PopupPlace,
    LayoutResult,
    TabPlace,
    ScreenPoints,
    Insets,
    Hairline,
    ShiftOfAscent,
    GridAxis,
    Cells,
}

// Direct Rust callers can supply non-finite numbers even for strict
// measurements. A JSON caller would supply null for the same value.
fn number(value: &F, name: &str) -> Result<f64> {
    let x = super::number(value, name)?;
    if x.is_finite() {
        Ok(x)
    } else {
        Err(format!("{name} is not one number"))
    }
}

fn write(path: &str, value: F) -> F {
    obj([("path", text(path)), ("value", value)])
}

fn on(mut fact: F, part: &str) -> F {
    fact.put("on", text(part));
    fact
}

fn length(path: &str, x: f64) -> F {
    let mut fact = write(path, quantity(x));
    fact.put("unit", text("dp"));
    fact
}

fn path<'a>(v: &'a F, key: &str) -> Result<&'a str> {
    v.string(key)
        .ok_or_else(|| format!("Missing placement path {key}"))
}

// JSON converts non-finite results to null. Tag only calculated dimensions.
fn quantity(x: f64) -> F {
    if x.is_finite() {
        n(x)
    } else {
        obj([("$dimension", text(js_text(x)))])
    }
}

// Only for values on which the original platform host performed numeric
// coercion. Ordinary positions, lengths and counts use number() instead.
fn coerced(value: &F) -> Result<f64> {
    match value.text() {
        Some("-0") => Ok(-0.),
        Some("Infinity") => Ok(f64::INFINITY),
        Some("-Infinity") => Ok(f64::NEG_INFINITY),
        Some("NaN") => Ok(f64::NAN),
        _ => number(value, "measurement"),
    }
}

pub(super) fn read(kind: Kind, v: &F) -> Result<F> {
    match kind {
        Kind::LeastWidth => window::least(v),
        Kind::Floating => window::floating(v),
        Kind::WindowInDisplay => window::bounds(v),
        Kind::FreeWindow => window::free(v),
        Kind::LauncherCells => window::cells(v),
        Kind::Cutout => window::cutout(v),
        Kind::BetweenBars => window::bars(v),
        Kind::SelectionToolbar => toolbar::place(v),
        Kind::FitInside => modifiers::fit(v, false),
        Kind::FitOutside => modifiers::fit(v, true),
        Kind::AlignPlace => modifiers::align(v),
        Kind::Pages => modifiers::pages(v),
        Kind::WindowWidth => modifiers::width(v),
        Kind::PopupPlace => modifiers::popup(v),
        Kind::LayoutResult => modifiers::layout(v),
        Kind::TabPlace => modifiers::tab(v),
        Kind::ScreenPoints => metrics::points(v.at("pixels"), coerced(v.at("scale"))?),
        Kind::Insets => metrics::insets(v),
        Kind::Hairline => metrics::hairline(v),
        Kind::ShiftOfAscent => metrics::shift(v),
        Kind::GridAxis => metrics::axis(v),
        Kind::Cells => metrics::cells(v),
    }
}
