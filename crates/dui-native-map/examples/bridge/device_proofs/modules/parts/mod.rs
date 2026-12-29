//! Controls, their parts, and the content that rules put into them.
use super::*;
use serde::de::{Deserializer as _, MapAccess, Visitor};
mod app_tint;
mod appearance;
mod apple_styles;
mod compose_parts;
mod content_limits;
mod content_values;
mod control_inputs;
mod declared_parts;
mod dialog_buttons;
mod flutter_parts;
mod flutter_states;
mod native_parts;
mod offered_room;
mod part_names;
mod part_owners;
mod prepared_widgets;
mod scroll_room;
mod shown_states;

const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

fn convert() -> V {
    export("offline-styles.convertElement")
}
/// An input object that keeps the key order of its text.
fn ordered(text: &str) -> V {
    json!({ "$json": text })
}
/// The place of the widget in most of these tests.
fn main_dart() -> V {
    json!({"file":"main.dart","line":1,"column":1,"start":0,"end":1})
}
/// Where the style of a part comes from.
fn source() -> V {
    json!({"syntax":"inline","text":"part","location":main_dart()})
}
/// A member as a caller in Node reads it: an absent one is `undefined`.
fn member(value: &V, key: &str) -> V {
    assert!(value.is_object(), "an object, not {value}");
    value.get(key).cloned().unwrap_or_else(undefined)
}
fn list(value: &V) -> &Vec<V> {
    value
        .as_array()
        .unwrap_or_else(|| panic!("a list, not {value}"))
}
/// One member of every item. An item without it gives `undefined`.
fn each(items: &V, key: &str) -> V {
    list(items).iter().map(|item| member(item, key)).collect()
}
/// A list that may be absent or `undefined`, but nothing else.
fn optional(value: &V, key: &str) -> V {
    let found = member(value, key);
    if found == undefined() {
        return json!([]);
    }
    list(&found);
    found
}
/// The text of a value inside a template string.
fn written(value: &V) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}
fn has(value: &V, part: &str) {
    let text = value.as_str().expect("text");
    assert!(text.contains(part), "{text:?} has no {part:?}");
}
/// What each part of a control says, such as `track selected background #ff0000ff`.
fn said(element: &V) -> Vec<String> {
    list(&optional(&element["control"], "parts"))
        .iter()
        .map(|entry| {
            let mut words = vec![written(&entry["part"])];
            words.extend(list(&optional(entry, "state")).iter().map(written));
            words.extend(list(&entry["style"]).iter().map(|one| {
                let value = member(&one["value"], "value");
                format!("{} {}", written(&one["property"]), written(&value))
            }));
            words.join(" ")
        })
        .collect()
}
/// The last value of each part, in the order in which the parts first appear.
fn last_in_order(parts: &V) -> Vec<(String, V)> {
    let mut found: Vec<(String, V)> = Vec::new();
    for entry in list(parts) {
        let name = written(&entry["part"]);
        let style = list(&entry["style"]).last().expect("a style of the part");
        let value = member(&style["value"], "value");
        match found.iter_mut().find(|(known, _)| *known == name) {
            Some((_, held)) => *held = value,
            None => found.push((name, value)),
        }
    }
    found
}
/// What counts in the end: the last one for each part.
fn last(element: &V) -> V {
    let parts = optional(&element["control"], "parts");
    V::Object(last_in_order(&parts).into_iter().collect())
}
/// A length. Its short form counts only with the members in this order.
fn dp(value: i32) -> V {
    json!({"$object":[["value",value],["unit","dp"]]})
}
/// The element of a Flutter widget with these style inputs, from `[path, value, state]`.
fn built(kind: &str, given: V, inputs: V) -> V {
    let facts: V = list(&inputs)
        .iter()
        .map(|input| {
            let path = format!("material.{}", input[0].as_str().expect("a path"));
            let mut fact =
                json!({"platform":"Flutter","path":path,"value":input[1],"from":source()});
            if let Some(state) = input.get(2) {
                fact["state"] = state.clone();
            }
            fact
        })
        .collect();
    tree(
        json!({"platform":"flutter","type":format!("material.{kind}"),"arguments":given,
            "facts":facts,"location":main_dart()}),
        convert(),
    )
}
/// The keys of an object in the order of its serialized text. The wire reply
/// proves that no `undefined` member is missing from that text.
fn keys(shown: &V, text: &V) -> Vec<String> {
    struct Keys;
    impl<'de> Visitor<'de> for Keys {
        type Value = Vec<String>;
        fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
            out.write_str("an object")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut found = Vec::new();
            while let Some((key, _)) = map.next_entry::<String, V>()? {
                found.push(key);
            }
            Ok(found)
        }
    }
    let text = text.as_str().expect("serialized object");
    let found = serde_json::Deserializer::from_str(text)
        .deserialize_map(Keys)
        .expect("keys of the object");
    assert_eq!(found.len(), shown.as_object().expect("an object").len());
    found
}
/// A rules file of the repository.
fn rules(path: &str) -> V {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules");
    let text = std::fs::read_to_string(root.join(path)).expect("a rules file");
    serde_json::from_str(&text).expect("rules")
}
