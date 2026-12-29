//! Copying, reading and freeing a whole model in turns: a model of a large screen has some
//! hundred thousand values, so doing one of these at once takes longer than a frame.

use dui_core::source_model::{Component, Element, Fragment, Layer, Node, SourceModel};
use dui_layout::turns::turn;
use serde::{Deserialize, de::value::MapDeserializer};
use serde_json::{Map, Value};
use std::{cell::RefCell, pin::Pin, sync::LazyLock};

type Work<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// The fields that hold the tree of a model. Everything else belongs to one node or is small.
const TREE_FIELDS: [&str; 3] = ["components", "root", "children"];

/// How many values are freed between two rests.
const FREED_AT_ONCE: usize = 2_000;

fn is_tree((name, value): (&String, &Value)) -> bool {
    TREE_FIELDS.contains(&name.as_str()) && (value.is_array() || value.is_object())
}

/// A copy of `model` that `change` was applied to. `change` works on an object and on all in
/// it. An object it has to see as a `whole` is not taken apart.
pub(crate) fn changed_copy<'a>(
    model: &'a Value,
    whole: fn(&Map<String, Value>) -> bool,
    change: &'a dyn Fn(&mut Value),
) -> Work<'a, Value> {
    Box::pin(async move {
        match model {
            Value::Object(object) if !whole(object) && object.iter().any(is_tree) => {
                turn().await;
                let mut copy = Value::Object(without_trees(object, &Value::Null));
                change(&mut copy);
                for (name, tree) in object.iter().filter(|field| is_tree(*field)) {
                    copy[name] = changed_copy(tree, whole, change).await;
                }
                copy
            }
            Value::Array(items) => {
                let mut copy = Vec::with_capacity(items.len());
                for item in items {
                    copy.push(changed_copy(item, whole, change).await);
                }
                Value::Array(copy)
            }
            Value::Object(_)
            | Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_) => {
                turn().await;
                let mut copy = model.clone();
                change(&mut copy);
                copy
            }
        }
    })
}

/// Applies `change` to `model` itself, to the same objects as [`changed_copy`] does.
pub(crate) fn change_in_place<'a>(
    model: &'a mut Value,
    whole: fn(&Map<String, Value>) -> bool,
    change: &'a dyn Fn(&mut Value),
) -> Work<'a, ()> {
    Box::pin(async move {
        if let Value::Array(items) = model {
            for item in items {
                change_in_place(item, whole, change).await;
            }
            return;
        }
        turn().await;
        let mut trees = Vec::new();
        if let Value::Object(object) = model
            && !whole(object)
        {
            for name in TREE_FIELDS {
                if let Some(tree) = object.get_mut(name)
                    && (tree.is_array() || tree.is_object())
                {
                    trees.push((name, tree.take()));
                }
            }
        }
        change(model);
        for (name, mut tree) in trees {
            change_in_place(&mut tree, whole, change).await;
            model[name] = tree;
        }
    })
}

fn without_trees(object: &Map<String, Value>, instead: &Value) -> Map<String, Value> {
    object
        .iter()
        .map(|(name, value)| {
            let value = if is_tree((name, value)) {
                instead
            } else {
                value
            };
            (name.clone(), value.clone())
        })
        .collect()
}

thread_local! {
    /// What is left of the models of cards that are laid out. Freeing a model takes a tenth of the
    /// time of its layout, and nobody has to wait for that to see the card.
    static LEFT: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

/// Leaves `value`, which may hold a whole model, to be freed by [`free_left`].
pub(crate) fn free_later(value: Value) {
    LEFT.with_borrow_mut(|left| left.push(value));
}

/// Frees what is left of laid-out models until it is `late`; whether there is more. The next
/// layout frees the rest, so there is never more than one model left.
pub fn free_left(mut late: impl FnMut() -> bool) -> bool {
    while free_some() {
        if late() {
            return true;
        }
    }
    false
}

/// The same in turns.
pub(crate) async fn free_all() {
    while free_some() {
        turn().await;
    }
}

/// Frees a few of the values; whether any is left.
fn free_some() -> bool {
    LEFT.with_borrow_mut(|left| {
        for _ in 0..FREED_AT_ONCE {
            match left.pop() {
                Some(Value::Array(items)) => left.extend(items),
                Some(Value::Object(fields)) => {
                    left.extend(fields.into_iter().map(|(_, value)| value));
                }
                Some(Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_)) => {}
                None => {
                    left.shrink_to_fit();
                    return false;
                }
            }
        }
        true
    })
}

