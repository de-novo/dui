//! The design of Material Components before Material 3. Each builder reads the
//! measured facts in emission order, so the first value that differs is named.
use super::*;
mod bars;
mod buttons;
mod choices;
mod fields;
mod panes;
mod pickers;
mod ranges;

trait Value {
    fn js(self) -> Js;
}
impl Value for Js {
    fn js(self) -> Js {
        self
    }
}
impl Value for &str {
    fn js(self) -> Js {
        text(self)
    }
}
impl Value for String {
    fn js(self) -> Js {
        text(&self)
    }
}
impl Value for f64 {
    fn js(self) -> Js {
        numeric(self)
    }
}
impl Value for i32 {
    fn js(self) -> Js {
        numeric(f64::from(self))
    }
}
/// An object or a list of the model. An expression that is no single token
/// stands in parentheses.
macro_rules! js {
    ({ $($key:ident : $value:tt),* $(,)? }) => {
        object([$((stringify!($key), js!($value))),*])
    };
    ([ $($value:tt),* $(,)? ]) => { list(&[$(js!($value)),*]) };
    ($value:expr) => { Value::js($value) };
}
use js;

/// A rule: the conditions, and what they change.
macro_rules! on {
    ([$($condition:expr),*], $style:tt) => { rule(js!([$($condition),*]), js!($style)) };
}
use on;

const ROUND: f64 = 9999.;

/// The measured case reader. Missing records fail as they do in the host.
#[derive(Clone, Copy)]
struct Facts(Js);
impl Facts {
    fn ask(self, key: &str, args: &[Js]) -> Outcome {
        facts::call(self.0, key, args)
    }
    fn size(self, id: &str) -> Outcome {
        self.ask("size", &[text(id)])
    }
    fn label(self, id: &str, index: u32) -> Outcome {
        self.ask("label", &[text(id), numeric(f64::from(index))])
    }
    fn frame(self, id: &str, index: u32) -> Outcome {
        Ok(need(self.label(id, index)?, "frame"))
    }
    fn view(self, id: &str, name: &str, index: u32) -> Outcome {
        self.ask("view", &[text(id), text(name), numeric(f64::from(index))])
    }
    fn node(self, id: &str, name: &str) -> Outcome {
        self.ask("node", &[text(id), text(name)])
    }
    fn image(self, id: &str, name: &str) -> Outcome {
        self.ask("drawable", &[text(id), text(name), text("image")])
    }
    fn probe(self, id: &str, name: &str) -> Outcome {
        self.ask("probe", &[text(id), text(name)])
    }
    fn elevation(self, id: &str) -> Outcome {
        self.ask("elevation", &[text(id)])
    }
    fn paint(self, id: &str, place: &str, color: &str) -> Outcome {
        self.ask("paint", &[text(id), text(place), text(color)])
    }
    fn ink(self, id: &str, color: &str, index: u32) -> Outcome {
        self.ask(
            "textColor",
            &[text(id), text(color), numeric(f64::from(index))],
        )
    }
}

fn need(value: Js, key: &str) -> Js {
    strict_get(value, text(key))
}
/// Reads a chain of keys, each of which fails on a missing owner as in the host.
trait Strict {
    fn need(self, key: &str) -> Js;
}
impl Strict for Js {
    fn need(self, key: &str) -> Js {
        need(self, key)
    }
}
/// An entry of a measured run. A missing or a null run is refused.
fn taken(run: Js, index: u32) -> Outcome {
    if absent(run) {
        let what = if null(run) {
            "object null"
        } else {
            "undefined"
        };
        let why = format!("{what} is not iterable (cannot read property Symbol(Symbol.iterator))");
        return Err(single(port("typeError"), text(&why))?);
    }
    Ok(at(run, index))
}
fn number(value: Js, key: &str) -> f64 {
    as_number(need(value, key))
}
fn helper(name: &str, a: Js, b: Js, c: Js, d: Js) -> Outcome {
    material::apply(name, a, b, c, d)
}
/// The entries of several lists in one.
fn joined(lists: &[Js]) -> Js {
    let out = array();
    for &one in lists {
        extend_array(out, one)
    }
    out
}
fn listed(value: Js) -> Js {
    if absent(value) { array() } else { value }
}
fn change(target: Js, key: &str) -> Js {
    if absent(target.need(key)) {
        put(target, key, array())
    }
    target.need(key)
}
fn style_of(root: Js, name: &str) -> Outcome {
    Ok(need(named(root, name)?, "style"))
}
fn named(root: Js, name: &str) -> Outcome {
    part(root, text(name))
}
fn restyled(target: Js, style: Js) {
    put(target, "style", spread(target.need("style"), style))
}
fn remove(target: Js, key: &str) -> Result<(), Js> {
    pair(port("remove"), target, text(key)).map(|_| ())
}
fn extended(from: Js, edit: impl FnOnce(Js, Js) -> Result<(), Js>) -> Outcome {
    let entry = clone_value(from)?;
    put(entry, "source", text("measured"));
    edit(entry, entry.need("root"))?;
    Ok(entry)
}
fn agrees(expected: f64, seen: Js, what: &str) -> Outcome {
    helper("agrees", numeric(expected), seen, text(what), NONE)
}
fn label(name: &str, kind: &str, style: Js) -> Outcome {
    helper("text", text(name), text(kind), style, NONE)
}
fn icon(size: impl Value, name: &str) -> Outcome {
    helper("icon", size.js(), text(name), NONE, NONE)
}
fn own_view() -> Outcome {
    helper("own", NONE, NONE, NONE, NONE)
}
/// How opaque the ripple is on an accent color and on a plain ground.
fn on_color() -> Outcome {
    helper("onColor", NONE, NONE, NONE, NONE)
}
fn on_surface() -> Outcome {
    helper("onSurface", NONE, NONE, NONE, NONE)
}
fn layers(ink: &str, shares: Js, style: Js) -> Outcome {
    helper("layers", text(ink), shares, style, NONE)
}
fn recolored(parts: Js, when: Js, ink: &str, shares: Js) -> Outcome {
    helper("recolored", parts, when, text(ink), shares)
}
/// `ink` as opaque as the ripple of `state`.
fn wash(ink: &str, shares: Js, state: &str) -> String {
    format!("{ink}/{}", string_value(shares.need(state)))
}
/// What both designs of the library share stays with the newer one.
fn shared(module: &str, name: &str, args: &[Js]) -> Outcome {
    let module = bindings::module(&format!("android-material-look/{module}"))?;
    callback(module.need(name), args)
}

