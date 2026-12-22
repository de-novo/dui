//! A mapped presentation edge identifies the source button and dialog.
//! Neither the synthetic overlay route nor its static open attribute proves activation.
use super::mapped_page::static_document_component;
use dui_core::source_model::{self as sm, Node, SourceModel};
use serde_json::{Value, json};

pub(super) fn binding(model: &SourceModel, component: &str) -> Option<Value> {
    let selected = model.components.iter().find(|c| c.id == component)?;
    let Node::Element(root) = &selected.root else {
        return None;
    };
    if root.tag != "dialog" {
        return None;
    }
    let mut screens = model.screens.iter().filter(|s| s.component == component);
    let screen = screens.next()?;
    let (route, id) = screen.route.as_deref()?.split_once("#overlay:")?;
    let file = &root.location.file;
    if screens.next().is_some()
        || id.is_empty()
        || !file.ends_with(".html")
        || !model.screens.iter().any(|s| {
            s.route.as_deref() == Some(route)
                && s.location.file == *file
                && static_document_component(model, &s.component)
        })
    {
        return None;
    }
    let mut edges = model.edges.iter().filter(|e| {
        e.kind == sm::EdgeKind::Present
            && e.location.file == *file
            && matches!(&e.to,sm::EdgeTarget::Screen{screen:id} if id==&screen.id)
    });
    let trigger = edges.next()?;
    if edges.next().is_some() {
        return None;
    }
    let source = model.files.iter().find(|f| f.path == *file)?;
    Some(
        json!({"id":id,"sha256":source.sha256,"trigger":trigger.location.start,"target":root.location.start}),
    )
}

pub(super) fn settled<'a>(execution: &'a Value, binding: &Value) -> Option<&'a Value> {
    if execution.get("dialogActivation")? != binding {
        return None;
    }
    fn find<'a>(node: &'a Value, id: &Value) -> Option<&'a Value> {
        if node["tag"] == "dialog"
            && &node["attributes"]["id"] == id
            && node["attributes"].get("open").is_some()
            && node["shippedXpath"].is_string()
        {
            return Some(node);
        }
        node["children"]
            .as_array()?
            .iter()
            .find_map(|child| find(child, id))
    }
    find(&execution["tree"], &binding["id"])
}
