//! UIKit panels measured separately against opaque system colors.
use super::*;
mod alert;
mod bottom;
mod bubble;
mod color;
mod files;
mod formats;
pub(crate) mod layout;
mod menu;
pub(crate) mod pad;
mod palette;
mod paste;
pub(crate) mod phone;
mod popover;
mod share;
mod sheets;

fn extend(mut base: F, more: F) -> F {
    for (key, v) in more.pairs() {
        base.put(key, v.clone());
    }
    base
}

fn corners(top: f64, bottom: f64) -> F {
    F::object([
        ("borderTopLeftRadius", number(top)),
        ("borderTopRightRadius", number(top)),
        ("borderBottomLeftRadius", number(bottom)),
        ("borderBottomRightRadius", number(bottom)),
        ("cornerTopLeftShape", text("continuous")),
        ("cornerTopRightShape", text("continuous")),
        ("cornerBottomRightShape", text("continuous")),
        ("cornerBottomLeftShape", text("continuous")),
    ])
}

fn rim(f: &impl Measurements, token: &str, id: &str, name: &str) -> Read<String> {
    let mut layers = Vec::new();
    for at in 0..3 {
        let depth = round(f64::from(at + 1) / 3.);
        let color = f.panel_color(
            &format!("{token}{at}"),
            id,
            &format!("{name}.{at}"),
            None,
            false,
        )?;
        layers.push(format!("inset 0px 0px 0px {depth}px {color}"));
    }
    Ok(layers.join(", "))
}
fn gap(conditions: &[&str], what: &str) -> F {
    let mut item = F::object([]);
    if !conditions.is_empty() {
        item.put("if", words(conditions));
    }
    item.put("what", text(what));
    item
}

pub(super) fn build(f: &impl Measurements, kind: &str) -> Read<F> {
    match kind {
        "alert-dialog" => alert::over(f, true),
        "split-view" => pad::split(f),
        "stepper" => layout::stepper(f),
        "button-group" => layout::group(f),
        "drop-down-list" => layout::picker(f),
        "icon-label" => layout::labeled(f, true),
        "labeled-value" => layout::labeled(f, false),
        "bottom-sheet" => bottom::build(f),
        "color-picker" => color::build(f),
        "text-format-panel" => formats::panel(f),
        "text-format-item" => formats::item(f),
        "text-format-row" => Ok(formats::row()),
        "text-format-style" => Ok(formats::style()),
        "action-sheet" => alert::over(f, false),
        "dialog-action" | "sheet-action" => alert::action(f),
        "text-selection-toolbar" => menu::edit(f),
        "font-picker" | "dictionary-panel" => sheets::sheet(f, kind == "font-picker"),
        "paste-button" => paste::build(f),
        "share-sheet" => share::build(f),
        "file-picker" => files::panel(f),
        "document-launch-screen" => files::launch::build(f),
        "menu" => menu::panel(f),
        "menu-item" => menu::item(f),
        "menu-separator" => menu::separator(f),
        "menu-palette" => palette::palette(f),
        "menu-swatch" => palette::swatch(f),
        "popover" => popover::build(f),
        _ => Err(format!("unknown UIKit control {kind}")),
    }
}

fn apart(f: &impl Measurements, token: &str, id: &str, name: &str) -> Read<F> {
    f.panel_color(token, id, name, Some("color"), true)
        .map(|s| text(&s))
}

fn dimension(f: &impl Measurements, id: &str, key: &str) -> Read<f64> {
    value(frame(&f.case(id, &["geometry/frame"])?), key)
}
fn sample(f: &impl Measurements, id: &str, key: &str) -> Read<F> {
    let case = f.case(id, &[&format!("scenes/light/measured/{key}")])?;
    Ok(probe(&case, id, key)?.clone())
}
pub(super) fn n(m: &F, key: &str) -> Read<f64> {
    value(m, key).map(round)
}
fn shape(m: &F, draw: &str) -> Read<F> {
    directed_shape(m, draw, "right")
}
pub(super) fn directed_shape(m: &F, draw: &str, direction: &str) -> Read<F> {
    mark_shape(m, draw, direction, 0.)
}
pub(crate) fn mark_shape(m: &F, draw: &str, direction: &str, arg: f64) -> Read<F> {
    let x = n(m, "x")?;
    let y = n(m, "y")?;
    let width = n(m, "width")?;
    let height = n(m, "height")?;
    let optional = |name| m.at(name).number().map(round).unwrap_or(f64::NAN);
    let glyph = crate::marks::Mark {
        width,
        height,
        area: optional("area"),
        left: optional("leftY") - y,
        right: optional("rightY") - y,
        top: optional("topX") - x,
        bottom: optional("bottomX") - x,
    }
    .draw(draw, direction, arg, [[0.; 2]; 2])?;
    let mut shape = F::object([
        ("viewBox", text(&glyph.view)),
        ("d", text(&glyph.path)),
        ("source", text("drawn")),
    ]);
    if let Some(stroke) = glyph.stroke {
        shape.put("stroke", number(stroke));
    }
    Ok(shape)
}
fn paint(f: &impl Measurements, token: &str, id: &str, name: &str, field: Option<&str>) -> Read<F> {
    f.panel_color(token, id, name, field, false)
        .map(|s| text(&s))
}
pub(crate) fn placed(f: &impl Measurements, key: &str, m: &F, shape: F, x: f64, y: f64) -> Read<F> {
    f.glyph(key, shape)?;
    let style = F::object([
        ("position", text("absolute")),
        ("left", number(round(n(m, "x")? - x))),
        ("top", number(round(n(m, "y")? - y))),
        ("width", number(n(m, "width")?)),
        ("height", number(n(m, "height")?)),
    ]);
    Ok(F::object([
        ("name", text(key)),
        ("glyph", text(key)),
        ("style", style),
    ]))
}

fn seen(case: &F, scheme: &str, name: &str) -> Read<[f64; 3]> {
    let hex = case
        .at("scenes")
        .at(scheme)
        .at("measured")
        .string(name)
        .ok_or("Cannot read properties of undefined (reading 'slice')")?;
    let [r, g, b, _] = channels(hex);
    Ok([r, g, b].map(f64::from))
}

fn scrim(f: &impl Measurements) -> Read<()> {
    let data = f.case(
        "sheet-swiftui-medium",
        &["scenes/light/measured/scrim", "scenes/dark/measured/scrim"],
    )?;
    let veil = |scheme| -> Read<F> {
        Ok(text(&format!(
            "#000000{}",
            crate::marks::byte(255. - seen(&data, scheme, "scrim")?[0])
        )))
    };
    f.add(
        "sheetScrim",
        F::object([
            ("light", veil("light")?),
            ("dark", veil("dark")?),
            ("source", text("measured")),
        ]),
    )
}
