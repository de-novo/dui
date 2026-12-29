//! A model with every repeated style declaration written once. An expanded page repeats the same
//! declarations on nearly all of its elements, with the place each comes from. Nothing is left
//! out: [`unshare_styles`] gives back the model that [`share_styles`] was given.

use serde::{Deserialize, de::IgnoredAny};
use serde_json::{Map, Value};
use std::{borrow::Cow, collections::BTreeMap};

const TABLES: &str = "sharedStyles";
const MODEL: &str = "model";
/// Stands in a node for its `style`: the position of the list in the table.
const LIST: &str = "styleList";
const STYLE: &str = "style";

/// The most declarations that a reader writes out again, several times those of the largest
/// pages of real apps. Written out they take about 1 GB; a small document could ask for any
/// amount.
const MOST_DECLARATIONS: usize = 500_000;

/// Values by the position at which each was seen first.
#[derive(Default)]
struct Table {
    positions: BTreeMap<Vec<u8>, usize>,
    values: Vec<Value>,
    /// The text of the value that is looked up, in memory that the next one uses again.
    text: Vec<u8>,
}

impl Table {
    fn position(&mut self, value: Value) -> usize {
        self.text.clear();
        let has_text = serde_json::to_writer(&mut self.text, &value).is_ok();
        if has_text && let Some(position) = self.positions.get(&self.text) {
            return *position;
        }
        let next = self.values.len();
        self.values.push(value);
        if has_text {
            self.positions.insert(self.text.clone(), next);
        }
        next
    }
}

#[derive(Default)]
struct Shared {
    declarations: Table,
    lists: Table,
}

/// `model` as it is sent and kept: the declarations and their lists stand in tables.
pub fn share_styles(mut model: Value) -> Value {
    let mut shared = Shared::default();
    shared.take_from(&mut model);
    let tables = Value::Object(Map::from_iter([
        (
            "declarations".to_owned(),
            Value::Array(shared.declarations.values),
        ),
        ("lists".to_owned(), Value::Array(shared.lists.values)),
    ]));
    Value::Object(Map::from_iter([
        (TABLES.to_owned(), tables),
        (MODEL.to_owned(), model),
    ]))
}

