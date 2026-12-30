//! The designs of the Android tables: what each one builds, and from which facts.
use super::*;
pub(super) fn facts(measured: Js, colors: Js) -> Js {
    object([("cases", measured.field("cases")), ("colors", colors)])
}
fn framework() -> Js {
    let sources = object([
        (
            "measured",
            text(
                "rules/controls/measured/android.v1.json (scripts/platforms/android-host: the framework's own views, drawn by layoutlib)",
            ),
        ),
        (
            "drawn",
            text(
                "crates/dui-native-map/examples/look/android/glyphs.rs: plain geometry at the places the host measured",
            ),
        ),
    ]);
    object([
        ("sources", sources),
        ("colorsOf", text("view-colors")),
        ("controls", registry::controls()),
        ("glyphs", glyphs::all()),
    ])
}
pub(super) fn design(name: Js) -> Outcome {
    let old = match string_value(name).as_str() {
        "android-views" => return Ok(framework()),
        "android-material" => false,
        "android-material2" => true,
        _ => return fail("expected android-views, android-material, android-material2 or compose"),
    };
    let (colors, styles, controls, glyphs) = if old {
        (
            "theme-legacy",
            "theme-legacy-text",
            material2::controls(),
            material2::glyphs(),
        )
    } else {
        (
            "theme-colors",
            "theme-text",
            material3::controls(),
            material3::glyphs(),
        )
    };
    Ok(sources::design(
        old,
        object([
            ("colorsOf", text(colors)),
            ("textsOf", text(styles)),
            ("controls", controls),
            ("glyphs", glyphs),
        ]),
    ))
}
pub(super) fn table(name: Js, measured: Js, known: Js) -> Outcome {
    if equal(name, text("compose")) {
        return compose::table(measured, known);
    }
    let design = design(name)?;
    if equal(name, text("android-views")) {
        table::views(measured, known, design)
    } else {
        table::build(design, measured)
    }
}
