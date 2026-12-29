//! Every named value, alias and value object of the Android and Compose registries converts.
use super::*;
use std::collections::{HashMap, HashSet};

pub(super) fn from() -> V {
    json!({
        "syntax": "inline", "text": "test",
        "location": {"file": "test", "line": 1, "column": 1, "start": 0, "end": 4}
    })
}

pub(super) fn fact(platform: &str, path: &str, value: V, unit: Option<&V>) -> V {
    json!({
        "platform": platform, "path": path, "value": value,
        "unit": unit.cloned().unwrap_or_else(undef), "from": from(), "direction": "ltr"
    })
}

/// The values of a theme: none, the ones given, or those of the light Compose scheme.
pub(super) enum Theme {
    None,
    Light,
    Own(V),
}

/// Converts the facts of one element.
pub(super) fn convert(facts: &[V], theme: Theme, unordered: bool) -> V {
    let mut options = json!({"unordered": unordered});
    match theme {
        Theme::None => {}
        Theme::Light => options["values"] = json!({"$reply": [0]}),
        Theme::Own(values) => options["values"] = values,
    }
    batch(vec![
        json!([
            "adapters/native-map/inputs.mts#sdkTheme",
            ["Compose", "light"]
        ]),
        json!(["convertElement", [facts, undef(), options]]),
    ])
    .remove(1)
}

/// The element and its parts.
pub(super) fn all(made: &V) -> Vec<&V> {
    std::iter::once(made).chain(list(&made["parts"])).collect()
}

pub(super) fn problems(made: &V) -> Vec<String> {
    let rows = all(made).into_iter();
    rows.flat_map(|part| list(&part["unresolvedStyle"]))
        .map(|d| word(&d["reason"]).to_owned())
        .collect()
}

/// Whether the element or a part of it has a style.
fn styled(made: &V) -> bool {
    all(made).iter().any(|e| !list(&e["style"]).is_empty())
}

/// A clip has no corner of its own as a share of the smaller side yet.
pub(super) fn gap(reason: &str) -> bool {
    reason.contains("no model property holds") || reason.contains("share of its smaller side")
}

/// These named values say that nothing is drawn differently.
const INERT: [&str; 2] = [
    "androidx.compose.ui.graphics.vector.VectorKt.DefaultTintColor",
    "androidx.compose.ui.graphics.PaintingStyle.Companion.Fill",
];

/// Puts a value in the place that `@` marks.
fn filled(template: &V, node: &V) -> V {
    match template {
        V::String(mark) if mark == "@" => node.clone(),
        V::Array(rows) => rows.iter().map(|row| filled(row, node)).collect(),
        V::Object(fields) => fields
            .iter()
            .map(|(name, item)| (name.clone(), filled(item, node)))
            .collect::<Map<_, _>>()
            .into(),
        plain => plain.clone(),
    }
}

/// A fact of the path of a use. A `{value, unit}` at the top is the plain value of the input.
fn used(platform: &str, using: &V, node: &V) -> V {
    let whole = filled(&using["value"], node);
    let path = word(&using["path"]);
    let measure = whole.as_object().filter(|fields| {
        fields.contains_key("value") && fields.keys().all(|k| k == "value" || k == "unit")
    });
    let made = match measure {
        Some(fields) => fact(platform, path, fields["value"].clone(), fields.get("unit")),
        None => fact(platform, path, whole, None),
    };
    if known(&using["size"]) {
        with(made, json!({"size": using["size"]}))
    } else {
        made
    }
}

fn theme_of(platform: &str) -> Theme {
    if platform == "Compose" {
        Theme::Light
    } else {
        Theme::Own(json!({}))
    }
}

fn fields(v: &V) -> impl Iterator<Item = (&String, &V)> {
    v.as_object().into_iter().flatten()
}

fn named() -> V {
    read("rules/input/native-values/android.v1.json")["platforms"].take()
}

fn inputs() -> V {
    read("rules/input/native-inputs/android.v1.json")["platforms"].take()
}

fn sets_nothing(reasons: &[String]) -> &str {
    reasons.first().map_or("sets nothing", String::as_str)
}

