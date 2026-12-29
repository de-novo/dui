//! Read only the cases used by this control. Keep object fields in declaration
//! order because the existing look generators compare the complete JSON text.
use super::{channels, nearest, round};
use dui_native_map::foundation::fact::FactValue as F;
type Read<T> = Result<T, String>;

fn text(s: &str) -> F {
    F::Text(s.to_owned())
}
fn number(n: f64) -> F {
    F::numeric(n)
}
fn value(f: &F, key: &str) -> Read<f64> {
    f.at(key)
        .number()
        .ok_or_else(|| format!("missing numeric field {key}"))
}
fn list<const N: usize>(items: [F; N]) -> F {
    F::List(items.into())
}
fn words(items: &[&str]) -> F {
    F::List(items.iter().map(|s| text(s)).collect())
}

pub(super) trait Measurements {
    fn missing_property(&self, key: &str) -> String {
        format!("Cannot read properties of undefined (reading '{key}')")
    }
    fn appkit_window(&self) -> Read<[String; 2]>;
    fn glyph(&self, key: &str, shape: F) -> Read<()>;
    fn unique_glyph(&self, key: &str, shape: F) -> Read<()>;
    fn mark_color(&self, token: &str, id: &str, key: &str, under: Option<&F>) -> Read<String>;
    fn system_tint(&self) -> Read<(F, String)>;
    fn decoration_color(&self) -> Read<String>;
    fn case(&self, id: &str, paths: &[&str]) -> Read<F>;
    fn labeled_case(&self, id: &str, paths: &[&str], labels: &[&str]) -> Read<F>;
    fn color(&self, token: &str, id: &str, probe: &str) -> Read<String>;
    fn inactive_token(&self, key: &str, twin: &str);
    fn panel_tint(&self, token: &str, id: &str, name: &str) -> Read<String>;
    fn panel_color(
        &self,
        token: &str,
        id: &str,
        name: &str,
        field: Option<&str>,
        apart: bool,
    ) -> Read<String>;
    fn color_field(&self, token: &str, id: &str, name: &str, field: &str) -> Read<String>;
    fn border(&self, token: &str, id: &str) -> Read<String> {
        self.color_field(token, id, "border", "color")
    }
    fn ink_of_mac(&self) -> Read<String>;
    fn system_background(&self) -> Read<String>;
    fn tint(&self, token: &str, id: &str, probe: &str) -> Read<String>;
    fn add(&self, token: &str, entry: F) -> Read<()>;
    fn ink(&self, token: &str, color: &F) -> Read<String>;
    // AppKit owns its arrows once. Unlike shared panel glyphs, duplicates are errors.
    fn register_glyph(&self, key: &str, shape: F) -> Read<()>;
}

fn probe<'a>(case: &'a F, id: &str, key: &str) -> Read<&'a F> {
    case.at("scenes")
        .at("light")
        .at("measured")
        .field(key)
        .ok_or_else(|| format!("{id} has no {key} in light"))
}
fn frame(case: &F) -> &F {
    case.at("geometry").at("frame")
}
fn slot(name: &str, style: F) -> F {
    F::object([("name", text(name)), ("style", style), ("slot", text(name))])
}
fn label(name: &str, style: F) -> F {
    let mut base = F::object([("whiteSpace", text("nowrap"))]);
    for (key, v) in style.pairs() {
        base.put(key, v.clone())
    }
    slot(name, base)
}
fn condition(when: &[&str], style: F) -> F {
    F::object([("if", words(when)), ("style", style)])
}
fn column() -> F {
    F::object([("direction", text("column"))])
}
pub(super) fn weight(s: &str) -> Read<F> {
    Ok(number(match s {
        "regular" => 400.,
        "medium" => 500.,
        "semibold" => 600.,
        "bold" => 700.,
        _ => return Err(format!("no CSS weight is known for a font weight: {s}")),
    }))
}

pub(super) mod appkit;
mod area;
mod calendar;
mod registry;
#[cfg(target_arch = "wasm32")]
pub(super) use registry::CONTROLS;
mod containers;
mod empty;
mod fields;
mod live;
pub(crate) mod panels;
mod plain;
mod segments;
mod wheels;
pub(super) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
        "segment" => segments::segment(f),
        "segmented-control" => segments::track(f),
        "page-dot" => live::page_dot(f),
        "page-indicator" => live::page_indicator(f),
        "refresh-indicator" => live::loading(f),
        "scrollbar" => live::scrollbar(f),
        "text-cursor" => live::cursor(f),
        "text-label" => Ok(plain::line("label", "$label", "text")),
        "link" => Ok(plain::line("swiftLink", "$tint", "label")),
        "divider" => plain::divider(f),
        "picker-wheel" => wheels::picker(f),
        "calendar" => calendar::calendar(f),
        "calendar-decoration" => calendar::decoration(f),
        "date-picker" => calendar::picker(f),
        "page" => containers::page(f),
        "group-box" => containers::group(f),
        "password-field" | "text-field" => fields::field(f, kind == "password-field"),
        "text-area" => area::area(f),
        "empty-state" => empty::empty(f),
        _ => panels::build(f, kind),
    }
}

#[cfg(test)]
mod tests;

// Complete the panel table in measurement order. Earlier builders establish
// the glyphs and tokens referenced by later entries.
pub(super) fn panel_table(f: &impl Measurements) -> Read<F> {
    let mut table = F::object([]);
    for &kind in registry::PANELS {
        table.put(kind, panels::build(f, kind)?);
    }
    Ok(table)
}
