//! Build inputs from the native registry, independently of the recorded converter output.
pub(crate) mod rows;
mod values;
use dui_native_map::FactValue as F;
pub(crate) use rows::{elements, records};
use serde_json::{Value as V, json};
use std::sync::LazyLock;
use values::{role, scalar, structure};

fn text(v: &V) -> &str {
    v.as_str().unwrap_or_default()
}
fn list(v: &V) -> &[V] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn one_or_many(v: &V) -> &[V] {
    v.as_array()
        .map_or_else(|| std::slice::from_ref(v), Vec::as_slice)
}
fn fields(v: &V) -> impl Iterator<Item = (&String, &V)> {
    v.as_object().into_iter().flatten()
}
fn merge(mut base: V, extra: &V) -> V {
    for (k, v) in fields(extra) {
        base[k] = v.clone()
    }
    base
}
fn dp(value: i32) -> V {
    json!({"value":value,"unit":"dp"})
}
fn constant(key: &str) -> V {
    match key {
        "true" => json!(true),
        "false" => json!(false),
        "null" => V::Null,
        _ => key.parse::<i64>().map_or_else(|_| json!(key), V::from),
    }
}

// Object order selects the first allowed constant and the order of conditional forms.
// Integer property names precede the other names in ascending order.
fn ordered(v: &F) -> V {
    match v {
        F::List(items) => items.iter().map(ordered).collect(),
        F::Record(items) => {
            let mut result = json!({});
            for (key, item) in items {
                if matches!(key.as_str(), "values" | "cases" | "fields" | "needs")
                    && let F::Record(pairs) = item
                {
                    let mut keys: Vec<_> = pairs.iter().map(|(k, _)| k).collect();
                    keys.sort_by_key(|s| {
                        s.parse::<u32>()
                            .ok()
                            .filter(|n| n.to_string() == **s)
                            .unwrap_or(u32::MAX)
                    });
                    result[format!("{key}Keys")] = json!(keys);
                }
                result[key] = ordered(item);
            }
            result
        }
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => v.to_json(),
    }
}
static REGISTRY: LazyLock<V> = LazyLock::new(|| {
    ordered(
        &serde_json::from_str(include_str!("../../../../rules/input/native.v1.json"))
            .expect("native registry"),
    )
});
fn lookup(input: &V) -> &'static V {
    let entries = list(&REGISTRY["entries"]);
    &entries[entries
        .binary_search_by_key(&text(input), |e| text(&e["input"]))
        .expect("registered companion")]
}

fn forms(e: &V) -> Vec<V> {
    let Some(by) = list(&e["writes"]).iter().find_map(|w| w.get("by")) else {
        return vec![json!({"entry":e,"others":[]})];
    };
    let mut forms = vec![];
    for key in list(&by["casesKeys"]) {
        let case = &by["cases"][text(key)];
        if case.is_null() || case["values"] == json!({}) {
            continue;
        }
        let mut entry = e.clone();
        entry["writes"] = list(&e["writes"])
            .iter()
            .filter_map(|w| {
                let Some(condition) = w.get("by") else {
                    return Some(w.clone());
                };
                let members = &condition["cases"][text(key)];
                if members.is_null() {
                    return None;
                }
                let mut write = merge(w.clone(), members);
                write.as_object_mut().expect("write").remove("by");
                Some(write)
            })
            .collect();
        let form = if by["input"] == "@parent" {
            json!({"entry":entry,"others":[],"parent":key})
        } else {
            let other = fact(&by["input"], json!({"value":constant(text(key))}));
            json!({"entry":entry,"others":[other]})
        };
        forms.push(form);
    }
    forms
}

// The original generator deduplicates serialized facts, so (left, right)
// and (right, left) are two writes even when their final values coincide.
struct Arguments {
    values: V,
    order: Vec<String>,
}
impl Arguments {
    fn put(&mut self, name: &str, value: V) {
        if self.values.get(name).is_none() {
            self.order.push(name.to_owned());
        }
        self.values[name] = value;
    }
}
fn give(args: &mut Arguments, name: &str, w: &V) {
    let (name, value) = structure(w).unwrap_or_else(|| (name, scalar(w)));
    if args.values.get(name).is_none() {
        args.put(name, value)
    }
}