#[test]
fn every_named_value_and_every_call_converts_in_an_input_that_takes_it() {
    let light = call(
        "adapters/native-map/inputs.mts#sdkTheme",
        json!(["Compose", "light"]),
    );
    let mut failures = vec![];
    let mut count = 0;
    for group in list(&named()) {
        let platform = word(&group["platform"]);
        let unordered = platform == "Android";
        for values in list(&group["values"]) {
            let using = &values["use"];
            let from_theme = values["theme"] == true || known(&values["theme"]);
            for (path, node) in fields(&values["values"]) {
                count += 1;
                if !known(using) {
                    failures.push(format!("{platform}/{path}: no use"));
                    continue;
                }
                let facts = [used(platform, using, &json!({"api": path}))];
                let theme = if from_theme {
                    let missing = problems(&convert(&facts, Theme::None, unordered));
                    if !missing.first().is_some_and(|r| r.contains("theme sets")) {
                        failures.push(format!("{path}: a theme value was assumed"));
                    }
                    let base = if unordered { json!({}) } else { light.clone() };
                    let own = or(node, &values["sample"]);
                    Theme::Own(with(base, json!({path: own})))
                } else {
                    theme_of(platform)
                };
                let made = convert(&facts, theme, unordered);
                let reasons = problems(&made);
                let found = reasons.iter().any(|reason| !gap(reason));
                if INERT.contains(&path.as_str()) || (!reasons.is_empty() && !found) {
                    continue;
                }
                if found || !styled(&made) {
                    let reason = sets_nothing(&reasons);
                    failures.push(format!("{platform}/{path}: {reason}"));
                }
            }
        }
        for (path, one) in fields(&group["calls"]) {
            count += 1;
            if !known(&one["use"]) {
                failures.push(format!("{path}: no use"));
                continue;
            }
            // A template without a mark keeps its own value.
            let facts = [used(platform, &one["use"], &undef())];
            let made = convert(&facts, theme_of(platform), unordered);
            let reasons = problems(&made);
            let open = reasons.iter().any(|reason| !gap(reason));
            if open || (!styled(&made) && reasons.is_empty()) {
                failures.push(format!("{path}: {}", sets_nothing(&reasons)));
            }
        }
    }
    assert!(count > 0);
    assert!(failures.is_empty(), "{failures:#?}");
}

struct Registry {
    entries: Vec<V>,
    at: HashMap<String, usize>,
    reasons: V,
}

fn registry() -> Registry {
    let mut whole = read("rules/input/native.v1.json");
    let entries = list(&whole["entries"]).to_vec();
    let names = entries.iter().enumerate();
    let at = names
        .map(|(i, entry)| (word(&entry["input"]).to_owned(), i))
        .collect();
    Registry {
        entries,
        at,
        reasons: whole["reasons"].take(),
    }
}

impl Registry {
    fn rule(&self, input: &str) -> Option<&V> {
        self.at.get(input).map(|i| &self.entries[*i])
    }
}

/// Complete sample facts of the entry that defines an input. The first item is the input.
fn sample_of(entry: &V) -> Vec<V> {
    let samples = "scripts/platforms/native-samples.mjs";
    let form = json!([{"$reply": [0, 0, "entry"]}]);
    let rows = batch(vec![
        json!([format!("{samples}#formsOf"), [entry]]),
        json!([format!("{samples}#factsFor"), form]),
        json!([format!("{samples}#companions"), form]),
    ]);
    let form = &rows[0][0];
    let mut own = rows[1][0].clone();
    let others = own.as_object_mut().expect("a fact").remove("with");
    let mut base = json!({"direction": "ltr", "platform": own["platform"], "from": from()});
    for (key, value) in [("parent", &form["parent"]), ("owner", &own["owner"])] {
        if known(value) {
            base[key] = value.clone();
        }
    }
    let others = others.unwrap_or(V::Null);
    let more = list(&others).iter().chain(list(&form["others"]));
    std::iter::once(&own)
        .chain(more)
        .chain(list(&rows[2]))
        .map(|item| with(base.clone(), item.clone()))
        .collect()
}

pub(super) fn pairs<'a>(style: impl IntoIterator<Item = &'a V>) -> V {
    let rows = style.into_iter();
    rows.map(|d| json!({"property": d["property"], "value": d["value"]}))
        .collect()
}

/// The style of the part that an input writes. The selected text is a condition on the element.
fn target(made: &V, on: Option<&str>, state: &V) -> V {
    if on == Some("selectedText") {
        let rows = list(&made["style"]).iter();
        return pairs(rows.filter(|d| d["when"]["highlight"] == "selection"));
    }
    if on.is_none() && !known(state) {
        return pairs(list(&made["style"]));
    }
    let mut parts = list(&made["parts"]).iter();
    let part = parts.find(|p| p["on"].as_str() == on && p["state"] == *state);
    pairs(part.map_or(&[][..], |part| list(&part["style"])))
}