/// Reads `model` as [`SourceModel::deserialize`] does.
pub(crate) async fn read(model: &Value) -> Result<SourceModel, serde_json::Error> {
    match read_parts(model).await {
        Some(source) => Ok(source),
        // Something in it does not parse. Read as a whole it says what.
        None => SourceModel::deserialize(model),
    }
}

async fn read_parts(model: &Value) -> Option<SourceModel> {
    let fields = model.as_object()?;
    let mut source: SourceModel = read_fields(fields, |name| name == "components")?;
    if let Some(components) = fields.get("components") {
        for component in components.as_array()? {
            turn().await;
            let fields = component.as_object()?;
            let mut read: Component = read_fields(fields, |name| name == "root")?;
            read.root = read_node(fields.get("root")?).await?;
            source.components.push(read);
        }
    }
    Some(source)
}

fn read_node(node: &Value) -> Work<'_, Option<Node>> {
    Box::pin(async move {
        turn().await;
        let fields = node.as_object()?;
        // The tag is already known. Deserializing the internally tagged enum here would
        // buffer all the declarations and props again while looking for that same tag.
        let mut read = match node["kind"].as_str()? {
            "element" => Node::Element(read_variant(fields, true)?),
            "fragment" => Node::Fragment(read_variant(fields, true)?),
            "layer" => Node::Layer(read_variant(fields, true)?),
            "text" => return Some(Node::Text(read_variant(fields, false)?)),
            _ => return Node::deserialize(node).ok(),
        };
        let children = children_mut(&mut read)?;
        if let Some(inner) = fields.get("children") {
            for child in inner.as_array()? {
                children.push(read_node(child).await?);
            }
        }
        Some(read)
    })
}

/// Read the concrete variant, leaving any children for the following turns. A missing
/// field stays missing so each variant still enforces its own required fields.
fn read_variant<'a, T: Deserialize<'a>>(
    fields: &'a Map<String, Value>,
    split_children: bool,
) -> Option<T> {
    let fields = fields
        .iter()
        .filter_map(|(name, value)| match name.as_str() {
            "kind" => None,
            "children" if split_children => Some(("children", &NO_NODES)),
            key => Some((key, value)),
        });
    T::deserialize(MapDeserializer::<_, serde_json::Error>::new(fields)).ok()
}

/// The children of a node that has any besides its own fields.
fn children_mut(node: &mut Node) -> Option<&mut Vec<Node>> {
    if let Node::Fragment(Fragment { children, .. })
    | Node::Element(Element { children, .. })
    | Node::Layer(Layer { children, .. }) = node
    {
        Some(children)
    } else {
        None
    }
}

/// What stands for a tree while the fields around it are read.
static NO_NODES: Value = Value::Array(Vec::new());
static NO_ROOT: LazyLock<Value> = LazyLock::new(|| {
    serde_json::json!({
        "kind": "fragment", "id": "", "children": [],
        "location": { "file": "", "line": 1, "column": 1, "start": 0, "end": 0 },
    })
});

