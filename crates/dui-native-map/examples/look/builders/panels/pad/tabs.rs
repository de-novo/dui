//! Add the top capsule to existing tab styles and keep the original parts
//! visible only when the tab bar is below the page.
use super::*;
const TOP: &str = "has:top-tabs";
const PINNED: &str = "variant:pinned";
const BAR: &str = "tabs-top";
const SHORT: &str = "tabs-top-sidebar";
fn capsule(f: &impl Measurements) -> Read<F> {
    let shadow = rim(f, BAR, "topTabs")?;
    let mark = sample(f, SHORT, "toggle")?;
    let style = F::object([
        ("height", number(44.)),
        ("padding", number(5.)),
        ("borderRadius", number(22.)),
        ("background", own(f, "topTabsFill", BAR, "fill")?),
        ("boxShadow", shadow),
    ]);
    let button = F::object([
        ("position", text("relative")),
        ("width", number(55.)),
        ("height", number(34.)),
        ("color", apart(f, "topTabsButton", SHORT, "toggle")?),
    ]);
    let glyph = placed(
        f,
        "tabs-sidebar",
        &mark,
        sidebar::draw(&mark, true)?,
        418.,
        5.,
    )?;
    let toggle = F::object([
        ("name", text("sidebar-button")),
        ("only", words(&["has:sidebar-button"])),
        ("style", button),
        ("parts", list([glyph])),
    ]);
    let tab = F::object([
        ("name", text("tab")),
        ("repeat", text("slot:content")),
        ("slot", text("item")),
    ]);
    let capsule = F::object([
        ("name", text("capsule")),
        ("style", style),
        ("parts", list([toggle, tab])),
    ]);
    Ok(F::object([
        ("name", text("top-tabs")),
        ("only", words(&[TOP])),
        (
            "style",
            F::object([("height", number(44.)), ("justifyContent", text("center"))]),
        ),
        ("parts", list([capsule])),
    ]))
}
fn below(root: &F) -> Vec<F> {
    root.at("parts")
        .items()
        .iter()
        .map(|part| {
            let mut out = part.clone();
            append(&mut out, "only", text("!has:top-tabs"));
            out
        })
        .collect()
}
pub(crate) fn append(object: &mut F, key: &str, entry: F) {
    let mut items = object.at(key).items().to_vec();
    items.push(entry);
    object.put(key, F::List(items));
}
pub(crate) fn top(f: &impl Measurements, mut bar: F, mut item: F) -> Read<F> {
    let mut root = bar.at("root").clone();
    let mut parts = below(&root);
    parts.push(capsule(f)?);
    root.put("parts", F::List(parts));
    append(&mut bar, "hands", text("number:top-tabs"));
    append(
        &mut bar,
        "open",
        gap(
            &[TOP],
            "The bar at the top of an iPad when its tabs do not fit, which the UIKit host has not measured",
        ),
    );
    bar.put("root", root);
    let chosen = alert::word(f, SHORT, "One")?;
    let plain = alert::word(f, SHORT, "Three")?;
    let rect = chosen.at("frame");
    let mut font = extend(
        F::object([("whiteSpace", text("nowrap"))]),
        alert::font(&plain)?,
    );
    font.put("lineHeight", rect.at("height").clone());
    let mut selected = alert::font(&chosen)?;
    selected.put("lineHeight", rect.at("height").clone());
    let title = F::object([
        ("name", text("title")),
        ("only", words(&[TOP, "!variant:pinned"])),
        ("style", font),
        ("when", list([condition(&["selected"], selected)])),
        ("slot", text("label")),
    ]);
    let picture = F::object([
        ("name", text("picture")),
        ("only", words(&[TOP, PINNED])),
        ("slot", text("icon")),
    ]);
    let mut root = item.at("root").clone();
    let style = F::object([
        ("direction", text("row")),
        ("width", text("auto")),
        ("height", number(34.)),
        ("borderRadius", number(17.)),
        ("paddingX", number(round(value(rect, "x")? - 473.))),
    ]);
    append(&mut root, "when", condition(&[TOP], style));
    let pinned = F::object([
        ("width", number(50.)),
        ("paddingX", number(0.)),
        ("justifyContent", text("center")),
    ]);
    append(&mut root, "when", condition(&[TOP, PINNED], pinned));
    let mut parts = vec![title, picture];
    parts.extend(below(&root));
    root.put("parts", F::List(parts));
    item.put("root", root);
    Ok(F::object([("tab-bar", bar), ("tab-bar-item", item)]))
}