#[test]
fn every_alias_converts_like_the_input_that_defines_it() {
    let registry = registry();
    let mut failures = vec![];
    let mut count = 0;
    for group in list(&inputs()) {
        let platform = word(&group["platform"]);
        for alias in list(&group["aliases"]) {
            let name = format!("{platform}/{}", word(&alias["as"]));
            let rule = registry.rule(&name).expect("the input of an alias");
            // One field of a layer or a shadow only converts together with the others.
            if known(&rule["part"]) {
                continue;
            }
            let own = rule["on"].as_str();
            let place = alias["part"].as_str().map_or_else(
                || {
                    let parts = [own, alias["on"].as_str()];
                    let parts: Vec<_> = parts.into_iter().flatten().collect();
                    parts.join("/")
                },
                str::to_owned,
            );
            // Without an order the converter takes each fact alone, and not what a whole layer adds.
            let facts = sample_of(rule);
            let reference = convert(&facts, Theme::None, true);
            let wanted = target(&reference, own, &NULL);
            let empty = known(&rule["noEffect"]) && problems(&reference).is_empty();
            assert!(!list(&wanted).is_empty() || empty, "{name}");
            for path in list(&alias["inputs"]) {
                count += 1;
                let mut facts = facts.clone();
                facts[0]["path"] = path.clone();
                for other in &mut facts[1..] {
                    for key in ["on", "state"] {
                        let value = &alias[key];
                        other[key] = if known(value) { value.clone() } else { undef() };
                    }
                }
                let made = convert(&facts, Theme::None, true);
                let place = Some(place.as_str()).filter(|place| !place.is_empty());
                let got = target(&made, place, &alias["state"]);
                let reasons = problems(&made);
                if !equal(&got, &wanted) || !reasons.is_empty() {
                    failures.push(format!("{platform}/{path} as {name}: {got} {reasons:?}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert!(count > 600, "{count}");
}

/// The first input of a group that is a member of the value object `of`.
fn member_in<'a>(group: &'a V, of: &str) -> Option<&'a str> {
    let mut paths = list(&group["inputs"]).iter().map(word);
    paths.find(|path| {
        path.strip_prefix(of)
            .is_some_and(|rest| rest.starts_with('.'))
    })
}

// The functions that return a value object have their own parameters, which the test of the named
// values covers.
#[test]
fn a_style_resource_and_a_value_object_pass_each_member_to_its_own_input() {
    let registry = registry();
    let named = named();
    let functions: HashSet<_> = list(&named)
        .iter()
        .flat_map(|group| {
            let platform = word(&group["platform"]);
            fields(&group["calls"]).map(move |(path, _)| format!("{platform}/{path}"))
        })
        .collect();
    let inputs = inputs();
    let mut failures = vec![];
    let mut count = 0;
    for group in list(&inputs) {
        let platform = word(&group["platform"]);
        let unordered = platform == "Android";
        for bundle in list(&group["bundles"]) {
            let of = word(&bundle["of"]);
            let prefix = format!("{platform}/{of}.");
            let color = registry
                .rule(&format!("{prefix}textColor"))
                .filter(|_| unordered);
            let alias_rule = |alias: &V| {
                let name = format!("{platform}/{}", word(&alias["as"]));
                registry.rule(&name).expect("the input of an alias")
            };
            let alias = list(&group["aliases"]).iter().find(|alias| {
                !known(&alias["part"])
                    && member_in(alias, of).is_some()
                    && !known(&alias_rule(alias)["part"])
            });
            let own = registry.entries.iter().find(|entry| {
                let writes = entry["writes"].as_array();
                word(&entry["input"]).starts_with(&prefix)
                    && !known(&entry["part"])
                    && writes.is_none_or(|writes| !writes.is_empty())
            });
            let (input, path) = match (color, alias) {
                (Some(rule), _) => (Some(rule), Some("textColor")),
                (None, Some(alias)) => (Some(alias_rule(alias)), member_in(alias, of)),
                (None, None) => (own, own.map(|own| word(&own["input"]))),
            };
            let (Some(input), Some(path)) = (input, path) else {
                // Its members are value objects themselves.
                let mut bundles = list(&inputs).iter().flat_map(|g| list(&g["bundles"]));
                if !bundles.any(|bundle| member_in(bundle, of).is_some()) {
                    failures.push(format!("{of}: no member"));
                }
                continue;
            };
            let member = path.rsplit('.').next().expect("a name");
            let sample = sample_of(input);
            if sample.len() > 1 {
                continue;
            }
            let mut value = json!({"value": sample[0]["value"]});
            if known(&sample[0]["unit"]) {
                value["unit"] = sample[0]["unit"].clone();
            }
            for path in list(&bundle["inputs"]).iter().map(word) {
                if functions.contains(&format!("{platform}/{path}")) {
                    continue;
                }
                count += 1;
                let facts = [fact(platform, path, json!({member: value}), None)];
                let made = convert(&facts, theme_of(platform), unordered);
                let on = bundle["on"].as_str().unwrap_or("");
                let found = all(&made).iter().any(|part| {
                    let own = part["on"].as_str().unwrap_or("");
                    own.starts_with(on) && !list(&part["style"]).is_empty()
                });
                if !found {
                    let reasons = problems(&made);
                    let reason = sets_nothing(&reasons);
                    failures.push(format!("{path}.{member}: {reason}"));
                }
            }
        }
    }
    assert!(count > 0);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_inputs_values_and_gaps_of_the_android_files_name_each_input_once() {
    let registry = registry();
    let mut seen: HashSet<_> = registry.at.keys().cloned().collect();
    let inputs = inputs();
    assert!(!list(&inputs).is_empty());
    for group in list(&inputs) {
        let platform = word(&group["platform"]);
        for rows in ["aliases", "bundles", "unconverted"] {
            assert!(group[rows].is_array(), "{platform} {rows}");
            for row in list(&group[rows]) {
                for path in list(&row["inputs"]) {
                    let input = format!("{platform}/{}", word(path));
                    assert!(seen.insert(input.clone()), "{input}");
                    if known(&row["reason"]) {
                        assert!(
                            registry.reasons.get(word(&row["reason"])).is_some(),
                            "{input}"
                        );
                    }
                }
            }
        }
    }
}
