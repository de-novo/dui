//! Converters on plain values, called from Rust. A rule that the Wasm bridge still needs too is
//! one source file: here it finds the same names with [`values`] behind them.
#[path = "values.rs"]
mod values;
use actions::run as operation;
use actions::{said, slot};
use basics::*;
use dates as live_dates;
pub(crate) use operations::Operation;
use read::written;
use readers::callbacks::returned;
pub(crate) use values::Value;
use values::*;
#[path = "plain/actions.rs"]
mod actions;
#[cfg(test)]
#[path = "plain/actions_tests.rs"]
mod actions_tests;
#[path = "plain/around.rs"]
mod around;
#[cfg(test)]
#[path = "plain/around_tests.rs"]
mod around_tests;
#[path = "plain/basics.rs"]
mod basics;
#[path = "plain/builtins.rs"]
mod builtins;
#[cfg(test)]
#[path = "plain/builtins_tests.rs"]
mod builtins_tests;
#[path = "plain/cases.rs"]
mod cases;
#[path = "surroundings/content/colors.rs"]
mod colors;
#[path = "surroundings/constructors/mod.rs"]
mod constructors;
#[path = "surroundings/content/convert/mod.rs"]
mod convert;
#[path = "plain/date_host.rs"]
mod date_host;
#[path = "dates/mod.rs"]
mod dates;
#[path = "plain/days.rs"]
mod days;
#[path = "device/mod.rs"]
mod device;
#[cfg(test)]
#[path = "plain/device_tests.rs"]
mod device_tests;
#[path = "surroundings/dialogs/mod.rs"]
mod dialogs;
#[path = "around/easing.rs"]
mod easing;
#[path = "plain/facts.rs"]
mod facts;
#[path = "surroundings/content/geometry/mod.rs"]
mod geometry;
#[path = "surroundings/content/groups.rs"]
mod groups;
#[path = "plain/language.rs"]
mod language;
#[path = "surroundings/content/live_tree/mod.rs"]
mod live_tree;
#[path = "plain/motion.rs"]
mod motion;
#[path = "surroundings/navigation/mod.rs"]
mod navigation;
#[cfg(test)]
#[path = "plain/navigation_tests.rs"]
mod navigation_tests;
#[path = "plain/operations.rs"]
mod operations;
#[path = "surroundings/content/palette.rs"]
mod palette;
#[path = "surroundings/content/prepared.rs"]
mod prepared;
#[path = "plain/projection.rs"]
mod projection;
#[path = "surroundings/content/read.rs"]
mod read;
#[path = "readers/mod.rs"]
mod readers;
#[path = "surroundings/content/rich/mod.rs"]
mod rich;
#[path = "plain/sampler.rs"]
pub(crate) mod sampler;
#[path = "plain/schema.rs"]
mod schema;
#[path = "surroundings/content/screens/mod.rs"]
mod screens;
#[cfg(test)]
#[path = "plain/sdk_tests.rs"]
mod sdk_tests;
#[path = "surroundings/content/selected.rs"]
mod selected;
#[path = "surroundings/shortcuts/mod.rs"]
mod shortcuts;
#[cfg(test)]
#[path = "plain/shortcuts_tests.rs"]
mod shortcuts_tests;
#[path = "surroundings/content/stepper.rs"]
mod stepper;
#[path = "plain/steps.rs"]
pub(crate) mod steps;
#[path = "surroundings/content/styles/mod.rs"]
mod styles;
#[path = "surroundings/content/themes/mod.rs"]
mod themes;
#[path = "surroundings/windows/mod.rs"]
mod windows;
#[cfg(test)]
#[path = "plain/windows_tests.rs"]
mod windows_tests;
#[path = "plain/word_host.rs"]
mod word_host;
#[path = "surroundings/content/words/mod.rs"]
mod words;
#[cfg(test)]
#[path = "plain/words_tests.rs"]
mod words_tests;

/// What the style converter asks of the other areas. The live one gets them from Node.
fn wanted(name: &str) -> Outcome {
    match name {
        "source" | "validate" => Ok(builtins::bound(&format!("schema.{name}"), &[])),
        "withSurroundings" => around::rule("surroundings", name),
        _ => around::rule("modifiers", name),
    }
}

/// Run an operation on dates by its name.
pub(crate) fn date(op: &str, args: &[Value]) -> Result<Value, String> {
    scope(args, |args| match dates::run(op, list(args)) {
        Ok(made) => Ok(value(made)),
        Err(failed) => Err(string_value(failed)),
    })
}

/// Run an operation on words by its name.
pub(crate) fn word(op: &str, args: &[Value]) -> Result<Value, String> {
    scope(args, |args| match words::run(op, list(args)) {
        Ok(made) => Ok(value(made)),
        Err(failed) => Err(string_value(failed)),
    })
}

