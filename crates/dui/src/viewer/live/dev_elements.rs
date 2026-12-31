//! What a development server puts into a page for the developer, and no build has.

use crate::stacks;
use dui_core::source_model::{Node, SourceModel};
use std::collections::BTreeSet;

/// Takes the elements out of a page that its development server put in, by their exact names.
pub(super) fn leave_dev_elements_out(model: &mut SourceModel) {
    let mut left_out = BTreeSet::new();
    for component in &mut model.components {
        leave_out_below(&mut component.root, &mut left_out);
    }
    if left_out.is_empty() {
        return;
    }
    // A rule of the app for all elements also moves these.
    let stays = |target: &String| !left_out.contains(target);
    model.motion.retain(|motion| stays(&motion.target));
    model
        .animations
        .retain(|animation| stays(&animation.target));
}

fn leave_out_below(node: &mut Node, left_out: &mut BTreeSet<String>) {
    if let Node::Element(element) = node {
        if let Some(page) = &mut element.embedded_document {
            leave_dev_elements_out(page);
        }
        // The slots of a shadow tree name the children of its element.
        if element.shadow_root.is_none() {
            element.children.retain(|child| {
                let Node::Element(child) = child else {
                    return true;
                };
                let is_app = stacks::dev_elements().all(|name| name != child.tag);
                if !is_app {
                    left_out.insert(child.id.clone());
                }
                is_app
            });
        }
    }
    for child in node.children_mut() {
        leave_out_below(child, left_out);
    }
}

#[cfg(test)]
mod tests {
    use super::leave_dev_elements_out;
    use dui_core::source_model::SourceModel;
    use serde_json::{Value, json};

    /// The reference page with elements at its end whose content is missing.
    fn page(tags: &[&str]) -> Value {
        let reference = include_str!("../../../../../fixtures/source-model/model.json");
        let mut model: Value = serde_json::from_str(reference).expect("model");
        let root = &mut model["components"][0]["root"];
        let location = root["location"].clone();
        let children = root["children"].as_array_mut().expect("children");
        children.extend(tags.iter().map(|tag| {
            json!({"kind": "element", "id": format!("added/{tag}"), "tag": tag, "children": [],
                "location": location, "shadowRoot": {"version": 1, "mode": "open",
                "slotAssignment": "named", "projection": "omitted",
                "omittedCause": "unsupported"}})
        }));
        model
    }

    fn read(page: &Value) -> SourceModel {
        SourceModel::from_json(&page.to_string()).expect("valid model")
    }

    fn without_dev_elements(page: &Value) -> SourceModel {
        let mut model = read(page);
        leave_dev_elements_out(&mut model);
        // No other part of the model names what is gone.
        read(&serde_json::to_value(&model).expect("model"))
    }

    #[test]
    fn a_page_with_only_the_toolbar_of_its_server_is_complete() {
        let page = page(&["astro-dev-toolbar"]);
        assert_eq!(read(&page).undrawn_content().len(), 1);
        let model = without_dev_elements(&page);
        assert!(model.undrawn_content().is_empty());
        assert_eq!(model, read(&self::page(&[])));
    }

    #[test]
    fn an_element_of_the_app_beside_the_toolbar_is_still_missing() {
        let model = without_dev_elements(&page(&["astro-dev-toolbar", "x-card"]));
        assert_eq!(
            model.undrawn_content(),
            ["<x-card>: its content is missing"]
        );
    }

    #[test]
    fn only_the_exact_name_is_left_out() {
        let tags = ["astro-dev-toolbar-app", "my-astro-dev-toolbar"];
        let model = without_dev_elements(&page(&tags));
        assert_eq!(model.undrawn_content().len(), 2);
    }

    #[test]
    fn a_page_in_a_frame_loses_its_toolbar_too() {
        let mut outer = page(&[]);
        let location = outer["components"][0]["root"]["location"].clone();
        let frame = json!({"kind": "element", "id": "added/frame", "tag": "iframe",
            "children": [], "location": location,
            "embeddedDocument": page(&["astro-dev-toolbar"])});
        let children = outer["components"][0]["root"]["children"].as_array_mut();
        children.expect("children").push(frame);
        assert_eq!(read(&outer).undrawn_content().len(), 1);
        assert!(without_dev_elements(&outer).undrawn_content().is_empty());
    }
}
