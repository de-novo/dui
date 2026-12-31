//! The steps of a proof on plain values. adapters/native-map/widget-proofs.mts runs the same
//! steps in Node. A batch that asks for anything else has no answer here.
use super::*;
use serde_json::Value as Json;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

/// A callback of a test. It notes its arguments and answers from what the test gave.
pub(crate) struct Logged {
    calls: Rc<RefCell<Vec<Value>>>,
    given: Value,
}
impl Logged {
    pub(super) fn run(&self, args: &[Js]) -> Outcome {
        let given = hold(self.given.clone());
        let first = given.field("as");
        let row = array();
        if first != NONE {
            append(row, first)
        }
        extend_array(row, list(args));
        self.calls.borrow_mut().push(value(row));
        let throws = given.field("throws");
        if throws != NONE {
            return Err(failure("Error", throws));
        }
        let fresh_one = given.field("fresh");
        if fresh_one != NONE {
            return builtins::cloned(fresh_one);
        }
        let names = given.field("names");
        if truth(names) {
            let out = fresh();
            for (place, name) in populated(names) {
                set(out, name, args.get(place as usize).copied().unwrap_or(NONE))
            }
            if let Some(&more) = args.get(length(names) as usize) {
                assign(out, more)
            }
            return Ok(out);
        }
        let table = given.field("table");
        let name = js_string(args.first().copied().unwrap_or(NONE));
        Ok(if truth(table) && own(table, name) {
            get(table, name)
        } else {
            given.field("returns")
        })
    }
}

/// Nothing: this step needs Node.
type Known<T> = Option<T>;

