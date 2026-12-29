//! Material colors and type scales follow the installed SDK samples.
use super::*;
use facts::whole;
use tokens::schemes;
const TEXTS: &[(&str, &str, u32)] = &[
    ("onPrimaryContainer", "floating-action-button.extended", 0),
    ("onSecondaryContainer", "button.tonal", 0),
    (
        "onTertiaryContainer",
        "floating-action-button.extended-tertiary",
        0,
    ),
    ("onTooltip", "tooltip", 0),
];
const STYLES: &[(&str, &str, u32)] = &[
    ("headlineSmall", "alert-dialog", 0),
    ("titleLarge", "navigation-bar", 0),
    ("titleMedium", "navigation-bar-subtitle", 1),
    ("titleSmall", "tab-strip", 1),
    ("bodyLarge", "menu-item", 0),
    ("bodyMedium", "alert-dialog", 1),
    ("bodySmall", "text-field-label-error", 1),
    ("labelLarge", "button", 0),
    ("labelMedium", "tab-bar", 1),
    ("labelSmall", "list-row-full", 0),
];
const PAINTS2: &[(&str, &str, &str)] = &[
    ("primary", "button", "fill"),
    ("secondary", "floating-action-button", "fill"),
    ("error", "badge", "fill"),
    ("card", "card", "fill"),
    ("menu", "menu", "fill"),
    ("bar", "tab-bar", "fill"),
    ("sheet", "bottom-sheet.plain", "fill"),
    ("dialog", "alert-dialog", "fill"),
    ("picker", "date-picker", "fill"),
    ("pickerMode", "time-picker", "mode"),
    ("snackBar", "snack-bar", "fill"),
    ("tooltip", "tooltip", "fill"),
    ("chip", "chip.assist", "fill"),
    ("chipSelected", "chip.filter-selected", "fill"),
    ("chipChosen", "chip.choice-selected", "fill"),
    ("chipDisabled", "chip.assist-disabled", "fill"),
    ("switchThumb", "switch", "thumb"),
    ("switchThumbChecked", "switch-checked", "thumb"),
    (
        "switchThumbCheckedDisabled",
        "switch-checked-disabled",
        "thumb",
    ),
    ("switchTrack", "switch", "track"),
    ("switchTrackChecked", "switch-checked", "track"),
    ("switchTrackDisabled", "switch-disabled", "track"),
    (
        "switchTrackCheckedDisabled",
        "switch-checked-disabled",
        "track",
    ),
    ("focused", "checkbox-focused", "halo"),
];
const TEXTS2: &[(&str, &str, u32)] = &[
    ("onPrimary", "button", 0),
    ("onError", "button", 0),
    ("onSecondary", "floating-action-button.extended", 0),
    ("onSurface", "checkbox-label", 0),
    ("textPrimary", "menu-item", 0),
    ("textDisabled", "menu-item-disabled", 0),
    ("textSecondary", "navigation-bar-subtitle", 1),
    ("dialogTitle", "alert-dialog", 0),
    ("onChip", "chip.assist", 0),
    ("onChipDisabled", "chip.assist-disabled", 0),
    ("onSnackBar", "snack-bar", 0),
    ("snackBarAction", "snack-bar-action", 1),
    ("onTooltip", "tooltip", 0),
];
const STYLES2: &[(&str, &str, u32)] = &[
    ("titleLarge", "navigation-bar", 0),
    ("titleMedium", "navigation-bar-subtitle", 1),
    ("titleSmall", "navigation-drawer.permanent", 1),
    ("bodyLarge", "menu-item", 0),
    ("bodyMedium", "alert-dialog", 1),
    ("bodySmall", "text-field-label-error", 1),
    ("labelLarge", "button", 0),
];
fn scene(cases: Js, id: &str, scheme: Js) -> Js {
    strict_get(strict_get(cases.field(id), text("scenes")), scheme)
}
fn measured(cases: Js, id: &str, scheme: Js) -> Js {
    strict_get(scene(cases, id, scheme), text("measured"))
}
fn paint(cases: Js, id: &str, key: &str) -> Outcome {
    schemes(|s| Ok(strict_get(measured(cases, id, s), text(key))))
}
fn colors(table: Js, cases: Js, keys: &[(&str, &str, u32)]) -> Result<(), Js> {
    for &(name, id, index) in keys {
        put(
            table,
            name,
            schemes(|s| Ok(at(strict_get(scene(cases, id, s), text("colors")), index)))?,
        )
    }
    Ok(())
}
fn highlights(cases: Js) -> Outcome {
    let out = fresh();
    for (key, id) in [
        ("rowHovered", "menu-item-hovered"),
        ("rowPressed", "menu-item-pressed"),
        ("rowFocused", "menu-item-focused"),
    ] {
        put(out, key, paint(cases, id, "fill")?)
    }
    Ok(out)
}
fn sampled(cases: Js, id: &str, x: Option<f64>) -> Outcome {
    schemes(|s| {
        let row = strict_get(measured(cases, id, s), text("row"));
        let found = entries(row)
            .find(|part| {
                let start = at(*part, 0);
                let width = at(*part, 1);
                if let Some(x) = x {
                    as_number(start) <= x && x < as_number(add(start, width))
                } else {
                    as_number(start) >= 97. && equal(width, numeric(4.))
                }
            })
            .unwrap_or(NONE);
        Ok(strict_get(found, numeric(2.)))
    })
}
fn newer(cases: Js) -> Outcome {
    let out = fresh();
    colors(out, cases, TEXTS)?;
    for (name, id) in [
        ("switchPressed", "switch-pressed"),
        ("switchFocused", "switch-focused"),
        ("switchCheckedPressed", "switch-checked-pressed"),
        ("switchCheckedFocused", "switch-checked-focused"),
    ] {
        put(out, name, paint(cases, id, "halo")?)
    }
    put(out, "tooltip", paint(cases, "tooltip", "fill")?);
    assign(out, highlights(cases)?);
    put(
        out,
        "sliderDisabledHandle",
        sampled(cases, "slider-disabled", None)?,
    );
    Ok(out)
}
fn older(input: Js) -> Outcome {
    let cases = input.field("cases");
    let window = strict_get(input.field("colors"), text("window"));
    let out = fresh();
    for name in ["background", "surface"] {
        put(
            out,
            name,
            spread(window, object([("source", text("measured"))])),
        )
    }
    for &(name, id, key) in PAINTS2 {
        put(out, name, paint(cases, id, key)?)
    }
    colors(out, cases, TEXTS2)?;
    assign(out, highlights(cases)?);
    colors(out, cases, &[("onSurfaceVariant", "tab-bar", 1)])?;
    for (name, id) in [
        ("field", "text-field-label"),
        ("fieldDisabled", "text-field-label-disabled"),
    ] {
        put(
            out,
            name,
            schemes(|s| {
                Ok(at(
                    at(strict_get(measured(cases, id, s), text("column")), 0),
                    2,
                ))
            })?,
        )
    }
    for (name, id, x) in [
        ("mark", "checkbox", 15.5),
        ("markDisabled", "checkbox-disabled", 15.5),
        ("pressed", "checkbox-pressed", 24.),
        ("checkedPressed", "radio-button-checked-pressed", 9.5),
        ("progressTrack", "progress-bar", 100.),
    ] {
        put(out, name, sampled(cases, id, Some(x))?)
    }
    Ok(out)
}
pub(super) fn badge() -> Js {
    let style = object([
        ("fontSize", numeric(10.)),
        ("fontWeight", numeric(500.)),
        ("letterSpacing", numeric(0.89)),
    ]);
    object([("style", style), ("source", text("resources"))])
}
fn typography(input: Js, base: Js, legacy: bool) -> Outcome {
    let cases = input.field("cases");
    let out = fresh();
    for &(name, id, index) in if legacy { STYLES2 } else { STYLES } {
        let labels = strict_get(strict_get(cases.field(id), text("parts")), text("labels"));
        let font = strict_get(at(labels, index), text("font"));
        let size = strict_get(font, text("size"));
        let weight = font.field("weight");
        let share = font.field("letterSpacing");
        let width = as_number(size) * if share == NONE { 0. } else { as_number(share) };
        let round = |x: f64| whole(x * 100.) / 100.;
        let spacing = if legacy {
            numeric(round(whole(width * 20.) / 20.))
        } else {
            let style = strict_get(strict_get(base.field("text"), text(name)), text("style"));
            if !equal(strict_get(style, text("fontSize")), size) {
                return fail(&format!("{name} is {}sp in {id}", string_value(size)));
            }
            let spacing = round(width);
            let known = style.field("letterSpacing");
            if (spacing - as_number(known)).abs() < 0.01 {
                known
            } else {
                numeric(spacing)
            }
        };
        let style = object([
            ("fontSize", size),
            ("fontWeight", weight),
            ("letterSpacing", spacing),
            ("fontExtentPadding", text("font-extents")),
        ]);
        if legacy && name == "labelLarge" {
            put(style, "textTransform", text("uppercase"))
        }
        put(
            out,
            name,
            object([("style", style), ("source", text("measured"))]),
        );
    }
    if legacy {
        put(out, "badge", Js(3).field("badge"))
    }
    Ok(out)
}
pub(super) fn apply(op: &str, a: Js, b: Js) -> Outcome {
    match op {
        "theme-highlights" => highlights(a),
        "theme-colors" => newer(a.field("cases")),
        "theme-legacy" => older(a),
        "theme-text" => typography(a, b, false),
        "theme-legacy-text" => typography(a, NONE, true),
        "theme-badge" => Ok(badge()),
        _ => unreachable!(),
    }
}
