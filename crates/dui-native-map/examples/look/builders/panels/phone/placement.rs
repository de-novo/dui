//! Text positions use the three-pixel phone scale. Only the tab step and
//! selected capsule edge snap to whole points.
use super::*;
const NAV: &str = "navigation-bar";
const BAR: &str = "navigation-bar-line";
const BACK: &str = "back-button";
const BUTTON: &str = "toolbar-button";
const NAMED: &str = "navigation-bar-back-named";
const SIDE: f64 = 16.;
const PICTURED: &[&str] = &["slot:icon", "slot:label"];

fn merge_style(part: &mut F, more: F) {
    let style = extend(F::object([]), part.at("style").clone());
    part.put("style", extend(style, more));
}
// A path can skip anonymous wrappers between named parts.
fn visit(part: &mut F, in_titles: bool, edit: &impl Fn(&mut F, &str, bool)) {
    let name = part.string("name").unwrap_or_default().to_owned();
    edit(part, &name, in_titles);
    if part.has("parts") {
        let mut parts = part.at("parts").items().to_vec();
        for child in &mut parts {
            visit(
                child,
                in_titles || matches!(name.as_str(), "titles" | "titles-first"),
                edit,
            );
        }
        part.put("parts", F::List(parts));
    }
}
fn styled_root(mut control: F, edit: impl Fn(&mut F, &str, bool)) -> F {
    let mut root = control.at("root").clone();
    visit(&mut root, false, &edit);
    control.put("root", root);
    control
}
fn back(f: &impl Measurements, control: F) -> Read<F> {
    let home = alert::word(f, NAMED, "Home")?;
    let frame = home.at("frame");
    let arrow = sample(f, NAMED, "arrow")?;
    let y = n(&arrow, "y")?;
    let x = n(&arrow, "x")?;
    let margin = round(value(frame, "x")? - x - n(&arrow, "width")?);
    let mut button = styled_root(control, |part, name, _| match name {
        "bar-back" => merge_style(part, F::object([("marginTop", number(y))])),
        "label" => merge_style(
            part,
            F::object([
                ("lineHeight", frame.at("height").clone()),
                ("marginTop", frame.at("y").clone()),
                ("marginStart", number(margin)),
            ]),
        ),
        _ => {}
    });
    let id = "navigation-bar-back-named-image";
    let picture = sample(f, id, "picture")?;
    let left = n(&picture, "x")?;
    let after =
        round(value(alert::word(f, id, "Home")?.at("frame"), "x")? - left - n(&picture, "width")?);
    let padding = |x: f64| F::object([("paddingStart", number(round(x - SIDE)))]);
    let mut root = button.at("root").clone();
    let mut when = root.at("when").items().to_vec();
    for rule in &mut when {
        if rule.at("if") == &words(&["slot:label"]) {
            merge_style(rule, padding(x));
        }
    }
    when.push(condition(PICTURED, padding(left)));
    root.put("when", F::List(when));
    let mut parts = root.at("parts").items().to_vec();
    for part in &mut parts {
        if part.string("name") == Some("label") {
            append(
                part,
                "when",
                condition(PICTURED, F::object([("marginStart", number(after))])),
            );
        }
    }
    root.put("parts", F::List(parts));
    button.put("root", root);
    Ok(button)
}
fn tabs(f: &impl Measurements, control: F) -> Read<F> {
    let middle = |s: &str| -> Read<f64> {
        let label = alert::word(f, TABS, s)?;
        let frame = label.at("frame");
        Ok(value(frame, "x")? + value(frame, "width")? / 2.)
    };
    let first = middle("One")?;
    let last = middle("Three")?;
    let case = f.case(TABS, &["scenes/dark/measured/selected.end"])?;
    let edge=case.at("scenes").at("dark").at("measured").field("selected.end").ok_or("Cannot destructure property 'x' of 'facts.case(...).scenes.dark.measured.selected.end' as it is undefined.")?;
    let width = 2. * nearest(value(edge, "x")? + value(edge, "width")? - first);
    let step = nearest((last - first) / 2.);
    Ok(styled_root(control, |part, name, _| {
        if name == "item" {
            merge_style(part, F::object([("width", number(width))]));
            part.put(
                "when",
                list([condition(
                    &["!first"],
                    F::object([("marginStart", number(round(step - width)))]),
                )]),
            );
        }
    }))
}
pub(crate) fn bars(f: &impl Measurements, controls: &F) -> Read<F> {
    let title = alert::word(f, BAR, "Title")?;
    let words = alert::word(f, BAR, "Edit")?;
    let back = back(f, controls.at(BACK).clone())?;
    let item = alert::word(f, TABS, "Two")?;
    let nav = styled_root(controls.at(NAV).clone(), |part, name, inside| {
        let frame = title.at("frame");
        match name {
            "row" => merge_style(part, F::object([("paddingX", number(SIDE))])),
            "titles" | "titles-first" => {
                merge_style(part, F::object([("marginTop", frame.at("y").clone())]))
            }
            "title" if inside => merge_style(
                part,
                F::object([("lineHeight", frame.at("height").clone())]),
            ),
            _ => {}
        }
    });
    let button = controls.at(BUTTON);
    let frame = words.at("frame");
    let row = value(button.at("root").at("style"), "height")?;
    let margin = round(2. * value(frame, "y")? + value(frame, "height")? - row);
    let button = styled_root(button.clone(), |p, name, _| {
        if name == "label" {
            merge_style(
                p,
                F::object([
                    ("lineHeight", frame.at("height").clone()),
                    ("marginTop", number(margin)),
                ]),
            );
        }
    });
    let bar = controls.at(TABS);
    let placed = tabs(f, bar.clone())?;
    let capsule = bar
        .at("root")
        .at("parts")
        .items()
        .iter()
        .find(|p| p.string("name") == Some("tabs"))
        .and_then(|p| p.at("parts").items().first())
        .ok_or("tab bar has no capsule")?;
    let frame = item.at("frame");
    let top = round(value(frame, "y")? - value(capsule.at("style"), "padding")?);
    let item = styled_root(controls.at(ITEM).clone(), |p, name, _| {
        if name == "label" {
            merge_style(
                p,
                F::object([
                    ("top", number(top)),
                    ("lineHeight", frame.at("height").clone()),
                ]),
            );
        }
    });
    Ok(F::object([
        (NAV, nav),
        (BUTTON, button),
        (BACK, back),
        (TABS, placed),
        (ITEM, item),
    ]))
}