#[derive(Default)]
struct Steps {
    values: BTreeMap<String, Value>,
    logs: BTreeMap<String, Rc<RefCell<Vec<Value>>>>,
    replies: Vec<Value>,
}
fn word(v: Js) -> Known<String> {
    is_string(v).then(|| string_value(v))
}
fn follow(from: Js, path: impl Iterator<Item = String>) -> Known<Js> {
    let mut at = from;
    for name in path {
        if absent(at) {
            return None;
        }
        // A set tells how many items it has by another name than a list.
        let name = if is_set(at) && name == "size" {
            "length"
        } else {
            &name
        };
        at = get(at, text(name))
    }
    Some(at)
}
/// JSON with marks for what it cannot say.
fn read(json: &Json) -> Known<Js> {
    if let Some(items) = json.as_array() {
        let out = array();
        for item in items {
            append(out, read(item)?)
        }
        return Some(out);
    }
    let Some(fields) = json.as_object() else {
        return Some(hold(Value::of(json)));
    };
    let has = |name: &str| fields.contains_key(name);
    // A plain record has no `toString` that anybody calls.
    if [
        "$cycle", "$whole", "$unit", "$lookup", "$symbol", "$getter", "toString",
    ]
    .into_iter()
    .any(has)
    {
        return None;
    }
    if let Some(time) = fields.get("$date").and_then(Json::as_f64) {
        return date_host::date_at(numeric(time)).ok();
    }
    if ["$undefined", "$date", "$intl", "$number"]
        .into_iter()
        .any(has)
    {
        return Some(hold(marked(json)));
    }
    if let Some(answer) = fields.get("$callback") {
        let answer = value(read(answer)?);
        return Some(hold(Value::Operation(Operation::recorded(Ok(answer)))));
    }
    if let Some(pairs) = fields.get("$ordered") {
        return Some(record_of(read(pairs)?));
    }
    let out = fresh();
    for (name, item) in fields {
        set(out, text(name), read(item)?)
    }
    Some(out)
}
fn record_of(pairs: Js) -> Js {
    let out = fresh();
    for pair in entries(pairs) {
        set(out, at(pair, 0), at(pair, 1))
    }
    out
}
fn operation_named(name: &str) -> Known<Js> {
    runs(name).then(|| builtins::bound(name, &[]))
}
/// An export of the host, by the names that the tests use.
fn exported(name: &str) -> Known<Js> {
    let name = name
        .strip_prefix("adapters/native-map/")
        .map_or(name.to_owned(), |name| name.replace(".mts#", "."));
    if let Some(name) = name.strip_prefix('@') {
        return match name.strip_suffix("()") {
            Some(name) if runs(name) => operation(name, &[]).ok(),
            Some(_) => None,
            None => operation_named(name),
        };
    }
    if name == "content-host.content" {
        return Some(builtins::bound("steps.content", &[]));
    }
    if let Some(rule) = name.strip_prefix("content-host.ACTIONS.") {
        return Some(builtins::bound("registry.act", &[text(rule)]));
    }
    if name == "content-host.ACTIONS" {
        return host("table", &[]).ok();
    }
    // The same functions have a name in each file that hands them on.
    let short = [
        "content-host.",
        "context-proof.",
        "offline-styles.",
        "proof-host.",
    ]
    .into_iter()
    .find_map(|file| name.strip_prefix(file));
    let short = short.unwrap_or(&name);
    if [
        "controlTree",
        "convertCase",
        "convertWidget",
        "convertedScreen",
        "convertedTree",
        "emptyControl",
        "held",
        "validateNode",
    ]
    .contains(&short)
    {
        return Some(builtins::bound(&format!("steps.{short}"), &[]));
    }
    match name.as_str() {
        "convertElement" | "offline-styles.convertElement" => {
            Some(builtins::bound("convert.element", &[]))
        }
        "offline-styles.convertElements" => Some(builtins::bound("convert.elements", &[])),
        "rust.kept.nothing" => Some(builtins::nothing()),
        "inputs.typeOf" => Some(builtins::bound("steps.type", &[])),
        "inputs.problemOf" => Some(builtins::bound("steps.problem", &[])),
        "rust.call" => Some(builtins::bound("steps.wire", &[])),
        _ => {
            let method = name.strip_prefix("android-context.androidPartRules.constructor.")?;
            let known = ["assign", "entries", "freeze", "keys"].contains(&method);
            known.then(|| builtins::bound(&format!("steps.{method}"), &[]))
        }
    }
}
/// The functions of the host that a step can name.
pub(super) fn host(name: &str, args: &[Js]) -> Outcome {
    let first = args.first().copied().unwrap_or(NONE);
    let second = args.get(1).copied().unwrap_or(NONE);
    let screen = |convert| operation("screen.screen", &[first, convert]);
    let tree = |convert| Ok(screen(convert)?.field("node"));
    let convert = || builtins::bound("convert.element", &[]);
    match name {
        "controlTree" => tree(second),
        "convertedScreen" => screen(convert()),
        "convertedTree" => tree(convert()),
        "emptyControl" => tree(cases::unstyled()),
        "convertCase" => cases::case(first),
        "convertWidget" => cases::widget(first, second),
        "unstyled" => Ok(object([("style", array()), ("unresolvedStyle", array())])),
        "held" => Ok(first),
        "validateNode" => Ok(boolean(schema::problems("node", first).is_empty())),
        "type" => builtins::type_of(first),
        "problem" => builtins::problem_of(first),
        "wire" => builtins::wire(first),
        "assign" => {
            for &more in &args[1..] {
                assign(first, more)
            }
            Ok(first)
        }
        "entries" => {
            let out = array();
            for name in first.fields() {
                append(out, list(&[name, get(first, name)]))
            }
            Ok(out)
        }
        "freeze" => Ok(first),
        "keys" => Ok(keys(first)),
        "content" => operation(&string_value(first), args.get(1..).unwrap_or_default()),
        "table" => operation("registry.table", &[builtins::bound("steps.rule", &[])]),
        "rule" => Ok(builtins::bound("registry.act", &[first])),
        name => Err(actions::unknown(name)),
    }
}
/// The operations that give the same answers here as in Node.
fn runs(name: &str) -> bool {
    let areas = [
        "around",
        "catalog",
        "collections",
        "content",
        "convert",
        "dates",
        "device",
        "drawings",
        "flutter",
        "geometry",
        "icons",
        "looks",
        "moments",
        "parts",
        "plans",
        "readers",
        "registry",
        "screen",
        "sdk",
        "styles",
        "tables",
        "texts",
        "themes",
        "tree",
        "values",
        "widgets",
        "windows",
        "words",
    ];
    name.split_once('.')
        .is_some_and(|(area, _)| areas.contains(&area))
}
/// A value as a reply tells it, with marks for what JSON cannot say.
fn told(v: Js, above: &mut Vec<Js>) -> Js {
    let mark = |name: &str, what: Js| object([(name, what)]);
    if equal(v, builtins::nothing()) {
        return mark("$symbol", text("sets nothing"));
    }
    match value(v) {
        Value::Missing => return mark("$undefined", boolean(true)),
        Value::Number(number) if !number.is_finite() => return mark("$number", js_string(v)),
        Value::Number(number) if number == 0. && number.is_sign_negative() => {
            return mark("$number", text("-0"));
        }
        Value::Operation(_) => return mark("$function", boolean(true)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Text(_) | Value::Instant(_) => {
            return v;
        }
        Value::List(_) | Value::Record(_) => {}
    }
    if above.iter().any(|&known| equal(known, v)) {
        return mark("$cycle", boolean(true));
    }
    above.push(v);
    let out = if is_array(v) { array() } else { fresh() };
    for name in v.fields() {
        let item = told(get(v, name), above);
        if is_array(v) {
            append(out, item)
        } else {
            set(out, name, item)
        }
    }
    above.pop();
    out
}
fn shown(v: Js) -> Js {
    told(v, &mut Vec::new())
}

impl Steps {
    fn held(&mut self, v: Js) -> Known<Js> {
        if is_array(v) {
            let out = array();
            for item in entries(v) {
                append(out, self.held(item)?)
            }
            return Some(out);
        }
        if !matches!(value(v), Value::Record(_)) {
            return Some(v);
        }
        let given = |name: &str| Some(v.field(name)).filter(|&item| truth(item));
        if let Some(name) = given("$export") {
            return exported(&word(name)?);
        }
        if let Some(path) = given("$ref") {
            let path: Vec<_> = if is_array(path) {
                entries(path).map(string_value).collect()
            } else {
                word(path)?.split('.').map(str::to_owned).collect()
            };
            let mut path = path.into_iter();
            let name = path.next()?;
            let from = match self.values.get(&name) {
                Some(known) => hold(known.clone()),
                None => {
                    let calls = self.logs.get(&name)?.borrow();
                    list(&calls.iter().cloned().map(hold).collect::<Vec<_>>())
                }
            };
            return follow(from, path);
        }
        if let Some(name) = given("$log") {
            let rest = spread(v, NONE);
            leave_out(rest, text("$log"));
            let given = value(self.held(rest)?);
            let calls = self.logs.entry(word(name)?).or_default().clone();
            let logged = Operation::Logged(Logged { calls, given });
            return Some(hold(Value::Operation(Rc::new(logged))));
        }
        if is_string(v.field("$json")) {
            let fact = serde_json::from_str(&string_value(v.field("$json"))).ok()?;
            return Some(facts::live(&fact));
        }
        if let Some(pairs) = given("$object") {
            return Some(record_of(self.held(pairs)?));
        }
        if let Some(items) = given("$set").or(given("$map")) {
            return self.held(items);
        }
        let out = fresh();
        for name in v.fields() {
            set(out, name, self.held(get(v, name))?)
        }
        Some(out)
    }
    /// Put earlier replies of the batch into plain arguments.
    fn linked(&self, v: Js) -> Known<Js> {
        if !is_object(v) || matches!(value(v), Value::Instant(_)) {
            return Some(v);
        }
        let path = v.field("$reply");
        if truth(path) {
            let mut path = entries(path);
            let place = as_number(path.next()?) as usize;
            let from = hold(self.replies.get(place)?.clone());
            return follow(from, path.map(string_value));
        }
        for name in v.fields() {
            define(v, name, self.linked(get(v, name))?)
        }
        Some(v)
    }
    fn step(&mut self, name: &str, args: Js) -> Known<Js> {
        let known = ["$let", "$call", "$set", "$same", "$show", "$text", "$calls"];
        if !known.contains(&name) {
            let made = exported(name)?;
            let args: Vec<_> = entries(self.linked(args)?).collect();
            // An error ends the whole run in Node.
            return callback(made, &args).ok();
        }
        let args = self.held(args)?;
        let [a, b, c] = [0, 1, 2].map(|place| at(args, place));
        Some(match name {
            "$let" => {
                self.values.insert(word(a)?, value(b));
                shown(b)
            }
            "$call" => {
                let args: Vec<_> = entries(c).collect();
                if let Value::Operation(asked) = value(b)
                    && asked.is_bound("steps.content")
                    && !runs(&word(*args.first()?)?)
                {
                    return None;
                }
                let (made, reply) = match callback(b, &args) {
                    Ok(made) => (made, object([("value", shown(made))])),
                    Err(failed) => {
                        let failed = string_value(failed);
                        let (kind, message) = failed.split_once(": ").unwrap_or(("Error", &failed));
                        let error = object([("name", text(kind)), ("message", text(message))]);
                        (error, object([("error", error)]))
                    }
                };
                if is_string(a) {
                    self.values.insert(string_value(a), value(made));
                }
                reply
            }
            "$set" => {
                define(a, b, c);
                shown(a)
            }
            "$same" => boolean(equal(a, b)),
            "$show" => shown(a),
            "$text" => {
                let json = builtins::serialize(a).ok()?;
                fallback(json, builtins::nil)
            }
            _ => {
                let calls = self.logs.get(&word(a)?);
                let calls = calls
                    .map(|calls| calls.borrow().clone())
                    .unwrap_or_default();
                shown(list(&calls.into_iter().map(hold).collect::<Vec<_>>()))
            }
        })
    }
}
/// The replies to one batch, or nothing when a part of it needs Node.
pub(crate) fn batch(requests: &[Json]) -> Option<Vec<Value>> {
    scope(&[], |_| {
        let mut steps = Steps::default();
        for request in requests {
            let name = request[0].as_str()?;
            let args = read(&request[1])?;
            let reply = steps.step(name, args)?;
            steps.replies.push(value(reply));
        }
        Some(steps.replies)
    })
}
/// The replies as JSON has them.
pub(crate) fn replies(made: &[Value]) -> Vec<Json> {
    let reply = |made: &Value| match made {
        Value::Missing => serde_json::json!({"$undefined":true}),
        made => made.json(),
    };
    made.iter().map(reply).collect()
}

/// Compare with the batches that Node answered. Each line of the file has the name of the test, the
/// batch and its replies, with a tab between them.
#[test]
#[ignore = "needs a recording of the batches in DUI_BATCHES"]
fn recorded_batches_give_the_same_replies() {
    const THREADS: usize = 4;
    let file = std::env::var("DUI_BATCHES").expect("the path of the recording");
    let file = std::fs::read_to_string(file).expect("a recording");
    let lines: Vec<_> = file.lines().collect();
    let made: Vec<Option<String>> = std::thread::scope(|threads| {
        let part = |first| lines.iter().skip(first).step_by(THREADS);
        let parts: Vec<_> = (0..THREADS)
            .map(|first| {
                threads.spawn(move || part(first).filter_map(|line| compared(line)).collect())
            })
            .collect();
        let made = parts.into_iter().map(|part| part.join().expect("a part"));
        made.collect::<Vec<Vec<_>>>().concat()
    });
    let differ: Vec<_> = made.iter().flatten().collect();
    for difference in &differ {
        println!("{difference}");
    }
    let (known, all) = (made.len(), lines.len());
    let (near, differ): (Vec<_>, Vec<_>) = differ
        .into_iter()
        .partition(|told| told.starts_with(LAST_DIGIT));
    println!(
        "{known} of {all} batches ran here, {} differ, {} more only in the last digit of a number",
        differ.len(),
        near.len()
    );
    assert!(differ.is_empty());
}
/// Nothing for a batch that needs Node, and otherwise where the replies differ.
#[cfg(test)]
fn compared(line: &str) -> Option<Option<String>> {
    let mut parts = line.split('\t');
    let [test, asked, told] = [(); 3].map(|()| parts.next().expect("three parts"));
    let asked: Vec<Json> = serde_json::from_str(asked).expect("a batch");
    let made = batch(&asked)?;
    let told: dui_native_map::FactValue = serde_json::from_str(told).expect("replies");
    let (made, told) = scope(&made, |made| {
        let made = made.iter().map(|&v| if v == NONE { shown(v) } else { v });
        let made = list(&made.collect::<Vec<_>>());
        let text = |v| string_value(builtins::serialize(v).unwrap_or(NONE));
        (text(made), text(facts::live(&told)))
    });
    let at = made.bytes().zip(told.bytes()).take_while(|(a, b)| a == b);
    let from = at.count().saturating_sub(60);
    let part = |all: &str| {
        let part = all.as_bytes().iter().skip(from).take(200);
        String::from_utf8_lossy(&part.copied().collect::<Vec<_>>()).into_owned()
    };
    if made == told {
        return Some(None);
    }
    let what = if last_digit(&made, &told) {
        LAST_DIGIT
    } else {
        ""
    };
    Some(Some(format!(
        "{what}{test}\n  here {}\n  Node {}",
        part(&made),
        part(&told)
    )))
}
#[cfg(test)]
const LAST_DIGIT: &str = "only the last digit: ";
/// Whether two replies are the same but for numbers that are neighbours. The module has the sine and
/// the tangent of its own library, and a build for this machine those of the system.
#[cfg(test)]
fn last_digit(one: &str, other: &str) -> bool {
    let parts = |all: &str| -> Vec<String> {
        let digit = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e');
        let mut parts: Vec<String> = vec![String::new()];
        let mut inside = false;
        for c in all.chars() {
            if digit(c) != inside {
                inside = !inside;
                parts.push(String::new())
            }
            parts.last_mut().expect("a part").push(c)
        }
        parts
    };
    let near = |one: &String, other: &String| {
        one == other
            || match (one.parse::<f64>(), other.parse::<f64>()) {
                (Ok(one), Ok(other)) => one.to_bits().abs_diff(other.to_bits()) == 1,
                _ => false,
            }
    };
    let (one, other) = (parts(one), parts(other));
    one.len() == other.len() && one.iter().zip(&other).all(|(one, other)| near(one, other))
}
#[test]
fn only_neighbours_differ_in_the_last_digit() {
    let one = r#"{"y":48.8960787826041}"#;
    assert!(last_digit(one, r#"{"y":48.89607878260409}"#));
    for other in [
        r#"{"y":48.896078782604}"#,
        r#"{"x":48.8960787826041}"#,
        r#"{"y":"48"}"#,
    ] {
        assert!(!last_digit(one, other), "{other}");
    }
}
