//! A saved model of many screens, taken apart so that a viewer reads one screen at a time.
//!
//! [`ModelParts::read`] goes over the text once. It keeps what all screens share and where each
//! component stands, so nobody has to hold the text. [`ModelParts::model_of`] puts one component
//! back into a document that is a valid model by itself.

use serde::{
    Deserialize, Deserializer,
    de::{Error as _, IgnoredAny, MapAccess, Visitor},
};
use serde_json::{Map, Value, json, value::RawValue};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    ops::Range,
};

/// The rules of all sheets. The styles were made of them, and a picture needs only the styles.
/// They are megabytes, so a part has neither them nor what points to them.
const RULES: &str = "builtCssCascade";
/// Points from a declaration to the rules that could have won.
const CANDIDATES: &str = "cascade";

/// A document without its components, and the place of each component in its text.
#[derive(Debug)]
pub struct ModelParts {
    head: Map<String, Value>,
    pieces: BTreeMap<String, Piece>,
}

#[derive(Debug)]
struct Piece {
    place: Range<usize>,
    /// The component with an empty root, for a document that only has to name it.
    empty: Value,
    root: String,
}

/// The top level of a model, with the components left as text.
struct Document<'a> {
    head: Map<String, Value>,
    components: Vec<&'a RawValue>,
}

impl<'de> Deserialize<'de> for Document<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Fields;
        impl<'de> Visitor<'de> for Fields {
            type Value = Document<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a source model")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut document = Document {
                    head: Map::new(),
                    components: Vec::new(),
                };
                let mut seen = BTreeSet::new();
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "components" => document.components = map.next_value()?,
                        RULES => {
                            map.next_value::<IgnoredAny>()?;
                        }
                        _ => {
                            document.head.insert(key.clone(), map.next_value()?);
                        }
                    }
                    if !seen.insert(key) {
                        return Err(M::Error::custom("a field is there twice"));
                    }
                }
                Ok(document)
            }
        }
        deserializer.deserialize_map(Fields)
    }
}

#[derive(Deserialize)]
struct Outline {
    id: String,
    name: String,
    location: Value,
    root: Root,
}

#[derive(Deserialize)]
struct Root {
    id: String,
}

/// What the elements of some components say about themselves.
#[derive(Default)]
struct Elements {
    ids: BTreeSet<String>,
    places: BTreeSet<Place>,
    /// The components that they draw.
    drawn: Vec<String>,
}

type Place = (String, u64, u64);

fn place(location: &Value) -> Option<Place> {
    Some((
        location["file"].as_str()?.to_owned(),
        location["line"].as_u64()?,
        location["column"].as_u64()?,
    ))
}

