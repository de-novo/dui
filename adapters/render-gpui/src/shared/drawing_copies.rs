//! The inline SVG drawings of a page for the painter. As a tree of JSON values a drawing takes
//! many times the memory of its text, and it is read only when it is rasterized, so the painter
//! keeps the text. Icons are often repeated: equal drawings of all cards are kept once.

use super::{alike::Alike, context::SharedPaintContext};
use serde_json::Value;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

type Text = Arc<Box<str>>;

thread_local! {
    /// The different texts of all cards. Each reads back as the drawing it was written from.
    static KNOWN: RefCell<Alike<Box<str>>> = RefCell::default();
}

#[derive(Clone, Default)]
pub(super) struct DrawingCopies(BTreeMap<String, Text>);

/// What a drawing has for itself alone: its name in the page and its place in the source, which
/// its entry among the nodes says.
const OWN: [&str; 2] = ["id", "location"];

impl DrawingCopies {
    /// The text of a drawing without its id, for keys of what is made from it.
    pub(super) fn text(&self, id: &str) -> Option<&str> {
        self.0.get(id).map(|text| &***text)
    }

    /// Keeps `drawing` as text. Not one that would read back as another drawing.
    fn keep(&mut self, id: &str, drawing: &Value) -> bool {
        let Some(text) = known_text(drawing) else {
            return false;
        };
        self.0.insert(id.to_owned(), text);
        true
    }
}

fn known_text(drawing: &Value) -> Option<Text> {
    let text = serde_json::to_string(drawing).ok()?.into_boxed_str();
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    let key = hasher.finish();
    if let Some(known) = KNOWN.with_borrow(|known| known.get(key, &text)) {
        return Some(known);
    }
    let read = serde_json::from_str::<Value>(&text);
    let same = read.is_ok_and(|read| read == *drawing);
    same.then(|| KNOWN.with_borrow_mut(|known| known.share(key, text)))
}

impl SharedPaintContext {
    /// Keeps the drawing `drawing` of the node `id`. Its entry among the nodes has what the
    /// element itself says, without its styles and its content.
    pub(super) fn keep_drawing(&mut self, id: &str, mut drawing: Value) {
        // A symbol is drawn from the entry and reads styles there.
        if drawing.get("symbol").is_none()
            && let Some(fields) = drawing.as_object_mut()
        {
            let own = OWN.map(|name| (name, fields.remove(name)));
            let kept = self.drawings.keep(id, &drawing);
            if let Some(fields) = drawing.as_object_mut() {
                let own = own.into_iter();
                fields.extend(own.filter_map(|(name, value)| Some((name.to_owned(), value?))));
                if kept {
                    fields.retain(|name, _| !matches!(name.as_str(), "children" | "style"));
                }
            }
        }
        self.nodes.insert(id.to_owned(), drawing);
    }

    /// The whole drawing of the node `id`, whose entry among the nodes is `entry`.
    pub(super) fn whole_drawing(&self, id: &str, entry: &Value) -> Value {
        let text = self.drawings.text(id);
        let read = text.and_then(|text| serde_json::from_str::<Value>(text).ok());
        let Some(mut whole) = read else {
            return entry.clone();
        };
        for name in OWN {
            if let Some(own) = entry.get(name) {
                whole[name] = own.clone();
            }
        }
        whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn equal_drawings_of_all_cards_share_one_text_and_read_back_whole() {
        let drawing = |id: &str, line: u32| {
            json!({"kind": "element", "id": id, "tag": "svg", "props": {"width": 0.1 + 0.2},
                "location": {"line": line}, "style": [{"property": "color", "value": 1}],
                "children": [{"kind": "element", "id": "0", "tag": "path"}]})
        };
        let mut cards = [SharedPaintContext::default(), SharedPaintContext::default()];
        cards[0].keep_drawing("a", drawing("a", 1));
        cards[1].keep_drawing("b", drawing("b", 2));
        let [a, b] = &cards;
        assert!(Arc::ptr_eq(&a.drawings.0["a"], &b.drawings.0["b"]));
        assert_eq!(
            b.nodes["b"],
            json!({"kind": "element", "id": "b", "tag": "svg", "props": {"width": 0.1 + 0.2},
                "location": {"line": 2}})
        );
        assert_eq!(b.whole_drawing("b", &b.nodes["b"]), drawing("b", 2));
    }
}
