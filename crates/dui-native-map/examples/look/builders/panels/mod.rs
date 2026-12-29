//! UIKit panels measured separately against opaque system colors.
use super::*;
mod alert;
mod bubble;
mod menu;
mod palette;
mod popover;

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
        "action-sheet" => alert::over(f, false),
        "dialog-action" | "sheet-action" => alert::action(f),
        "menu" => menu::panel(f),
        "menu-item" => menu::item(f),
        "menu-separator" => menu::separator(f),
        "menu-palette" => palette::palette(f),
        "menu-swatch" => palette::swatch(f),
        "popover" => popover::build(f),
        _ => Err(format!("unknown UIKit panel {kind}")),
    }
}

fn apart(f: &impl Measurements, token: &str, id: &str, name: &str) -> Read<F> {
    f.panel_color(token, id, name, Some("color"), true)
        .map(|s| text(&s))
}
