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
#[path = "../around/modifiers.rs"]
mod modifiers;
#[path = "../around/modules.rs"]
mod modules;
#[path = "../around/moving.rs"]
mod moving;
#[path = "../around/picked.rs"]
mod picked;
#[path = "../around/scroll/mod.rs"]
mod scroll;
#[path = "../around/steps.rs"]
mod steps;
#[path = "../around/stopped.rs"]
mod stopped;
#[path = "../around/surrounded.rs"]
mod surrounded;
#[path = "../around/tint.rs"]
mod tint;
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
/// The part of a reader of the surroundings that answers nothing instead of an error. A plain
/// reader has no members, so it is another reader of the same surroundings.
fn if_given(around: Js) -> Js {
    let Value::Operation(reader) = value(around) else {
        return around.field("ifGiven");
    };
    match &*reader {
        Operation::Around { step, held } if step == "surrounded.read" => {
            bind("surrounded.ifGiven", hold(held.clone()))
        }
        _ => NONE,
    }
}
fn flutter_rules() -> Outcome {
    let names: Vec<_> = dui_native_map::flutter::names().0.into_iter().collect();
    Ok(rules("flutter", NONE, &names))
}
/// A rule around an element, by its module and its name.
pub(super) fn rule(module: &str, name: &str) -> Outcome {
    let all = builtins::lasting("around", || modules::apply("all", NONE, NONE))?;
    let rule = all.field(module).field(name);
    if rule == NONE {
        let message = format!("The rules around an element have no {module}.{name}");
        return Err(failure("Error", text(&message)));
    }
    Ok(rule)
}
/// The facts of an element after the rules around it.
#[cfg(test)]
pub(super) fn facts(facts: Js, around: Js) -> Outcome {
    pair(rule("surroundings", "withSurroundings")?, facts, around)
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
        "modules" => modules::apply(name, held, args),
        "plan" => views::plan(a, at(args, 1), at(args, 2), &mut None),
        _ => Err(failure("Error", text("Unknown surrounding operation"))),
    }
}
/// The rules that other converters ask for by name, without anything bound.
pub(super) fn moment(op: &str, a: Js, b: Js, c: Js) -> Outcome {
    match op {
        "eased" => easing::eased(a, b),
        "tint" => tint::at_widget(a, b, c),
        "isMissing" => Ok(boolean(builtins::is_missing(a))),
        "isAnimation" => stopped::is_animation(a, b).map(boolean),
        "stoppedValue" => stopped::value(a, b),
        "withStoppedValues" => stopped::widget(a, b),
        _ => Err(failure("Error", text("Unknown surrounding operation"))),
    }
}
