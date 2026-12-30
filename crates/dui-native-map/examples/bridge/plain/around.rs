//! The rules around an element, on plain values. bridge/around/mod.rs has the same names for the
//! live ones, and also the rules of the platforms that do not run here yet.
use super::basics::pair;
use super::builtins::missing;
use super::*;
#[path = "../around/android/mod.rs"]
mod android;
#[path = "../around/blocks.rs"]
mod blocks;
#[path = "../around/callbacks.rs"]
mod callbacks;
#[path = "../around/engine.rs"]
mod engine;
#[path = "../around/gtk/mod.rs"]
mod gtk;
#[path = "../around/moving.rs"]
mod moving;
#[path = "../around/picked.rs"]
mod picked;
#[path = "../around/scroll/mod.rs"]
mod scroll;
#[path = "../around/steps.rs"]
mod steps;
#[path = "../around/surrounded.rs"]
mod surrounded;
#[path = "../around/views/mod.rs"]
mod views;
#[path = "../around/visual/mod.rs"]
mod visual;
use std::rc::Rc;
use steps::*;
use steps::{
    bare, channels, extend_list, fallback, in_record, mapped, node, number, or, repeated, replaced,
    rules, whole,
};

fn has(v: Js, name: Js) -> bool {
    own(v, name)
}
fn is_missing(failed: Js) -> bool {
    builtins::reason_of(failed).is_ok()
}
fn native(request: Js) -> Outcome {
    builtins::wire(request)
}
fn wrap(v: Js) -> Js {
    object([("value", v)])
}
fn bind(step: &str, held: Js) -> Js {
    let (step, held) = (step.to_owned(), value(held));
    hold(Value::Operation(Rc::new(Operation::Around { step, held })))
}
/// The registry with the rules that run here.
fn world() -> Outcome {
    builtins::lasting("around", || {
        let android = android::tables();
        let apple = views::tables()?;
        let (modules, choices) = (array(), fresh());
        for group in [
            gtk::tables(),
            apple,
            visual::tables(),
            scroll::tables(),
            android,
        ] {
            for name in group.fields() {
                let table = get(group, name);
                if string_value(name).ends_with("Choices") {
                    assign(choices, table)
                } else {
                    append(modules, table)
                }
            }
        }
        append(modules, callbacks::tables());
        let names: Vec<_> = dui_native_map::flutter::names().0.into_iter().collect();
        append(modules, rules("flutter", NONE, &names));
        let platforms = builtins::data("rules/input/native-surroundings.v1.json")?;
        assign(choices, moving::choices());
        let platforms = platforms.field("platforms");
        surrounded::world(modules, platforms, choices, bind("gtk.values", NONE))
    })
}
/// The facts of an element after the rules around it.
pub(super) fn facts(facts: Js, around: Js) -> Outcome {
    surrounded::surround(world()?, facts, around)
}
/// Run a rule. `held` is what the caller bound to it, and `args` are what follows.
pub(super) fn run(op: &str, held: Js, args: Js) -> Outcome {
    let a = at(args, 0);
    let (family, name) = op.split_once('.').unwrap_or((op, ""));
    match family {
        "number" => number(held, a),
        "callbacks" => callbacks::apply(held, a),
        "flutter" => operation("flutter.surroundings", &[a]),
        "android" => android::apply(name, held, a),
        "moving" => moving::apply(name, a),
        "gtk" => gtk::apply(name, held, a),
        "visual" => visual::apply(name, held, a),
        "views" => views::apply(name, held, a),
        "scroll" => scroll::apply(name, held, a),
        "surrounded" => surrounded::apply(name, held, args),
        _ => Err(failure("Error", text("Unknown surrounding operation"))),
    }
}
