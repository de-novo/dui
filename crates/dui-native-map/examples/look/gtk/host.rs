//! Reuse the look-tools handle table so scene reads preserve missing values and key order.
use super::*;
use crate::gtk::glyphs;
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
#[path = "rows.rs"]
mod rows;
#[path = "shortcuts.rs"]
mod shortcuts;
#[path = "window_host.rs"]
mod window_host;
#[link(wasm_import_module = "objects")]
unsafe extern "C" {
    safe fn type_error(message: Js);
    safe fn required(object: Js, key: Js) -> Js;
    safe fn parse_channel(hex: Js, start: u32) -> f64;
}
// Node distinguishes destructuring a missing scene from a direct property
// access. Preserve the original diagnostic at each destructuring site.
fn destructured_colors(scene: Js, expression: &str) -> Js {
    if scene == Js::UNDEFINED || scene == Js::NULL {
        type_error(Js::str(&format!(
            "Cannot destructure property 'colors' of '{expression}' as it is {}.",
            scene.text()
        )));
    }
    scene.field("colors")
}
fn probe(facts: Js, id: &str, key: &str, scheme: &str) -> Reply {
    let scenes = case(facts, Js::str(id))?.field("scenes");
    let measured = required(scenes, Js::str(scheme)).field("measured");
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
        out.set(Js::num(i as f64), item)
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
operation!(gtk_palette, |facts, gtk| palette::colors(facts, gtk.yes()));
operation!(gtk_marks, |_receiver| {
    let out = Js::object();
    let plain = Js::object();
    for (name, path) in glyphs::gestures() {
        let key = Js::str(&format!("gesture-{name}"));
        plain.set(key, mark(64, &path, 4.));
    }
    plain.write("apps", mark(48, &glyphs::apps(), 0.));
    for &(name, size, path, stroke) in glyphs::MARKS {
        plain.write(name, mark(size, path, stroke))
    }
    let gtk = plain.copy();
    gtk.write("check", mark(16, "M3.7 7.1L7.2 10.5L13.9 4.7", 3.));
    gtk.write("chosen", plain.field("check"));
    gtk.write(
        "dash",
        mark(16, "M4 6H10A2 2 0 0 1 10 10H4A2 2 0 0 1 4 6Z", 0.),
    );
    out.write("adwaita", plain);
    out.write("gtk", gtk);
    Ok(out)
});

fn cell_bar(facts: Js) -> Reply {
    let id = "tree-progress-center";
    let ground = object([("ground", Js::literal("$view"))]);
    facts::paint(facts, id, "track", Js::literal("$text/0.1"), ground)?;
    facts::paint(facts, id, "fill", Js::literal("$accent"), Js::UNDEFINED)?;
    transfer(&crate::gtk::cells::bar())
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
    transfer(&wheel)
}
operation!(gtk_fit, |series, durations| {
    let choices: Vec<_> = durations.items().collect();
    let mut groups = Vec::new();
    if !choices.is_empty() {
        for group in series.items() {
            // The fit reads both endpoint values before it visits any time.
            // Required property reads preserve the realm's missing-sample error.
            let first = required(group, Js::num(0.));
            let from = required(first, Js::literal("value"));
            let last = group.items().len().saturating_sub(1);
            let to = required(group.at(Js::num(last as f64)), Js::literal("value"));
            groups.push(
                group
                    .items()
                    .enumerate()
                    .map(|(i, sample)| {
                        let at = required(sample, Js::literal("at"));
                        let value = if i == 0 {
                            from
                        } else if i == last {
                            to
                        } else {
                            required(sample, Js::literal("value"))
                        };
                        (at.n(), value.n())
                    })
                    .collect(),
            );
        }
    }
    let fitted = crate::gtk::fit::fit(&groups, choices.iter().copied().map(Js::n));
    let out = Js::object();
    if let Some(index) = fitted.choice {
        out.write("easing", Js::str(&fitted.easing));
        out.write("duration", choices[index]);
    }
    out.write("off", Js::num(fitted.off));
    Ok(out)
});