fn arguments(e: &V, w: &V) -> Arguments {
    let writes = list(&e["writes"]);
    let mut args = Arguments {
        values: json!({}),
        order: Vec::new(),
    };
    let k = text(&w["kind"]);
    let field = text(&w["field"]);
    if let Some((name, value)) = structure(w) {
        args.put(name, value)
    } else if w.get("fields").is_some() {
        for name in list(&w["fieldsKeys"]).iter().map(text) {
            let f = &w["fields"][name];
            args.put(text(f), role(k, name, true))
        }
    } else {
        let source = writes
            .iter()
            .find(|other| k == "constant" && other["field"] == field && other["kind"] != "constant")
            .unwrap_or(w);
        args.put(field, scalar(source))
    }
    if let Some(equal) = w["equal"].as_str() {
        args.put(equal, args.values[field].clone())
    }
    if let Some(name) = w["when"]["field"].as_str() {
        args.put(name, json!({"value":w["when"]["any"][0]}))
    }
    for name in list(&w["needsKeys"]).iter().map(text) {
        let allowed = &w["needs"][name];
        if allowed == true {
            give(
                &mut args,
                name,
                writes
                    .iter()
                    .find(|s| s["field"] == name)
                    .expect("needed field"),
            )
        } else {
            args.put(name, json!({"value":allowed[0]}))
        }
    }
    for names in list(&e["required"]) {
        let choices = one_or_many(names);
        if choices.iter().any(|n| args.values.get(text(n)).is_some()) {
            continue;
        }
        let name = text(&choices[0]);
        if let Some(allowed) = e["accepts"].get(name) {
            args.put(name, json!({"value":allowed[0]}))
        } else {
            give(
                &mut args,
                name,
                writes
                    .iter()
                    .find(|s| s["field"] == name && s["kind"] != "constant")
                    .expect("required field"),
            )
        }
    }
    for (name, allowed) in fields(&e["accepts"]) {
        if args.values.get(name).is_some() && w["when"]["field"] != *name {
            args.values[name]["value"] = allowed[0].clone()
        }
    }
    for other in writes {
        if let Some(when) = other.get("when")
            && !list(&when["any"]).contains(&args.values[text(&when["field"])]["value"])
        {
            continue;
        }
        let f = text(&other["field"]);
        if let Some(equal) = other["equal"].as_str()
            && args.values.get(f).is_some()
            && args.values.get(equal).is_none()
        {
            args.put(equal, args.values[f].clone())
        }
        if fields(&other["fields"]).any(|(_, field)| args.values.get(text(field)).is_some()) {
            for name in list(&other["fieldsKeys"]).iter().map(text) {
                let field = &other["fields"][name];
                if args.values.get(text(field)).is_none() {
                    args.put(text(field), role(text(&other["kind"]), name, false))
                }
            }
        }
    }
    args
}

fn fact(input: &V, value: V) -> V {
    let (platform, path) = text(input).split_once('/').expect("platform/input");
    merge(
        json!({"platform":platform,"path":path,"from":{"syntax":"inline","text":"sample","location":{"file":"sample","line":1,"column":1,"start":0,"end":6}}}),
        &value,
    )
}

fn values_for(e: &V) -> Vec<V> {
    if let Some(special) = values::special(e) {
        return special;
    }
    let Some(writes) = e["writes"].as_array() else {
        if e.get("part").is_some() {
            return vec![];
        }
        return vec![match text(&e["kind"]) {
            "composeShadow" => {
                json!({"value":{"offset":{"x":-2,"y":1},"color":[0,1,254,255],"blurRadius":5},"unit":"px"})
            }
            "cssShadows" => {
                json!({"value":[{"x":-2,"y":1,"color":[0,1,254,255],"blur":5}],"unit":"px"})
            }
            "attributedShadow" => {
                json!({"value":{"shadowOffset":{"width":-2,"height":1},"shadowColor":[0,1,254,255],"shadowBlurRadius":5},"unit":"dp"})
            }
            _ => scalar(e),
        }];
    };
    if writes.is_empty() {
        if !e["noEffect"].is_object() {
            return vec![
                e["noEffect"]
                    .get(0)
                    .map_or_else(|| json!({}), |v| json!({"value":v})),
            ];
        }
        let mut args = json!({});
        for name in list(&e["required"]).iter().flat_map(one_or_many) {
            args[text(name)] = json!({"value":e["accepts"][text(name)][0]})
        }
        for (name, v) in fields(&e["noEffect"]) {
            args[name] = json!({"value":v[0]})
        }
        return vec![json!({"value":args})];
    }
    if writes.iter().all(|w| w["always"] == true) {
        return vec![json!({"value":{}})];
    }
    let whole = writes
        .iter()
        .all(|w| w.get("field").is_none() && w.get("fields").is_none());
    let selected = |w: &V| {
        if whole {
            !matches!(text(&w["kind"]), "constant" | "owner")
        } else {
            w["always"] != true
        }
    };
    let all = !writes.iter().any(selected);
    let mut facts = vec![];
    let mut orders = vec![];
    for w in writes.iter().filter(|w| all || selected(w)) {
        let (mut value, order) = if whole {
            (scalar(w), Vec::new())
        } else {
            let args = arguments(e, w);
            (json!({"value":args.values}), args.order)
        };
        if !whole && matches!(text(&w["kind"]), "outlineClip" | "outlineBox") {
            value["size"] = json!({"width":100,"height":60})
        }
        if !facts
            .iter()
            .zip(&orders)
            .any(|(v, o)| v == &value && o == &order)
        {
            orders.push(order);
            facts.push(value)
        }
    }
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserve_reversed_argument_order_but_remove_identical_writes() {
        let entry = json!({"input":"Compose/padding","writes":[
            {"kind":"dp","field":"left","equal":"right"},
            {"kind":"dp","field":"right","equal":"left"},
            {"kind":"dp","field":"right","equal":"left"}
        ]});
        let rows = values_for(&entry);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], rows[1]);
    }
}