/// Run an operation of the tables or of the device rules by its name, such as `catalog.name`.
pub(crate) fn content_operation(name: &str, args: &[Value]) -> Result<Value, String> {
    scope(args, |args| {
        actions::run(name, args).map(value).map_err(string_value)
    })
}
/// Whether two values are the same one, not only equal in content.
pub(crate) fn same(a: &Value, b: &Value) -> bool {
    scope(&[a.clone(), b.clone()], |args| equal(args[0], args[1]))
}
/// A list of two values.
pub(crate) fn both(a: &Value, b: &Value) -> Value {
    scope(&[a.clone(), b.clone()], |args| value(list(args)))
}
/// A record of these members.
pub(crate) fn record<const N: usize>(members: [(&str, &Value); N]) -> Value {
    scope(&[], |_| {
        value(object(
            members.map(|(name, item)| (name, hold(item.clone()))),
        ))
    })
}
/// Write a member of a record.
pub(crate) fn put(owner: &Value, name: &str, item: &Value) {
    scope(&[owner.clone(), item.clone()], |args| {
        set(args[0], text(name), args[1])
    })
}
/// A member by its path, with a dot between the names.
pub(crate) fn part(owner: &Value, path: &str) -> Value {
    scope(std::slice::from_ref(owner), |args| {
        value(path.split('.').fold(args[0], Js::field))
    })
}
/// Run an operation on the labels of keyboard shortcuts by its name.
pub(crate) fn label(op: &str, args: &[Value]) -> Result<Value, String> {
    scope(args, |args| {
        let arg = |place: usize| args.get(place).copied().unwrap_or(NONE);
        let made = shortcuts::label(op, arg(0), arg(1));
        made.map(value).map_err(string_value)
    })
}
/// The font that a description names.
pub(crate) fn font(description: &Value) -> Result<Value, String> {
    scope(std::slice::from_ref(description), |args| {
        let request = object([("constructor", text("description")), ("value", args[0])]);
        builtins::answer(request).map(value).map_err(string_value)
    })
}
/// The content actions that run here.
const DIALOGS: [&str; 3] = ["aboutPages", "license", "pickedFont"];
const SHORTCUTS: [&str; 9] = [
    "activator",
    "appButtons",
    "gesture",
    "installed",
    "keyColumns",
    "keys",
    "shortcut",
    "shownSection",
    "signs",
];
/// Whether [`content`] knows the action.
pub(crate) fn acts(op: &str) -> bool {
    DIALOGS.contains(&op) || SHORTCUTS.contains(&op)
}
/// Run a content action by its name: what it found for the control, and its answer.
pub(crate) fn content(op: &str, read: &Value, context: &Value) -> Result<Value, String> {
    scope(&[read.clone(), context.clone()], |args| {
        let found = object([
            ("slots", fresh()),
            ("numbers", fresh()),
            ("children", array()),
        ]);
        let act = if DIALOGS.contains(&op) {
            dialogs::act
        } else {
            shortcuts::act
        };
        let answer = act(op, found, args[0], args[1]).map_err(string_value)?;
        Ok(value(object([("found", found), ("answer", answer)])))
    })
}

/// Run a rule of the navigation, or of the windows, sheets and tables, on a control that has some
/// parts already: those parts with what the rule adds, and its answer.
pub(crate) fn added(op: &str, found: &Value, read: &Value, context: &Value) -> Outcomes {
    scope(&[found.clone(), read.clone(), context.clone()], |args| {
        let act = if NAVIGATION.contains(&op) {
            navigation::act
        } else {
            windows::act
        };
        let answer = act(op, args[0], args[1], args[2]).map_err(string_value)?;
        Ok((value(args[0]), value(answer)))
    })
}
const NAVIGATION: [&str; 6] = [
    "accessories",
    "buttons",
    "outline",
    "pagePictures",
    "stack",
    "tabs",
];
type Outcomes = Result<(Value, Value), String>;

/// Call an operation that a converter gave out.
pub(crate) fn call(operation: &Value, args: &[Value]) -> Result<Value, String> {
    scope(args, |args| {
        let made = callback(hold(operation.clone()), args);
        made.map(value).map_err(string_value)
    })
}
/// The date that an ISO text names.
pub(crate) fn day(iso: &str) -> Value {
    scope(&[], |_| match date_host::date_at(text(iso)) {
        Ok(date) => value(date),
        Err(failed) => panic!("{}", string_value(failed)),
    })
}
/// Read JSON with marks for what it cannot say: `$date` with an ISO text, `$intl` with the
/// language of a formatter, `$number` with the name of one, and `$undefined`.
pub(crate) fn marked(json: &serde_json::Value) -> Value {
    let mark = |name: &str| json.get(name).and_then(serde_json::Value::as_str);
    if let Some(iso) = mark("$date") {
        return day(iso);
    }
    if let Some(tag) = mark("$intl") {
        let options = serde_json::json!({"locale":tag,"options":{"timeZone":"UTC"}});
        return Value::of(&options);
    }
    if let Some(name) = mark("$number") {
        return Value::Number(match name {
            "infinity" => f64::INFINITY,
            name => scope(&[], |_| as_number(text(name))),
        });
    }
    if json.get("$undefined").is_some() {
        return Value::Missing;
    }
    scope(&[], |_| {
        value(if let Some(items) = json.as_array() {
            let items: Vec<_> = items.iter().map(|item| hold(marked(item))).collect();
            list(&items)
        } else if let Some(entries) = json.as_object() {
            let out = fresh();
            for (name, item) in entries {
                set(out, text(name), hold(marked(item)))
            }
            out
        } else {
            hold(Value::of(json))
        })
    })
}
/// The value with its members in their order, as the shipped crate reads it.
pub(crate) fn ordered(given: &Value) -> dui_native_map::FactValue {
    date_host::fact_of(given)
}

/// Run a converter on JSON.
fn run(
    args: &[&serde_json::Value],
    convert: impl FnOnce(&[Js]) -> Outcome,
) -> Result<Value, String> {
    let args: Vec<_> = args.iter().map(|arg| Value::of(arg)).collect();
    scope(&args, |args| match convert(args) {
        Ok(made) => Ok(value(made)),
        Err(failed) => Err(string_value(failed)),
    })
}
