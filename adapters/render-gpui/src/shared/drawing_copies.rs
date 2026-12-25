//! The inline SVG drawings of a page for the painter. As a tree of JSON values a drawing takes
//! many times the memory of its text, and it is read only when it is rasterized, so the painter
//! keeps the text. Icons are often repeated: equal drawings are kept once.

use super::context::SharedPaintContext;
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Clone, Default)]
pub(super) struct DrawingCopies {
    texts: BTreeMap<String, Arc<str>>,
    /// The different texts so far. Empty when all are collected.
    known: BTreeSet<Arc<str>>,
}

impl DrawingCopies {
    /// The text of a drawing, for keys of what is made from it.
    pub(super) fn text(&self, id: &str) -> Option<&str> {
        self.texts.get(id).map(Arc::as_ref)
    }

    /// Ends the collecting.
    pub(super) fn settle(&mut self) {
        self.known.clear();
    }

    /// Keeps `drawing` as text. Not one that would read back as another drawing.
    fn keep(&mut self, id: &str, drawing: &Value) -> bool {
        let Ok(text) = serde_json::to_string(&Placeless(drawing)) else {
            return false;
        };
        let read = serde_json::from_str::<Value>(&text);
        if !read.is_ok_and(|read| same_but_places(&read, drawing)) {
            return false;
        }
        let text: Arc<str> = text.into();
        let text = match self.known.get(&text) {
            Some(known) => known.clone(),
            None => {
                self.known.insert(text.clone());
                text
            }
        };
        self.texts.insert(id.to_owned(), text);
        true
    }
}

/// Where in the source something stands. It takes half of a drawing's text and no drawing
/// shows it.
const PLACE: &str = "location";

/// A drawing without the places in the source.
struct Placeless<'a>(&'a Value);

impl Serialize for Placeless<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Value::Object(fields) => serializer.collect_map(
                fields
                    .iter()
                    .filter(|(name, _)| *name != PLACE)
                    .map(|(name, value)| (name, Placeless(value))),
            ),
            Value::Array(items) => serializer.collect_seq(items.iter().map(Placeless)),
            plain @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => {
                plain.serialize(serializer)
            }
        }
    }
}

/// Whether `read` is `drawing` without the places.
fn same_but_places(read: &Value, drawing: &Value) -> bool {
    match (read, drawing) {
        (Value::Object(read), Value::Object(drawing)) => {
            let mut wanted = drawing.iter().filter(|(name, _)| *name != PLACE);
            read.len() == wanted.clone().count()
                && wanted.all(|(name, value)| {
                    read.get(name)
                        .is_some_and(|read| same_but_places(read, value))
                })
        }
        (Value::Array(read), Value::Array(drawing)) => {
            read.len() == drawing.len()
                && read
                    .iter()
                    .zip(drawing)
                    .all(|(read, drawing)| same_but_places(read, drawing))
        }
        (read, drawing) => read == drawing,
    }
}

impl SharedPaintContext {
    /// Keeps the drawing `drawing` of the node `id`. Its entry among the nodes has what the
    /// element itself says, without its styles and its content.
    pub(super) fn keep_drawing(&mut self, id: &str, drawing: Value) {
        let mut entry = drawing;
        // A symbol is drawn from the entry and reads styles there.
        if entry.get("symbol").is_none()
            && self.drawings.keep(id, &entry)
            && let Some(fields) = entry.as_object_mut()
        {
            fields.retain(|name, _| !matches!(name.as_str(), "children" | "style"));
        }
        self.nodes.insert(id.to_owned(), entry);
    }

    /// The whole drawing of the node `id` without its places in the source, whose entry among the nodes is `entry`.
    pub(super) fn whole_drawing(&self, id: &str, entry: &Value) -> Value {
        let text = self.drawings.text(id);
        text.and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_else(|| entry.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn equal_drawings_share_one_text_and_read_back_whole() {
        let drawing = |id: &str, width: f64| {
            json!({"kind": "element", "id": id, "tag": "svg", "props": {"width": width},
                "style": [{"property": "color", "from": {"text": "a", "location": {"line": 1}}}],
                "children": [{"kind": "element", "id": "p", "tag": "path"}]})
        };
        let mut context = SharedPaintContext::default();
        for id in ["a", "b"] {
            context.keep_drawing(id, drawing("icon", 0.1 + 0.2));
        }
        let texts = &context.drawings.texts;
        assert!(Arc::ptr_eq(&texts["a"], &texts["b"]));
        assert_eq!(
            context.nodes["a"],
            json!({"kind": "element", "id": "icon", "tag": "svg", "props": {"width": 0.1 + 0.2}})
        );
        let whole = context.whole_drawing("a", &context.nodes["a"]);
        let mut expected = drawing("icon", 0.1 + 0.2);
        expected["style"][0]["from"] = json!({"text": "a"});
        assert_eq!(whole, expected);
    }
}