const KINDS: [&str; 38] = [
    "alert-dialog",
    "badge",
    "bottom-sheet",
    "button",
    "card",
    "checkbox",
    "chip",
    "date-picker",
    "divider",
    "drop-down-list",
    "floating-action-button",
    "menu",
    "menu-button",
    "menu-item",
    "navigation-bar",
    "navigation-drawer",
    "navigation-drawer-item",
    "navigation-rail",
    "navigation-rail-item",
    "progress-bar",
    "progress-ring",
    "radio-button",
    "range-slider",
    "segment",
    "segmented-control",
    "slider",
    "snack-bar",
    "switch",
    "tab",
    "tab-bar",
    "tab-bar-item",
    "tab-strip",
    "text-field",
    "time-input",
    "time-picker",
    "toolbar-button",
    "toolbar",
    "tooltip",
];
/// Every kind the host drew in this design, in the order of the table.
pub(super) fn controls() -> Outcome {
    let out = fresh();
    for kind in KINDS {
        let builder = single(port("bind"), text(&format!("material2-{kind}")))?;
        put(out, kind, builder)
    }
    Ok(out)
}
pub(super) fn build(kind: &str, from: Js) -> Outcome {
    let facts = Facts(from.need("facts"));
    match kind {
        "alert-dialog" => panes::alert_dialog(facts),
        "badge" => panes::badge(from, facts),
        "bottom-sheet" => panes::bottom_sheet(facts),
        "button" => buttons::button(facts),
        "card" => panes::card(facts),
        "checkbox" => choices::checkbox(from, facts),
        "chip" => choices::chip(facts),
        "date-picker" => pickers::date(from),
        "divider" => panes::divider(from, facts),
        "drop-down-list" => fields::drop_down_list(from, facts),
        "floating-action-button" => buttons::floating(facts),
        "menu" => panes::menu(facts),
        "menu-button" => shared("menu-actions", "menuButton", &[from]),
        "menu-item" => panes::menu_item(from, facts),
        "navigation-bar" => bars::navigation_bar(from, facts),
        "navigation-drawer" => bars::drawer(facts),
        "navigation-drawer-item" => bars::drawer_item(facts),
        "navigation-rail" => bars::rail(facts),
        "navigation-rail-item" => bars::rail_item(facts),
        "progress-bar" => ranges::progress_bar(from, facts),
        "progress-ring" => ranges::progress_ring(from, facts),
        "radio-button" => choices::radio_button(from, facts),
        "range-slider" => ranges::range_slider(from, facts),
        "segment" => buttons::segment(facts),
        "segmented-control" => buttons::segmented_control(facts),
        "slider" => ranges::slider(from, facts),
        "snack-bar" => panes::snack_bar(facts),
        "switch" => choices::switch(from, facts),
        "tab" => bars::tab(facts),
        "tab-bar" => bars::tab_bar(facts),
        "tab-bar-item" => bars::tab_bar_item(facts),
        "tab-strip" => bars::tab_strip(),
        "text-field" => fields::text_field(from, facts),
        "time-input" => pickers::time(from, "timeInput"),
        "time-picker" => pickers::time(from, "timePicker"),
        "toolbar-button" => single(
            shared("menu-actions", "toolbarButton", &[text("$textPrimary")])?,
            from,
        ),
        "toolbar" => bars::toolbar(from, facts),
        "tooltip" => panes::tooltip(from, facts),
        _ => fail(&format!("no builder of {kind}")),
    }
}
/// Plain geometry at the places the host shows.
pub(super) fn glyphs() -> Outcome {
    let check = js!({
        viewBox: "0 0 24 24",
        // Two bars of 2 with square ends, which a line of the look does not have.
        d: "M3.4 13.4L9 19L21 7L19.6 5.6L9 16.2L4.8 12Z",
        source: "drawn",
    });
    let circled = js!({
        viewBox: "0 0 24 24",
        d: "M5.53 13.34L9.19 17L17.66 8.53",
        stroke: 1.5,
        source: "drawn",
    });
    let close = js!({
        viewBox: "0 0 18 18",
        d: "M9 1A8 8 0 0 1 9 17A8 8 0 0 1 9 1ZM5 6.13L7.87 9L5 11.87L6.13 13L9 10.13L11.87 13L13 11.87L10.13 9L13 6.13L11.87 5L9 7.87L6.13 5Z",
        source: "drawn",
    });
    Ok(js!({
        barCut: (bars::cut_glyph()?),
        chipCheck: check,
        chipCircledCheck: circled,
        chipClose: close,
    }))
}
