//! The selected text of an input state (`textSelection`).
//!
//! A state may carry `textSelection: {start: {node, offset}, end: {node, offset}}`, or `null`
//! to clear the selection of a lower layer. It layers like the other input values. Its nodes
//! are source ids; the expanded model names the first expanded copy of each, as motion targets
//! and edges do. The expanded model carries the selection only when it names text nodes of the
//! expanded tree at character boundaries, in order; anything else is an error of the input,
//! never a guessed selection.

use crate::options::{ExpandError, error};
use dui_core::source_model as sm;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Layer the `textSelection` of one state over `selection`.
pub(crate) fn layer(
    entry: &Map<String, Value>,
    selected: &str,
    selection: &mut Option<sm::TextSelection>,
) -> Result<(), ExpandError> {
    match entry.get("textSelection") {
        None => Ok(()),
        Some(Value::Null) => {
            *selection = None;
            Ok(())
        }
        Some(raw) => {
            let value = serde_json::from_value(raw.clone()).map_err(|problem| {
                error(format!(
                    "sourceInputs state {selected:?}.textSelection is not {{start, end}} of \
                     {{node, offset}}: {problem}"
                ))
            })?;
            *selection = Some(value);
            Ok(())
        }
    }
}

/// Put the selection on the expanded model, or say why it does not fit the expanded tree.
pub(crate) fn apply(
    output: &mut sm::SourceModel,
    selection: Option<&sm::TextSelection>,
    expanded_ids: &BTreeMap<String, String>,
) -> Result<(), ExpandError> {
    output.text_selection = selection.cloned().map(|mut selection| {
        for point in [&mut selection.start, &mut selection.end] {
            if let Some(id) = expanded_ids.get(&point.node) {
                point.node.clone_from(id);
            }
        }
        selection
    });
    let problems = sm::text_selection_problems(output);
    if problems.is_empty() {
        return Ok(());
    }
    let text = problems
        .iter()
        .map(|(pointer, message)| format!("{pointer} {message}"))
        .collect::<Vec<_>>()
        .join("; ");
    Err(error(format!("sourceInputs textSelection: {text}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_state_sets_or_clears_the_selection_and_rejects_other_shapes() {
        let point = json!({ "node": "t", "offset": 1 });
        let entry = |value: Value| {
            json!({ "textSelection": value })
                .as_object()
                .cloned()
                .unwrap_or_default()
        };
        let mut selection = None;
        layer(
            &entry(json!({ "start": point, "end": point })),
            "s",
            &mut selection,
        )
        .expect("a selection");
        assert_eq!(selection.as_ref().map(|s| s.end.offset), Some(1));
        layer(&Map::new(), "s", &mut selection).expect("no change");
        assert!(selection.is_some());
        layer(&entry(Value::Null), "s", &mut selection).expect("cleared");
        assert!(selection.is_none());
        let wrong = layer(&entry(json!({ "start": point })), "s", &mut selection);
        assert!(wrong.is_err());
        let wrong = layer(
            &entry(json!({ "start": point, "end": { "node": "t", "offset": -1 } })),
            "s",
            &mut selection,
        );
        assert!(wrong.is_err());
    }

    fn model() -> sm::SourceModel {
        let location = json!({"file": "a.tsx", "line": 1, "column": 1, "start": 0, "end": 1});
        let text = |id: &str, value: &str| {
            json!({"kind": "text", "id": id, "parts": [{"kind": "literal", "value": value}],
                   "location": location})
        };
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "extractor": {"name": "test", "version": "1"},
            "files": [{"path": "a.tsx", "language": "typescript", "imports": [],
                       "sha256": "0".repeat(64)}],
            "components": [{
                "id": "root", "name": "Root", "location": location, "slots": [],
                "root": {"kind": "element", "id": "p", "tag": "p", "location": location,
                         "props": {}, "style": [],
                         "children": [text("a", "Hello "), text("b", "world")]}
            }]
        }))
        .expect("model")
    }

    fn expanded(state: Value) -> Result<sm::SourceModel, ExpandError> {
        let inputs = json!({"defaultState": "s", "states": {"s": state}});
        let values = crate::input_values(&inputs, Some("s"))?;
        crate::expand_model(
            &model(),
            &crate::ExpandOptions {
                component: "root".into(),
                values,
                viewport: None,
                root_font_size: None,
                settled_execution: false,
                proven_container_inline_sizes: Default::default(),
            },
        )
        .map(|expanded| expanded.model)
    }

    #[test]
    fn the_expanded_model_carries_the_selection_of_the_state_and_only_that() {
        let none = expanded(json!({})).expect("expanded");
        assert_eq!(none.text_selection, None);
        let selection =
            json!({"start": {"node": "a", "offset": 3}, "end": {"node": "b", "offset": 2}});
        let model = expanded(json!({"textSelection": selection})).expect("expanded");
        let selected = model.text_selection.expect("selection");
        let points = (
            selected.start.node.as_str(),
            selected.start.offset,
            selected.end.node.as_str(),
            selected.end.offset,
        );
        assert_eq!(points, ("dui-expand/root/1", 3, "dui-expand/root/2", 2));
        let reversed =
            json!({"start": {"node": "b", "offset": 0}, "end": {"node": "a", "offset": 0}});
        let error = expanded(json!({"textSelection": reversed})).expect_err("reversed");
        assert!(
            error.message.contains("start must not come after end"),
            "{}",
            error.message
        );
    }
}
