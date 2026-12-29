//! Value readers, style groups, theme colors and Android selection rules.
use super::*;
mod constructors;
mod cupertino;
mod descriptors;
mod groups;
mod joined;
mod kinds;
mod named;
mod resolution;
mod rules;
mod selection;
mod stopped;
mod surrounded;
mod themes;
mod typed;

/// The steps of one Node process. `add` returns the index of the reply.
#[derive(Default)]
struct Steps(Vec<V>);
impl Steps {
    fn add(&mut self, step: V) -> usize {
        self.0.push(step);
        self.0.len() - 1
    }
    fn run(self) -> Vec<V> {
        run(self.0)
    }
}
/// Call any live function, for example a member of an earlier result.
fn invoke(name: Option<&str>, operation: V, args: V) -> V {
    json!(["$call", [name, operation, args]])
}
/// Call a static method of the JavaScript class `Object`.
fn object(name: Option<&str>, method: &str, args: V) -> V {
    let path = format!("android-context.androidPartRules.constructor.{method}");
    invoke(name, export(&path), args)
}
/// Hold a copy of a live object with other members. The rest stays shared.
fn spread(name: &str, base: &str, more: V) -> V {
    object(Some(name), "assign", json!([{}, reference(base), more]))
}
/// Write members of a live object in place.
fn assign(target: &str, more: V) -> V {
    object(None, "assign", json!([reference(target), more]))
}
/// Make a live object a member of itself.
fn close(target: &str) -> V {
    assign(target, json!({"self":reference(target)}))
}
/// JSON text that keeps the order of its keys.
fn raw(text: &str) -> V {
    json!({ "$json": text })
}
/// The usual `like`: a path, a value and the members of a third argument.
fn like(log: &str) -> V {
    json!({"$log":log,"names":["path","value"]})
}
fn nothing(name: &str) -> V {
    same(reference(name), export("android-host.NOTHING"))
}
fn refs(paths: &[&str]) -> V {
    paths.iter().map(|path| reference(path)).collect()
}
fn arg(value: V) -> V {
    json!({ "value": value })
}
fn dp(value: impl Into<V>) -> V {
    json!({"value":value.into(),"unit":"dp"})
}
/// The first value with the members of the second one.
fn merged(base: V, more: V) -> V {
    let mut base = base;
    for (key, value) in more.as_object().expect("members") {
        base[key] = value.clone();
    }
    base
}
fn list(value: &V) -> &[V] {
    value
        .as_array()
        .unwrap_or_else(|| panic!("a list, not {value}"))
}
fn said(value: &V) -> &str {
    value
        .as_str()
        .unwrap_or_else(|| panic!("text, not {value}"))
}
/// Whether a member is left out or `undefined`. An explicit null is neither.
fn absent(value: &V, key: &str) -> bool {
    assert!(value.is_object(), "an object, not {value}");
    value.get(key).is_none_or(|member| *member == undefined())
}
fn unresolved(row: &V) -> bool {
    !absent(row, "unresolvedStyle") && row["unresolvedStyle"].is_object()
}
/// Whether there are rows and all of them say why they are not resolved.
fn all_unresolved(reply: &V) -> bool {
    let rows = list(value(reply));
    !rows.is_empty() && rows.iter().all(unresolved)
}
fn styles(name: &str, facts: V) -> V {
    call_as(name, "style-facts.convertNativeStyles", json!([facts]))
}
fn joined_styles(name: &str, facts: V, join: V) -> V {
    call_as(
        name,
        "style-facts.convertNativeStyles",
        json!([facts, join]),
    )
}
/// The value of the only converted style.
fn only(reply: &V) -> &V {
    let rows = list(value(reply));
    assert_eq!(rows.len(), 1, "{reply}");
    &rows[0]["style"]["value"]
}
fn source(line: u32) -> V {
    json!({"syntax":"inline","text":"影",
        "location":{"file":"画","line":line,"column":1,"start":0,"end":3}})
}
/// One fact of an input such as `iOS/UIKit.UILabel.shadowColor`.
fn fact(input: &str, value: V, unit: Option<&str>, line: u32) -> V {
    let (platform, path) = input.split_once('/').expect("a platform and a path");
    let unit = unit.map_or_else(undefined, |unit| json!(unit));
    json!({"platform":platform,"path":path,"value":value,"unit":unit,"from":source(line)})
}
fn ink() -> V {
    json!([0, 1, 254, 255])
}
/// A call of an SDK function. Its arguments may be `undefined()`.
fn api(name: &str, args: V) -> V {
    json!({"api":name,"args":args})
}
/// Resolve one iOS value. `reference("name.0.value")` is the live result.
fn resolve_in(name: &str, given: V, environment: V) -> V {
    call_as(
        name,
        "native-values.resolveValues",
        json!([[{"platform":"iOS","value":given,"environment":environment}]]),
    )
}
fn resolve(name: &str, given: V) -> V {
    resolve_in(name, given, undefined())
}
fn resolved(reply: &V) -> &V {
    &value(reply)[0]["value"]
}
fn type_of(path: &str) -> V {
    call("inputs.typeOf", json!([reference(path)]))
}
fn problem_of(path: &str) -> V {
    call("inputs.problemOf", json!([reference(path)]))
}
fn descriptor(fields: V) -> V {
    api(
        "UIKit.UIFontDescriptor.init(fontAttributes:)",
        json!({"fontAttributes":arg(fields)}),
    )
}
