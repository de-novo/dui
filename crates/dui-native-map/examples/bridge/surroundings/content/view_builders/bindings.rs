//! Construct live SDK bindings once. Functions capture Node handles, never
//! numeric indices from another Wasm invocation.
use super::*;
pub(super) fn expose(out: Js, names: &[(&str, &str)]) -> Result<(), Js> {
    for &(name, op) in names {
        put(out, name, single(port("bind"), text(op))?)
    }
    Ok(())
}
fn constants(out: Js, names: &[(&str, &str)]) -> Result<(), Js> {
    for &(name, op) in names {
        put(out, name, material::apply(op, NONE, NONE, NONE, NONE)?)
    }
    Ok(())
}
pub(super) fn helpers() -> Outcome {
    let views = fresh();
    expose(
        views,
        &[
            ("look", "view-look"),
            ("text", "view-text"),
            ("rule", "rule"),
            ("highlights", "view-highlights"),
            ("halo", "view-halo"),
            ("tinted", "view-tinted"),
        ],
    )?;
    for (key, op) in [
        ("REACH", "view-reach"),
        ("HIGHLIGHTS", "view-states"),
        ("centred", "view-centred"),
    ] {
        put(views, key, views::apply(op, NONE, NONE, NONE)?)
    }
    let material = object([("rule", views.field("rule"))]);
    expose(
        material,
        &[
            ("clone", "clone"),
            ("extend", "extend"),
            ("part", "part"),
            ("restyle", "restyle"),
            ("amount", "amount"),
            ("halo", "halo"),
            ("agrees", "agrees"),
            ("paddingOf", "paddingOf"),
        ],
    )?;
    constants(material, &[("OWN_VIEW", "own"), ("SELF_DRAWN", "self")])?;
    let older = fresh();
    for name in [
        "OWN_VIEW",
        "SELF_DRAWN",
        "agrees",
        "clone",
        "extend",
        "halo",
        "part",
        "restyle",
        "rule",
    ] {
        put(older, name, material.field(name))
    }
    expose(
        older,
        &[
            ("layers", "layers"),
            ("recolored", "recolored"),
            ("text", "text"),
            ("icon", "icon"),
            ("layered", "layered"),
        ],
    )?;
    constants(
        older,
        &[
            ("ROUND", "round"),
            ("ON_COLOR", "onColor"),
            ("ON_SURFACE", "onSurface"),
        ],
    )?;
    Ok(object([
        ("views", views),
        ("material", material),
        ("older", older),
        ("spot", actions::spot()?),
        ("compose", compose::bindings()?),
        (
            "weekdays",
            list(&["S", "M", "T", "W", "T", "F", "S"].map(text)),
        ),
        (
            "rangeShare",
            object([("times", text("value")), ("percent", numeric(100.))]),
        ),
        ("badge", theme::badge()),
    ]))
}
pub(super) fn module(name: &str) -> Outcome {
    single(
        port("load"),
        text(&format!("../../scripts/platforms/{name}.mjs")),
    )
}
pub(super) fn constructor() -> Outcome {
    let class = single(port("derive"), module("gtk-look/facts")?.field("Facts"))?;
    for (method, op) in [
        ("node", "fact-node"),
        ("view", "fact-view"),
        ("drawable", "fact-drawable"),
        ("elevation", "fact-elevation"),
        ("corner", "fact-corner"),
        ("run", "fact-run"),
        ("opacity", "fact-opacity"),
        ("textColor", "fact-text"),
    ] {
        let function = single(port("receiver"), text(op))?;
        triple(
            port("install"),
            class.field("prototype"),
            text(method),
            function,
        )?;
    }
    Ok(class)
}
pub(super) fn facts(measured: Js, colors: Js) -> Outcome {
    triple(port("construct"), constructor()?, measured, colors)
}
pub(super) fn controls() -> Outcome {
    let callbacks = fresh();
    expose(
        callbacks,
        &[
            ("mediaControls", "media-panel"),
            ("menu", "window-menu"),
            ("menuItem", "window-item"),
            ("dialog", "window-dialog"),
            ("avatar", "surface-avatar"),
            ("popover", "surface-popover"),
            ("toast", "surface-toast"),
            ("link", "surface-link"),
            ("menuSeparator", "surface-separator"),
            ("scrollbar", "surface-scrollbar"),
            ("carousel", "surface-carousel"),
            ("slider", "range-slider"),
            ("progressBar", "range-bar"),
            ("progressRing", "range-ring"),
            ("ratingBar", "range-rating"),
            ("wheel", "picker-wheel"),
            ("calendar", "picker-calendar"),
            ("datePicker", "picker-date"),
            ("timePicker", "picker-time"),
            ("divider", "list-divider"),
            ("list", "list-rows"),
            ("listRow", "list-row"),
            ("tabStrip", "list-strip"),
            ("tab", "list-tab"),
            ("textLabel", "list-label"),
            ("tooltip", "list-tooltip"),
            ("textField", "field-text"),
            ("searchField", "field-search"),
            ("dropDown", "field-dropdown"),
            ("button", "button"),
            ("iconButton", "icon-button"),
            ("toggleButton", "toggle-button"),
            ("toolbar", "action-toolbar"),
            ("toolbarButton", "action-toolbar-button"),
            ("menuButton", "action-menu"),
            ("backButton", "action-back"),
            ("zoomButton", "action-zoom"),
            ("checkbox", "choice-check"),
            ("radioButton", "choice-radio"),
            ("toggle", "choice-switch"),
        ],
    )?;
    registry::controls(callbacks)
}
fn framework() -> Outcome {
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
                "scripts/platforms/android-look/glyphs.mjs: plain geometry at the places the host measured",
            ),
        ),
    ]);
    Ok(object([
        ("sources", sources),
        ("colorsOf", single(port("bind"), text("view-colors"))?),
        ("controls", controls()?),
        ("glyphs", module("android-look/glyphs")?.field("GLYPHS")),
    ]))
}
pub(super) fn design(name: Js) -> Outcome {
    let old = match string_value(name).as_str() {
        "android-views" => return framework(),
        "android-material" => false,
        "android-material2" => true,
        _ => return fail("expected android-views, android-material or android-material2"),
    };
    let (colors, styles, controls, glyphs) = if old {
        (
            "theme-legacy",
            "theme-legacy-text",
            material2::controls()?,
            material2::glyphs()?,
        )
    } else {
        let family = module("android-material-look/controls")?;
        (
            "theme-colors",
            "theme-text",
            family.field("CONTROLS"),
            family.field("GLYPHS"),
        )
    };
    Ok(entries_cli::design(
        old,
        object([
            ("colorsOf", single(port("bind"), text(colors))?),
            ("textsOf", single(port("bind"), text(styles))?),
            ("controls", controls),
            ("glyphs", glyphs),
        ]),
    ))
}
pub(super) fn table(name: Js, measured: Js, known: Js) -> Outcome {
    let design = design(name)?;
    if equal(name, text("android-views")) {
        table::views(measured, known, design)
    } else {
        table::build(design, measured)
    }
}
