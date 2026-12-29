//! What the two GTK looks take from the measurements of their reference host: the colors, the text
//! styles and the controls, each checked against the pictures while it is built.
use super::{
    glyphs,
    values::{Js, Reply, scoped},
};
use crate::round;
use dui_native_map::foundation::fact::FactValue as F;
#[path = "about.rs"]
mod about;
#[path = "bars.rs"]
mod bars;
#[path = "boxes.rs"]
mod boxes;
#[path = "buttons.rs"]
mod buttons;
#[path = "calendar.rs"]
mod calendar;
#[path = "choices.rs"]
mod choices;
#[path = "chooser.rs"]
mod chooser;
#[path = "facts.rs"]
mod facts;
#[path = "fields.rs"]
mod fields;
#[path = "font.rs"]
mod font;
#[path = "model_lists.rs"]
mod model_lists;
#[path = "overlays.rs"]
mod overlays;
#[path = "palette.rs"]
mod palette;
#[path = "panes.rs"]
mod panes;
#[path = "parts.rs"]
mod parts;
#[path = "picker.rs"]
mod picker;
#[path = "ranges.rs"]
mod ranges;
#[path = "registry.rs"]
mod registry;
pub(crate) use registry::UNMEASURED;
#[path = "rows.rs"]
mod rows;
#[path = "shortcuts.rs"]
mod shortcuts;
#[path = "window_host.rs"]
mod window_host;
/// The parts of a look that come from its measurements.
pub(crate) struct Theme {
    pub colors: F,
    pub text: Vec<(&'static str, F)>,
    pub controls: Vec<(String, F)>,
}
fn required(object: Js, key: Js) -> Reply {
    object.need(&key.text())
}
fn case(facts: Js, id: Js) -> Reply {
    let found = facts.field("cases").at(id);
    if !found.yes() {
        return Err(format!("no measured case {}", id.text()));
    }
    Ok(found)
}
fn pair([light, dark]: [Js; 2]) -> Js {
    object([("light", light), ("dark", dark)])
}
fn probe(facts: Js, id: &str, key: &str, scheme: &str) -> Reply {
    let scenes = case(facts, Js::str(id))?.field("scenes");
    let measured = required(scenes, Js::str(scheme))?.field("measured");
    let value = key.split('.').fold(measured, |v, k| v.at(Js::str(k)));
    if value == Js::UNDEFINED {
        Err(format!("{id} has no {key} in {scheme}"))
    } else {
        Ok(value)
    }
}
fn object<const N: usize>(fields: [(&'static str, Js); N]) -> Js {
    let out = Js::object();
    for (key, value) in fields {
        out.write(key, value)
    }
    out
}
fn list<const N: usize>(items: [Js; N]) -> Js {
    let out = Js::array();
    for (i, item) in items.into_iter().enumerate() {
        out.write(&i.to_string(), item)
    }
    out
}
fn mark(size: u8, path: &str, stroke: f64) -> Js {
    let out = Js::object();
    out.write("viewBox", Js::str(&format!("0 0 {size} {size}")));
    out.write("d", Js::str(path));
    out.write("source", Js::literal("drawn"));
    if stroke > 0. {
        out.write("stroke", Js::num(stroke))
    }
    out
}
/// The marks that the looks draw themselves: those of `adwaita`, and those of `gtk`.
pub(crate) fn marks(gtk: bool) -> F {
    scoped(|| {
        let out = Js::object();
        for (name, path) in glyphs::gestures() {
            out.write(&format!("gesture-{name}"), mark(64, &path, 4.));
        }
        out.write("apps", mark(48, &glyphs::apps(), 0.));
        for &(name, size, path, stroke) in glyphs::MARKS {
            out.write(name, mark(size, path, stroke));
        }
        if gtk {
            let chosen = out.field("check");
            out.write("check", mark(16, "M3.7 7.1L7.2 10.5L13.9 4.7", 3.));
            out.write("chosen", chosen);
            let dash = "M4 6H10A2 2 0 0 1 10 10H4A2 2 0 0 1 4 6Z";
            out.write("dash", mark(16, dash, 0.));
        }
        out.fact()
    })
}

/// A part that is written without reading a measurement.
fn plain(value: &F) -> Reply {
    Ok(value.into())
}
fn cell_bar(facts: Js) -> Reply {
    let id = "tree-progress-center";
    let ground = object([("ground", Js::literal("$view"))]);
    facts::paint(facts, id, "track", Js::literal("$text/0.1"), ground)?;
    facts::paint(facts, id, "fill", Js::literal("$accent"), Js::UNDEFINED)?;
    plain(&crate::gtk::cells::bar())
}
fn cell_wheel(facts: Js) -> Reply {
    let ground = object([("ground", Js::literal("$view"))]);
    let wheel = crate::gtk::cells::wheel(|i, color| {
        facts::paint(
            facts,
            "tree-spinner-0",
            &format!("spokes.{i}"),
            Js::str(color),
            ground,
        )?;
        Ok(())
    })?;
    plain(&wheel)
}

/// The text styles, whose sizes GTK answers in the host.
fn text_styles(facts: Js, gtk: bool) -> Result<Vec<(&'static str, F)>, String> {
    let bold = if gtk { "title-bar" } else { "button" };
    let styles = [
        ("body", "text-label"),
        ("bold", bold),
        ("heading", "alert-dialog-info"),
        ("small", "progress-bar-text"),
        ("head", "table"),
    ];
    let style = |(name, id)| {
        let style = facts::font(facts, Js::str(id), Js::num(0.))?;
        let entry = object([("style", style), ("source", Js::literal("measured"))]);
        Ok((name, entry.fact()))
    };
    styles.into_iter().map(style).collect()
}
/// Builds one of the looks; the builders of `gtk` run by name, as its table lists them.
pub(crate) fn theme(measured: &F, gtk: bool) -> Result<Theme, String> {
    scoped(|| {
        let measured = Js::from(measured);
        let facts = Js::object();
        facts.write("cases", measured.field("cases"));
        facts.write("colors", Js::object());
        facts.write("radiusScale", Js::num(if gtk { 1. } else { 2. }));
        let window = measured.field("colors").need("window")?.copy();
        window.write("source", Js::literal("measured"));
        let colors = object([("window", window)]);
        for (name, color) in palette::colors(facts, gtk)?.fields() {
            colors.write(&name, color);
        }
        facts.write("colors", colors);
        let text = text_styles(facts, gtk)?;
        Ok(Theme {
            colors: colors.fact(),
            text,
            controls: registry::controls(facts, gtk)?,
        })
    })
}