/// Reads an object without its tree `is_apart`, which stays empty.
fn read_fields<'a, T: Deserialize<'a>>(
    fields: &'a Map<String, Value>,
    is_apart: fn(&str) -> bool,
) -> Option<T> {
    let fields = fields.iter().map(|(name, value)| {
        let value = match name.as_str() {
            "root" if is_apart(name) => &*NO_ROOT,
            _ if is_apart(name) => &NO_NODES,
            _ => value,
        };
        (name.as_str(), value)
    });
    T::deserialize(MapDeserializer::<_, serde_json::Error>::new(fields)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use dui_layout::turns::finish;
    use serde_json::json;

    fn element(id: &str, children: Value) -> Value {
        json!({
            "kind": "element", "id": id, "tag": "div", "children": children,
            "location": { "file": "a", "line": 1, "column": 1, "start": 0, "end": 0 },
        })
    }

    fn model(root: Value) -> Value {
        json!({
            "schemaVersion": 1,
            "extractor": { "name": "test", "version": "0" },
            "files": [],
            "components": [{
                "id": "a", "name": "A", "root": root,
                "location": { "file": "a", "line": 1, "column": 1, "start": 0, "end": 0 },
            }],
        })
    }

    #[test]
    fn a_model_read_in_turns_is_the_one_read_at_once() {
        let inner = element(
            "b",
            json!([element("c", json!([])), element("d", json!([]))]),
        );
        let model = model(element("a", json!([inner])));
        let whole = SourceModel::deserialize(&model).expect("a model");
        assert_eq!(finish(read(&model)).expect("a model"), whole);
    }

    #[test]
    fn reading_tagged_nodes_keeps_styles_text_and_order_without_a_whole_tree_retry() {
        let location = element("root", json!([]))["location"].clone();
        let from = json!({"syntax": "inline", "text": "fixture", "location": location});
        let style = json!({"property": "display", "value": {"kind":"keyword","value":"inline"}, "from": from});
        let mut tree = json!({"kind":"text", "id":"text", "location":location,
            "parts":[{"kind":"literal", "value":"저장"}]});
        for index in 0..8 {
            tree = json!({"kind":"fragment", "id":format!("fragment-{index}"), "location":location,
                "children":[{"kind":"layer", "id":format!("layer-{index}"), "from":from,
                    "location":location, "style":[style], "children":[tree]}]});
            tree = element(
                &format!("element-{index}"),
                json!([tree, element("sibling", json!([]))]),
            );
            tree["style"] = Value::Array(vec![style.clone(); 40]);
        }
        let model = model(tree);
        let whole = SourceModel::deserialize(&model).expect("source model");
        assert_eq!(finish(read_parts(&model)).expect("read in turns"), whole);
    }

    #[test]
    fn what_does_not_parse_is_told_as_before() {
        let at = element("a", json!([]))["location"].clone();
        for wrong in [
            json!("text"),
            element("a", json!(1)),
            element("a", json!([{ "kind": "none" }])),
            json!({"kind":"fragment", "id":"f", "location":at}),
            json!({"kind":"element", "id":"a", "tag":"div", "location":at, "unknown":true}),
            json!({"kind":"element", "id":"a", "tag":"div", "location":at, "style":[1]}),
            json!({"kind":"text", "id":"t", "location":at, "parts":[], "children":[]}),
        ] {
            let model = model(wrong);
            let whole = SourceModel::deserialize(&model).expect_err("no model");
            let turned = finish(read(&model)).expect_err("no model");
            assert_eq!(turned.to_string(), whole.to_string());
        }
    }

    #[test]
    fn a_change_reaches_every_node_but_no_object_twice() {
        let count = |value: &mut Value| {
            if let Some(tag) = value.get_mut("tag") {
                *tag = json!(format!("{}!", tag.as_str().expect("a tag")));
            }
        };
        let root = element(
            "a",
            json!([element("b", json!([])), element("c", json!([]))]),
        );
        let copy = finish(changed_copy(&root, |_| false, &count));
        let mut expected = root.clone();
        expected["tag"] = json!("div!");
        expected["children"][0]["tag"] = json!("div!");
        expected["children"][1]["tag"] = json!("div!");
        assert_eq!(copy, expected);
        let mut same = root.clone();
        finish(change_in_place(&mut same, |_| false, &count));
        assert_eq!(same, expected);
        finish(change_in_place(&mut same, |_| true, &|_| {}));
        assert_eq!(same, expected);
        assert_eq!(finish(changed_copy(&root, |_| true, &|_| {})), root);
    }

    #[test]
    fn a_model_that_is_left_is_freed_in_parts() {
        let rows = (0..5_000).map(|row| element(&row.to_string(), json!([])));
        free_later(rows.collect());
        assert!(free_left(|| true), "one part is not all of it");
        finish(free_all());
        assert!(!free_left(|| true));
    }
}