impl Elements {
    fn read(&mut self, value: &Value) {
        match value {
            Value::Object(fields) => {
                let text = |key: &str| fields.get(key).and_then(Value::as_str);
                if let (Some(kind), Some(id), Some(location)) =
                    (text("kind"), text("id"), fields.get("location"))
                {
                    self.ids.insert(id.to_owned());
                    self.places.extend(place(location));
                    if kind == "instance" {
                        self.drawn.extend(text("component").map(str::to_owned));
                    }
                }
                for (key, field) in fields {
                    // Most of a page is its styles, and no element is in them.
                    if key != "style" {
                        self.read(field);
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| self.read(item)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }

    fn has(&self, id: &Value) -> bool {
        id.as_str().is_some_and(|id| self.ids.contains(id))
    }
}

impl ModelParts {
    /// Takes the text of a plain model apart. It checks no more of it than that: a reader checks
    /// each document of [`Self::model_of`].
    pub fn read(text: &str) -> Result<Self, String> {
        let unreadable = |error: serde_json::Error| error.to_string();
        let mut document: Document = serde_json::from_str(text).map_err(unreadable)?;
        document.head.values_mut().for_each(leave_candidates_out);
        let mut pieces = BTreeMap::new();
        for component in document.components {
            let component = component.get();
            let outline: Outline = serde_json::from_str(component).map_err(unreadable)?;
            // A borrowed value is a part of the text itself.
            let start = component.as_ptr() as usize - text.as_ptr() as usize;
            let piece = Piece {
                place: start..start + component.len(),
                empty: json!({
                    "id": outline.id,
                    "name": outline.name,
                    "location": outline.location,
                    "root": {
                        "kind": "fragment",
                        "id": outline.root.id,
                        "children": [],
                        "location": outline.location,
                    },
                }),
                root: outline.root.id,
            };
            if pieces.insert(outline.id, piece).is_some() {
                return Err("two components have the same id".into());
            }
        }
        Ok(Self {
            head: document.head,
            pieces,
        })
    }

    /// The document without its components and without the rules of its sheets.
    pub fn head(&self) -> &Map<String, Value> {
        &self.head
    }

    pub fn into_head(self) -> Map<String, Value> {
        self.head
    }

    /// Where each component stands in the text, by its id.
    pub fn places(&self) -> impl Iterator<Item = (&str, Range<usize>)> {
        self.pieces
            .iter()
            .map(|(id, piece)| (id.as_str(), piece.place.clone()))
    }

    /// The model with the component `id` and those that it draws. All others are there with an
    /// empty root, since the screens name them. `text_at` gives the text that [`Self::read`] was
    /// given at a place.
    pub fn model_of(
        &self,
        id: &str,
        mut text_at: impl FnMut(Range<usize>) -> Result<String, String>,
    ) -> Result<Value, String> {
        if !self.pieces.contains_key(id) {
            return Err(format!("the model has no component {id:?}"));
        }
        let mut whole = BTreeMap::new();
        let mut elements = Elements::default();
        let mut wanted = vec![id.to_owned()];
        while let Some(id) = wanted.pop() {
            if whole.contains_key(&id) {
                continue;
            }
            // A component that is nowhere is for the reader to refuse.
            let Some(piece) = self.pieces.get(&id) else {
                continue;
            };
            let text = text_at(piece.place.clone())?;
            let mut component: Value =
                serde_json::from_str(&text).map_err(|error| error.to_string())?;
            if text.contains("candidateSetId") {
                leave_candidates_out(&mut component);
            }
            if component["id"] != *id {
                return Err("the saved model is not the one that was read before".into());
            }
            elements.read(&component["root"]);
            wanted.append(&mut elements.drawn);
            whole.insert(id, component);
        }
        let mut model = self.head.clone();
        if let Some((_, other)) = (self.pieces.iter()).find(|(id, _)| !whole.contains_key(*id)) {
            leave_others_out(&mut model, &whole, &elements, &other.root);
        }
        let components = self.pieces.iter().map(|(id, piece)| {
            let component = whole.remove(id);
            component.unwrap_or_else(|| piece.empty.clone())
        });
        model.insert("components".into(), Value::Array(components.collect()));
        Ok(Value::Object(model))
    }
}

fn leave_candidates_out(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            if (fields.get(CANDIDATES)).is_some_and(|one| one["candidateSetId"].is_string()) {
                fields.remove(CANDIDATES);
            }
            fields.values_mut().for_each(leave_candidates_out);
        }
        Value::Array(items) => items.iter_mut().for_each(leave_candidates_out),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Leaves out what says something about an element of a component that is not in `whole`.
fn leave_others_out(
    model: &mut Map<String, Value>,
    whole: &BTreeMap<String, Value>,
    elements: &Elements,
    other: &str,
) {
    let mut keep = |list: &str, wanted: &dyn Fn(&mut Value) -> bool| {
        if let Some(Value::Array(items)) = model.get_mut(list) {
            items.retain_mut(|item| wanted(item));
        }
    };
    keep("motion", &|motion| elements.has(&motion["target"]));
    keep("animations", &|one| elements.has(&one["target"]));
    keep("documentAncestry", &|proof| {
        elements.has(&proof["parent"]["element"]) && elements.has(&proof["child"]["element"])
    });
    keep("screens", &|screen| {
        if !screen["component"]
            .as_str()
            .is_some_and(|id| whole.contains_key(id))
            && let Some(screen) = screen.as_object_mut()
        {
            screen.remove("departures");
        }
        true
    });
    keep("edges", &|edge| {
        if elements.has(&edge["from"]) {
            return true;
        }
        // A link also counts for the other elements that were written at its place, whichever
        // page it was found on.
        let here = place(&edge["location"]).is_some_and(|place| elements.places.contains(&place));
        if here {
            edge["from"] = json!(other);
            // What the expression reads belongs to its own component.
            if edge["to"]["kind"] == "opaque" && edge["to"]["expr"]["kind"] != "literal" {
                edge["to"]["expr"] = json!({"kind": "opaque", "text": "a link of another page"});
            }
        }
        here
    });
    if (model.get("textSelection"))
        .is_some_and(|selection| !elements.has(&selection["start"]["node"]))
    {
        model.remove("textSelection");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::{SourceModel, share_styles, unshare_styles};

    const REFERENCE: &str = include_str!("../../../../fixtures/source-model/model.json");

    fn part(text: &str, id: &str) -> Value {
        let parts = ModelParts::read(text).expect("parts");
        let part = parts.model_of(id, |at| Ok(text[at].to_owned()));
        part.expect("one component")
    }

    /// Two pages with a link at the same place of their shared source.
    fn pages() -> Value {
        let mut model: Value = serde_json::from_str(REFERENCE).expect("model");
        let location = model["components"][0]["location"].clone();
        let page = |name: &str| {
            json!({"id": format!("page:{name}"), "name": name, "location": location, "root": {
                "kind": "element", "id": format!("{name}/0"), "tag": "main", "location": location,
                "style": [{"property": "color", "value": {"kind": "color", "value": "#102030"},
                    "from": {"syntax": "class", "text": "x", "location": location}}],
                "children": [{"kind": "element", "id": format!("{name}/1"), "tag": "a",
                    "children": [], "location": location}],
            }})
        };
        model["components"] = json!([page("a"), page("b")]);
        let screen = |name: &str| {
            json!({"id": format!("route:/{name}"), "name": name, "route": format!("/{name}"),
                "component": format!("page:{name}"), "origin": "syntax", "location": location})
        };
        model["screens"] = json!([screen("a"), screen("b")]);
        let edge = |id: &str, from: &str, to: Value| {
            json!({"id": id, "from": from, "kind": "link", "to": to, "origin": "syntax",
                "location": location})
        };
        model["edges"] = json!([
            edge("1", "a/1", json!({"kind": "screen", "screen": "route:/b"})),
            edge("2", "b/1", json!({"kind": "screen", "screen": "route:/a"})),
            edge(
                "3",
                "b/1",
                json!({"kind": "opaque", "expr": {"kind": "opaque", "text": "to"}})
            ),
        ]);
        model
    }

    /// The parts of `text`, put together again.
    fn together(text: &str) -> Value {
        let parts = ModelParts::read(text).expect("parts");
        let mut model = Value::Object(parts.head().clone());
        let mut components = Vec::new();
        let mut edges = BTreeMap::new();
        for (id, _) in parts.places() {
            let part = part(text, id);
            SourceModel::from_document(&part).expect("a part is a valid model");
            let sent = share_styles(part.clone()).to_string();
            let sent = serde_json::from_str(&sent).expect("sent");
            assert_eq!(unshare_styles(sent), Ok(part.clone()));
            let own = part["components"].as_array().expect("components");
            let own = own.iter().find(|component| component["id"] == *id);
            let mut elements = Elements::default();
            elements.read(&own.expect("the component")["root"]);
            components.extend(own.cloned());
            for edge in part["edges"].as_array().into_iter().flatten() {
                if elements.has(&edge["from"]) {
                    edges.insert(edge["id"].to_string(), edge.clone());
                }
            }
        }
        model["components"] = Value::Array(components);
        model["edges"] = Value::Array(edges.into_values().collect());
        model
    }

    #[test]
    fn all_parts_together_are_the_whole_model() {
        for model in [
            serde_json::from_str(REFERENCE).expect("model"),
            pages(),
            // An older map has fewer fields.
            {
                let mut old = pages();
                let fields = old.as_object_mut().expect("model");
                fields.retain(|key, _| {
                    [
                        "schemaVersion",
                        "extractor",
                        "files",
                        "screens",
                        "components",
                        "edges",
                    ]
                    .contains(&key.as_str())
                });
                old
            },
        ] {
            for text in [
                model.to_string(),
                serde_json::to_string_pretty(&model).expect("text"),
            ] {
                SourceModel::from_json(&text).expect("a valid model");
                assert_eq!(together(&text), model);
            }
        }
    }

    #[test]
    fn a_part_has_the_other_screens_without_their_pages() {
        let model = pages();
        let part = part(&model.to_string(), "page:a");
        assert_eq!(part["screens"], model["screens"]);
        assert_eq!(part["components"][0], model["components"][0]);
        assert_eq!(part["components"][1]["root"]["children"], json!([]));
        assert!(part["components"][1]["root"].get("style").is_none());
        // The links that other pages have at the same place of the source still count.
        assert_eq!(part["edges"][0], model["edges"][0]);
        assert_eq!(part["edges"][1]["to"], model["edges"][1]["to"]);
        assert_eq!(part["edges"][2]["to"]["kind"], "opaque");
        assert_eq!(part["edges"].as_array().map(Vec::len), Some(3));
    }

    #[test]
    fn the_rules_of_the_sheets_leave_with_what_points_to_them() {
        let mut model = pages();
        model["builtCssCascade"] = json!({"version": 1, "candidateSets": [
            {"id": "set", "ruleIds": ["rule"]}]});
        let style = &mut model["components"][0]["root"]["style"][0];
        style["value"] = json!({"kind": "unresolved", "text": "blue",
            "reason": "Cannot prove the winning built CSS cascade"});
        let expected = style.clone();
        style["cascade"] = json!({"cssProperty": "color", "candidateSetId": "set"});
        // The page itself has such styles too.
        let page = model["components"][0]["root"]["style"].clone();
        model["documentStyle"] = json!({"root": {"style": page}});
        let part = part(&model.to_string(), "page:a");
        assert_eq!(part["components"][0]["root"]["style"][0], expected);
        assert_eq!(part["documentStyle"]["root"]["style"][0], expected);
        assert!(part.get("builtCssCascade").is_none());
        SourceModel::from_document(&part).expect("a valid model");
    }

    #[test]
    fn a_component_comes_with_the_ones_that_it_draws() {
        let model: Value = serde_json::from_str(REFERENCE).expect("model");
        let part = part(REFERENCE, "src/Settings.tsx#Settings");
        let find = |model: &Value, id: &str| {
            let all = model["components"].as_array().expect("components");
            all.iter().find(|one| one["id"] == *id).cloned()
        };
        let toggle = "src/Settings.tsx#Toggle";
        assert_eq!(find(&part, toggle), find(&model, toggle));
        assert_ne!(
            find(&part, "src/Orders.tsx#Orders"),
            find(&model, "src/Orders.tsx#Orders")
        );
    }

    #[test]
    fn a_text_that_is_no_model_or_changed_since_gives_no_part() {
        assert!(ModelParts::read("[]").is_err());
        assert!(ModelParts::read(r#"{"components":[{"id":"a"}]}"#).is_err());
        assert!(ModelParts::read(r#"{"files":[],"files":[]}"#).is_err());
        let text = pages().to_string();
        let parts = ModelParts::read(&text).expect("parts");
        let same = |at: Range<usize>| Ok(text[at].to_owned());
        assert!(parts.model_of("page:c", same).is_err());
        let other = text.replace("page:a", "page:x");
        let changed = |at: Range<usize>| Ok(other[at].to_owned());
        assert!(parts.model_of("page:a", changed).is_err());
    }
}
