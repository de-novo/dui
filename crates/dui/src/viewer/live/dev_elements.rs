//! What a development server puts into a page for the developer, and no build has.

use crate::stacks;
use dui_core::source_model::{Node, SourceModel};
use std::collections::BTreeSet;

/// The codes of the notes that the page raised an error that nobody caught, and that the text over
/// it can be the server's message.
const TOLD: [&str; 2] = ["page-errors", "server-message-unproven"];

/// Takes the elements out of a page that its development server put in, by their exact names. One
/// that can hold the server's message about an error stays when there can be one: without it the
/// page would count as complete.
pub(super) fn leave_dev_elements_out(model: &mut SourceModel) {
    let has_failed = (model.diagnostics.iter()).any(|note| TOLD.contains(&note.code.as_str()));
    leave_out(model, &stacks::dev_elements(has_failed).collect());
}

fn leave_out(model: &mut SourceModel, names: &BTreeSet<&str>) {
    let mut left_out = BTreeSet::new();
    for component in &mut model.components {
        leave_out_below(&mut component.root, names, &mut left_out);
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

fn leave_out_below(node: &mut Node, names: &BTreeSet<&str>, left_out: &mut BTreeSet<String>) {
    if let Node::Element(element) = node {
        // The errors of a page in a frame are those of the page around it.
        if let Some(page) = &mut element.embedded_document {
            leave_out(page, names);
        }
        // The slots of a shadow tree name the children of its element.
        if element.shadow_root.is_none() {
            element.children.retain(|child| {
                let Node::Element(child) = child else {
                    return true;
                };
                let is_app = !names.contains(child.tag.as_str());
                if !is_app {
                    left_out.insert(child.id.clone());
                }
                is_app
            });
        }
    }
    for child in node.children_mut() {
        leave_out_below(child, names, left_out);
    }
}

#[cfg(test)]
mod tests {
    use super::{TOLD, leave_dev_elements_out};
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
    fn the_indicator_of_next_js_is_no_missing_content() {
        let page = page(&["nextjs-portal"]);
        assert_eq!(read(&page).undrawn_content().len(), 1);
        assert_eq!(without_dev_elements(&page), read(&self::page(&[])));
    }

    #[test]
    fn a_page_that_raised_an_error_keeps_the_place_of_the_message() {
        let mut page = page(&["nextjs-portal", "astro-dev-toolbar"]);
        for code in TOLD {
            page["diagnostics"] = json!([{"code": code, "message": "an error"}]);
            assert_eq!(
                without_dev_elements(&page).undrawn_content(),
                ["<nextjs-portal>: its content is missing"]
            );
        }
        // One that the page dealt with leaves the page whole.
        page["diagnostics"][0]["code"] = json!("page-logged-errors");
        assert!(without_dev_elements(&page).undrawn_content().is_empty());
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
    fn a_date_drawn_from_its_shadow_tree_leaves_the_word_to_the_server_elements() {
        let mut page = page(&["relative-time", "astro-dev-toolbar", "nextjs-portal"]);
        let children = page["components"][0]["root"]["children"].as_array_mut();
        let date = (children.expect("children").iter_mut())
            .find(|child| child["tag"] == "relative-time")
            .expect("date");
        let text = json!({"kind": "text", "id": "added/date", "location": date["location"],
            "parts": [{"kind": "literal", "value": "2 days ago"}]});
        date["shadowRoot"] = json!({"version": 1, "mode": "open", "slotAssignment": "named",
            "projection": "represented", "children": [text], "slots": [], "styleSheets": []});
        assert!(without_dev_elements(&page).undrawn_content().is_empty());
        page["diagnostics"] = json!([{"code": TOLD[0], "message": "an error"}]);
        assert_eq!(
            without_dev_elements(&page).undrawn_content(),
            ["<nextjs-portal>: its content is missing"]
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
