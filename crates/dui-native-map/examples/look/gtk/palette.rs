//! Token order is observable in the generated JSON and in the first failing probe.
use super::*;

enum Source {
    Node(&'static str, usize, bool),
    Probe(&'static str, &'static str, bool),
    Measured(&'static str, &'static str),
    Variables(&'static str, &'static str),
    LinkInText,
    Grade(&'static str),
}
use Source::*;

fn entry(values: [Js; 2], source: &'static str) -> Js {
    let out = pair(values);
    out.write("source", Js::literal(source));
    out
}
fn scenes(inactive: bool) -> [&'static str; 2] {
    if inactive {
        ["light-inactive", "dark-inactive"]
    } else {
        ["light", "dark"]
    }
}
fn read_pair(
    mut read: impl FnMut(&'static str) -> Reply,
    inactive: bool,
) -> Result<[Js; 2], String> {
    let [light, dark] = scenes(inactive);
    Ok([read(light)?, read(dark)?])
}
fn asked(gtk: bool, facts: Js, id: &str, index: usize, inactive: bool) -> Result<[Js; 2], String> {
    let scenes = case(facts, Js::str(id))?.field("scenes");
    read_pair(
        |scheme| {
            let scene = scenes.field(scheme);
            // Adwaita destructured the answer. GTK accessed the property directly.
            if !gtk && (scene == Js::UNDEFINED || scene == Js::NULL) {
                type_error(Js::str(&format!(
                    "Cannot destructure property 'colors' of 'facts.case(...).scenes[scheme]' as it is {}.",
                    scene.text()
                )));
            }
            let colors = required(scene, Js::literal("colors"));
            let colors = if colors == Js::UNDEFINED || colors == Js::NULL {
                scenes.field("light").field("colors")
            } else {
                colors
            };
            Ok(required(colors, Js::num(index as f64)))
        },
        inactive,
    )
}
fn grade(out: Js, facts: Js, name: &str, id: &str) -> Result<(), String> {
    let fill = |at, scheme: &str| probe(facts, id, &format!("column.fill.{at}"), scheme);
    let high = read_pair(|s| fill(0, s), false)?;
    let low = read_pair(|s| fill(2, s), false)?;
    let end = read_pair(
        |s| {
            let a = fill(2, s)?;
            let b = fill(3, s)?;
            let mut color = String::from("#");
            for start in [1, 3, 5] {
                let channel =
                    crate::gtk::endpoint(parse_channel(a, start), parse_channel(b, start));
                if channel.is_nan() {
                    color.push_str("NaN")
                } else {
                    color += &format!("{:02x}", channel as u8)
                }
            }
            Ok(Js::str(&color))
        },
        false,
    )?;
    for (suffix, values) in [("", high), ("Low", low), ("End", end)] {
        out.set(
            Js::str(&format!("{name}{suffix}")),
            entry(values, "measured"),
        );
    }
    Ok(())
}
pub(super) fn colors(facts: Js, gtk: bool) -> Reply {
    let out = Js::object();
    for &(name, ref source) in if gtk { GTK } else { ADWAITA } {
        let value = match *source {
            Node(id, index, inactive) => entry(asked(gtk, facts, id, index, inactive)?, "measured"),
            Probe(id, key, inactive) => entry(
                read_pair(
                    |s| {
                        if gtk {
                            probe(facts, id, key, s)
                        } else {
                            let scene = case(facts, Js::str(id))?.field("scenes").field(s);
                            Ok(required(
                                required(scene, Js::literal("measured")),
                                Js::str(key),
                            ))
                        }
                    },
                    inactive,
                )?,
                "measured",
            ),
            Measured(light, dark) => entry([light, dark].map(Js::literal), "measured"),
            Variables(light, dark) => entry([light, dark].map(Js::literal), "variables"),
            LinkInText => {
                let link = asked(gtk, facts, "link", 1, false)?;
                let text = asked(gtk, facts, "button", 1, false)?;
                entry(
                    [0, 1].map(|i| {
                        Js::str(&(link[i].text() + text[i].text().get(7..).unwrap_or_default()))
                    }),
                    "measured",
                )
            }
            Grade(id) => {
                grade(out, facts, name, id)?;
                continue;
            }
        };
        if name == "accent" {
            value.write("author", Js::literal("accentColor"))
        }
        out.write(name, value);
    }
    Ok(out)
}
const GTK: &[(&str, Source)] = &[
    ("text", Node("button", 1, false)),
    ("viewText", Node("text-field", 1, false)),
    ("dimText", Node("button-disabled", 1, false)),
    ("inactiveDimText", Node("button-disabled", 1, true)),
    ("headText", Node("tree", 4, false)),
    ("iconText", Probe("search-field", "icons.0.color", false)),
    ("stepText", Probe("number-field", "icons.1.color", false)),
    ("view", Probe("text-area", "fill", false)),
    ("viewInactive", Probe("list", "view", true)),
    ("dim", Probe("button-disabled", "column.fill.1", false)),
    ("pressed", Probe("button-pressed", "column.fill.1", false)),
    ("on", Probe("toggle-button-checked", "column.fill.1", false)),
    (
        "onMoved",
        Probe("toggle-button-checked-hovered", "column.fill.1", false),
    ),
    (
        "onPressed",
        Probe("toggle-button-checked-pressed", "column.fill.1", false),
    ),
    (
        "onDim",
        Probe("toggle-button-checked-disabled", "column.fill.1", false),
    ),
    (
        "onInactive",
        Probe("toggle-button-checked", "column.fill.1", true),
    ),
    (
        "suggestedPressed",
        Probe("button-suggested-pressed", "column.fill.1", false),
    ),
    (
        "destructivePressed",
        Probe("button-destructive-pressed", "column.fill.1", false),
    ),
    (
        "checkPressed",
        Probe("checkbox-pressed", "column.fill.1", false),
    ),
    (
        "checkedPressed",
        Probe("checkbox-checked-pressed", "column.fill.2", false),
    ),
    ("flatMoved", Probe("button-flat-hovered", "fill", false)),
    ("flatPressed", Probe("button-flat-pressed", "fill", false)),
    ("raised", Grade("button")),
    ("moved", Grade("button-hovered")),
    ("suggested", Grade("button-suggested")),
    ("suggestedMoved", Grade("button-suggested-hovered")),
    ("destructive", Grade("button-destructive")),
    ("destructiveMoved", Grade("button-destructive-hovered")),
    ("check", Grade("checkbox")),
    ("checkMoved", Grade("checkbox-hovered")),
    ("checked", Grade("radio-button-checked")),
    ("checkedMoved", Grade("radio-button-checked-hovered")),
    ("header", Grade("title-bar")),
    ("line", Probe("button", "column.edge.0", false)),
    ("dimLine", Probe("button-disabled", "column.edge.0", false)),
    (
        "suggestedLine",
        Probe("button-suggested", "column.edge.0", false),
    ),
    (
        "suggestedMovedLine",
        Probe("button-suggested-hovered", "column.edge.0", false),
    ),
    (
        "destructiveLine",
        Probe("button-destructive", "column.edge.0", false),
    ),
    (
        "destructiveMovedLine",
        Probe("button-destructive-hovered", "column.edge.0", false),
    ),
    ("checkLine", Probe("checkbox", "column.edge.0", false)),
    (
        "checkedLine",
        Probe("checkbox-checked", "column.edge.0", false),
    ),
    (
        "accentLine",
        Probe("switch-checked", "knobColumn.edge.0", false),
    ),
    ("headerLine", Probe("title-bar", "line", false)),
    ("divider", Probe("divider", "line", false)),
    ("menuDivider", Probe("menu", "separator", false)),
    ("popoverLine", Probe("menu", "column.edge.0", false)),
    ("headLine", Probe("table", "headerLine", false)),
    (
        "keyLine",
        Probe("keyboard-shortcuts-window-height-6", "keyLines.0.2", false),
    ),
    (
        "keyFoot",
        Probe("keyboard-shortcuts-window-height-6", "keyLines.2.2", false),
    ),
    ("swatchLine", Measured("#0000004d", "#1b1b1b")),
    ("swatchLight", Measured("#0000001a", "#00000000")),
    ("pressShade", Measured("#00000033", "#000000")),
    ("nameSelected", Measured("#3584e44d", "#15539ecc")),
    ("spoke", Measured("#000000", "#000000")),
    ("accent", Probe("slider", "highlight", false)),
    ("onAccent", Node("list-row-selected", 1, false)),
    ("ring", Probe("button-flat-focused", "ring", false)),
    ("ringOnColor", Measured("#ffffffcc", "#ffffff4d")),
    ("link", Node("link", 1, false)),
    ("linkMoved", Node("link-hovered", 1, false)),
    ("visited", Node("link-visited", 1, false)),
    ("linkDim", Node("link-disabled", 1, false)),
    ("errorText", Node("text-field-error", 1, false)),
    ("success", Probe("gauge-100", "fill", false)),
    ("trough", Probe("slider", "trough", false)),
    ("gaugeTrough", Probe("gauge-20", "track", false)),
    ("scrollTrough", Probe("scrollbar", "trough", false)),
    ("thumb", Probe("scrollbar", "thumb", false)),
    ("knobLine", Measured("#b9b1a9", "#202020")),
    ("knobDimLine", Measured("#d7d3d0", "#272727")),
    ("knobTop", Measured("#f4f4f4", "#393939")),
    ("knobLow", Measured("#e8e8e7", "#393939")),
    (
        "attention",
        Probe("segmented-control-attention", "dot.color", false),
    ),
    ("popover", Probe("menu", "fill", false)),
    ("dialog", Probe("alert-dialog-info", "fill", false)),
    ("message", Probe("message-bar-info", "fill", false)),
    ("sidebar", Probe("navigation-sidebar", "fill", false)),
    (
        "sidebarSelected",
        Probe("navigation-sidebar", "selected", false),
    ),
    ("tableSelected", Probe("table", "selected", false)),
    ("tableSelectedInactive", Probe("table", "selected", true)),
];
const ADWAITA: &[(&str, Source)] = &[
    ("text", Node("button", 1, false)),
    ("view", Probe("text-area", "fill", false)),
    ("border", Probe("divider", "line", false)),
    ("accent", Probe("slider", "highlight", false)),
    ("onAccent", Node("button-suggested", 1, false)),
    ("accentText", Node("link", 1, false)),
    ("accentTextHovered", Node("link-hovered", 1, false)),
    ("visited", Node("link-visited", 1, false)),
    ("errorText", Node("button-destructive", 1, false)),
    ("error", Variables("#e01b24", "#c01c28")),
    ("success", Probe("gauge-100", "fill", false)),
    ("warning", Variables("#e5a50a", "#cd9309")),
    ("header", Probe("title-bar", "fill", false)),
    ("headerInactive", Probe("title-bar", "fill", true)),
    ("headerLine", Variables("#0000061f", "#0000065c")),
    ("shade", Variables("#00000612", "#00000640")),
    ("popover", Probe("menu", "fill", false)),
    ("dialog", Probe("alert-dialog-info", "fill", false)),
    ("sidebar", Variables("#ebebed", "#2e2e32")),
    ("knob", Probe("slider", "knob", false)),
    ("nameSelected", Measured("#3584e44d", "#3584e44d")),
    ("linkInText", LinkInText),
    ("spoke", Measured("#000000cc", "#000000")),
];