impl Shared {
    fn take_from(&mut self, value: &mut Value) {
        match value {
            Value::Object(fields) => {
                if is_node(fields)
                    && let Some(Value::Array(style)) = fields.remove(STYLE)
                {
                    let list = style
                        .into_iter()
                        .map(|declaration| Value::from(self.declarations.position(declaration)));
                    let list = Value::Array(list.collect());
                    fields.insert(LIST.to_owned(), self.lists.position(list).into());
                }
                fields.values_mut().for_each(|field| self.take_from(field));
            }
            Value::Array(items) => items.iter_mut().for_each(|item| self.take_from(item)),
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
}

/// Data of an app may have a field `style` as well; only nodes of the tree have all of these,
/// and none of them has a field of the tables' name.
fn is_node(fields: &Map<String, Value>) -> bool {
    ["kind", "id", "location"]
        .iter()
        .all(|name| fields.contains_key(*name))
        && fields.get(STYLE).is_some_and(Value::is_array)
        && !fields.contains_key(LIST)
}

/// Whether [`share_styles`] wrote this text.
pub fn shares_styles(text: &str) -> bool {
    #[derive(Deserialize)]
    struct Document {
        #[serde(rename = "sharedStyles")]
        _tables: IgnoredAny,
    }
    serde_json::from_str::<Document>(text).is_ok()
}

/// The text of the plain model, for a reader that works on the text itself.
pub fn unshared_text(text: &str) -> Result<Cow<'_, str>, String> {
    if !shares_styles(text) {
        return Ok(Cow::Borrowed(text));
    }
    let document = serde_json::from_str(text).map_err(|error| error.to_string())?;
    unshare_styles(document).map(|model| Cow::Owned(model.to_string()))
}

/// The model of a document that [`share_styles`] wrote. A plain model comes back as it is.
pub fn unshare_styles(document: Value) -> Result<Value, String> {
    unshare_at_most(MOST_DECLARATIONS, document)
}

fn unshare_at_most(most: usize, document: Value) -> Result<Value, String> {
    let mut fields = match document {
        Value::Object(fields) if fields.contains_key(TABLES) => fields,
        plain => return Ok(plain),
    };
    // Validate every table entry, but only copy the declarations a node actually uses.
    // A live picture can refer to the same large declaration in many different lists.
    let model = fields.remove(MODEL);
    let mut lists = Vec::new();
    {
        let tables = &fields[TABLES];
        let declarations = tables["declarations"]
            .as_array()
            .ok_or("the shared styles have no declarations")?;
        for list in tables["lists"]
            .as_array()
            .ok_or("the shared styles have no lists")?
        {
            let positions = list.as_array().ok_or("a shared style list is no list")?;
            let style = positions.iter().map(|position| at(declarations, position));
            lists.push(style.collect::<Result<Vec<_>, _>>()?);
        }
    }
    let mut model = model.ok_or("the shared styles have no model")?;
    let mut left = most;
    give_back(&mut model, &lists, &mut left)?;
    Ok(model)
}

fn give_back(value: &mut Value, lists: &[Vec<&Value>], left: &mut usize) -> Result<(), String> {
    match value {
        Value::Object(fields) => {
            let in_tree = fields.contains_key("kind") && fields.contains_key("location");
            let list = in_tree.then(|| fields.remove(LIST)).flatten();
            fields
                .values_mut()
                .try_for_each(|field| give_back(field, lists, left))?;
            if let Some(position) = list {
                let style = at(lists, &position)?;
                *left = left
                    .checked_sub(style.len())
                    .ok_or("the screen has too many styles to be drawn")?;
                let declarations = style.iter().copied().cloned().collect();
                fields.insert(STYLE.to_owned(), Value::Array(declarations));
            }
            Ok(())
        }
        Value::Array(items) => items
            .iter_mut()
            .try_for_each(|item| give_back(item, lists, left)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Ok(()),
    }
}

fn at<'a, T>(table: &'a [T], position: &Value) -> Result<&'a T, String> {
    position
        .as_u64()
        .and_then(|position| table.get(usize::try_from(position).ok()?))
        .ok_or_else(|| format!("the shared styles have no entry {position}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn declaration(property: &str, text: &str) -> Value {
        json!({"property": property, "value": {"kind": "keyword", "value": text},
            "from": {"syntax": "stylesheet", "text": format!("{property}: {text}")}})
    }

    fn node(id: &str, style: &[Value], children: &[Value]) -> Value {
        json!({"kind": "element", "id": id, "location": {"line": 1},
            "style": style, "children": children})
    }

    fn page(rows: usize) -> Value {
        let style: Vec<_> = (0..40)
            .map(|number| declaration(&format!("property{number}"), "none"))
            .collect();
        let rows: Vec<_> = (0..rows)
            .map(|row| node(&format!("row{row}"), &style, &[]))
            .collect();
        json!({"schemaVersion": 1, "components": [{"id": "page", "root":
            node("root", &[declaration("display", "flex")], &rows)}]})
    }

    #[test]
    fn a_model_comes_back_whole_and_its_repeated_styles_are_written_once() {
        let model = page(200);
        let sent = share_styles(model.clone());
        assert_eq!(
            sent["sharedStyles"]["declarations"]
                .as_array()
                .map(Vec::len),
            Some(41)
        );
        assert_eq!(
            sent["sharedStyles"]["lists"].as_array().map(Vec::len),
            Some(2)
        );
        assert!(sent.to_string().len() * 20 < model.to_string().len());
        assert_eq!(unshare_styles(sent), Ok(model));
    }

    #[test]
    fn the_data_of_an_app_may_use_the_same_names() {
        let mut model = page(1);
        model["components"][0]["root"]["props"] = json!({"rows": {"kind": "literal", "value": [
            {"style": [1, 2], "styleList": 7}, {"style": 3}, {"id": "a", "kind": "b", "style": []},
            {"style": [{"id": "a", "kind": "b", "location": 1, "style": [4]}]},
        ]}});
        model["components"][0]["root"]["style"] = json!([]);
        assert_eq!(unshare_styles(share_styles(model.clone())), Ok(model));
    }

    #[test]
    fn a_plain_model_stays_as_it_is() {
        assert_eq!(unshare_styles(page(2)), Ok(page(2)));
        assert!(!shares_styles(&page(2).to_string()));
        let sent = share_styles(page(2)).to_string();
        assert!(shares_styles(&sent));
        let plain = page(2).to_string();
        assert_eq!(unshared_text(&plain).as_deref(), Ok(&*plain));
        assert_eq!(unshared_text(&sent).as_deref(), Ok(&*plain));
    }

    #[test]
    fn a_small_document_cannot_ask_for_any_amount_of_memory() {
        let sent = share_styles(page(10));
        assert!(unshare_at_most(401, sent.clone()).is_ok());
        assert_eq!(
            unshare_at_most(400, sent),
            Err("the screen has too many styles to be drawn".to_owned())
        );
    }

    #[test]
    fn an_unused_list_is_checked_but_does_not_count_as_an_expanded_node() {
        let mut sent = share_styles(page(1));
        let lists = sent["sharedStyles"]["lists"].as_array_mut().expect("lists");
        lists.push(json!([0, 0, 0, 1]));
        assert_eq!(unshare_at_most(41, sent.clone()), Ok(page(1)));
        sent["sharedStyles"]["lists"][2][2] = json!(90);
        assert_eq!(
            unshare_at_most(41, sent),
            Err("the shared styles have no entry 90".to_owned())
        );
    }

    #[test]
    fn a_missing_entry_is_an_error() {
        let mut sent = share_styles(page(1));
        sent["sharedStyles"]["lists"] = json!([[90]]);
        assert_eq!(
            unshare_styles(sent),
            Err("the shared styles have no entry 90".to_owned())
        );
    }
}
