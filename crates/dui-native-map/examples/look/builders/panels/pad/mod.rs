//! Split views first use the measured Catalyst inspector. A wide iPad adds
//! alternate sidebar positions and top tabs from its own panel measurements.
use super::*;
pub(crate) mod columns;
mod glass;
mod sidebar;
pub(crate) mod tabs;
#[cfg(target_arch = "wasm32")]
pub(crate) use columns::wide;
#[cfg(target_arch = "wasm32")]
pub(crate) use glass::lighting;
pub(crate) use glass::shared;
#[cfg(target_arch = "wasm32")]
pub(crate) use tabs::top;
const SHADOW: &str = "0px 8px 32px 0px #00000017";
const OLD: &str = "The title and the buttons of a page in a column of the older NavigationView";
fn view() -> F {
    F::object([
        ("position", text("relative")),
        ("width", text("fill")),
        ("height", text("fill")),
        ("background", text("$systemBackground")),
    ])
}
fn own(f: &impl Measurements, token: &str, id: &str, key: &str) -> Read<F> {
    f.panel_color(token, id, key, None, true).map(|s| text(&s))
}
fn rim(f: &impl Measurements, id: &str, token: &str) -> Read<F> {
    let mut layers = Vec::new();
    for (i, depth) in [(0, "0.5"), (1, "1")] {
        let key = format!("{token}Rim{i}");
        own(f, &key, id, &format!("rim.{i}"))?;
        layers.push(format!("inset 0px 0px 0px {depth}px ${key}"));
    }
    layers.push(SHADOW.into());
    Ok(text(&layers.join(", ")))
}
fn button(f: &impl Measurements) -> Read<F> {
    let m = sample(f, "split-view.hidden-sidebar", "mark")?;
    let glass = shared(f)?;
    let surface = glass.at("surface");
    let height = value(surface, "height")?;
    let left = nearest(n(&m, "x")? + n(&m, "width")? / 2. - height / 2.);
    let style = extend(
        F::object([
            ("position", text("absolute")),
            ("left", number(left)),
            ("top", number(left)),
            ("width", number(height)),
            ("color", text("$barButton")),
        ]),
        surface.clone(),
    );
    let mark = placed(
        f,
        "sidebar-columns",
        &m,
        sidebar::draw(&m, false)?,
        left,
        left,
    )?;
    Ok(F::object([
        ("name", text("sidebar-button")),
        ("source", text("catalyst")),
        ("only", words(&["has:hiddenSidebar"])),
        ("style", style),
        ("parts", list([mark])),
    ]))
}
pub(super) fn split(f: &impl Measurements) -> Read<F> {
    let measure = |id, key, field| n(&sample(f, id, key)?, field);
    let first = measure("split-view.1024", "detail", "x")?;
    let other = measure("split-view.1366", "detail", "x")?;
    if first != other {
        return Err(format!("the sidebar column differs: {first},{other}"));
    }
    let x = measure("split-view.1024", "sidebar", "x")?;
    let last = measure("split-view.inspector", "inspector", "width")?;
    let wide = measure("split-view.inspector.wide", "inspector", "width")?;
    if last != wide {
        return Err(format!("the inspector differs: {last},{wide}"));
    }
    let open = list([
        gap(&["slot:title"], OLD),
        gap(
            &["slot:pane"],
            &format!(
                "The sidebar's glass, which floats {x} inside its column, and its button that hides it"
            ),
        ),
        gap(
            &["slot:pane"],
            "The sidebar's width in windows narrower than 1024, which the UIKit host has not measured",
        ),
        gap(
            &["slot:trailing-pane"],
            "The inspector in windows narrower than 1024, where UIKit shows it as a sheet, which the UIKit host has not measured",
        ),
    ]);
    let left = F::object([
        ("name", text("sidebar")),
        ("source", text("catalyst")),
        ("only", words(&["slot:pane"])),
        (
            "style",
            F::object([("direction", text("column")), ("width", number(first))]),
        ),
        ("slot", text("pane")),
    ]);
    let content = slot(
        "content",
        F::object([
            ("direction", text("column")),
            ("grow", number(1.)),
            ("shrink", number(1.)),
        ]),
    );
    let inspector = F::object([
        ("name", text("inspector")),
        ("source", text("measured")),
        ("only", words(&["slot:trailing-pane"])),
        (
            "style",
            F::object([
                ("direction", text("column")),
                ("shrink", number(0.)),
                ("width", number(last)),
            ]),
        ),
        ("slot", text("trailing-pane")),
    ]);
    let root = F::object([
        ("name", text("view")),
        ("style", view()),
        ("parts", list([left, content, inspector, button(f)?])),
    ]);
    Ok(F::object([
        ("source", text("split")),
        ("open", open),
        ("root", root),
    ]))
}
