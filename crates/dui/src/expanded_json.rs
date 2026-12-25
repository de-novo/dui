//! Preserve the sorted JSON representation while limiting temporary Value
//! allocations to one node and its ancestors. In particular, a long list
//! must not keep every declaration's JSON map live through the final write.
use dui_core::source_model::{
    Element, ListMarker, ListMarkerContent, Node, SourceModel, StyleProperty,
};
use serde::{
    Serialize, Serializer,
    ser::{Error, SerializeMap},
};
use serde_json::Value;

fn take_children(node: &mut Node) -> Vec<Node> {
    match node {
        Node::Element(element) => std::mem::take(&mut element.children),
        Node::Fragment(fragment) => std::mem::take(&mut fragment.children),
        Node::Layer(_)
        | Node::Instance(_)
        | Node::Text(_)
        | Node::Branch(_)
        | Node::List(_)
        | Node::Outlet(_)
        | Node::RenderFunction(_)
        | Node::Invoke(_)
        | Node::CreateElement(_)
        | Node::Placeholder(_) => Vec::new(),
    }
}

// Substitute a separately serialized field in its original map position.
// The derived serializer still decides every other field and its spelling.
struct WithField<'a, T>(&'a Value, &'static str, &'a T);

impl<T: Serialize> Serialize for WithField<'_, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let fields = self
            .0
            .as_object()
            .ok_or_else(|| S::Error::custom("expected expansion object"))?;
        if !fields.contains_key(self.1) {
            return Err(S::Error::custom("missing expansion field"));
        }
        let mut map = serializer.serialize_map(Some(fields.len()))?;
        for (name, value) in fields {
            if name == self.1 {
                map.serialize_entry(name, self.2)?;
            } else {
                map.serialize_entry(name, value)?;
            }
        }
        map.end()
    }
}

/// Whether an element can show an image that is published with the model: its own, that of
/// its marker or generated boxes, an image button, the poster of a video or an image of the
/// document inside a frame.
fn shows_image(element: &Element) -> bool {
    let marker_image =
        |marker: &ListMarker| matches!(marker.content, ListMarkerContent::Image { .. });
    element.tag == "img"
        || element.tag == "input" && element.props.contains_key("type")
        || element.tag == "video" && element.props.contains_key("poster")
        || element.props.contains_key("assetSrc")
        || element.generated_boxes.is_some()
        || element.embedded_document.is_some()
        || crate::expand_image_assets::paints_with_a_picture(element)
        || element.marker.as_deref().is_some_and(marker_image)
        || (element.style.iter())
            .any(|declaration| declaration.property == StyleProperty::ListStyleImage)
}

struct Tree {
    node: Node,
    children: Vec<Tree>,
    // Only retain a JSON object for nodes the image materializer can change.
    // In particular an invalid last assetSrc leaves an explicit empty props
    // object which a round trip through typed props would omit.
    materialized: Option<Value>,
}

impl Tree {
    fn new(mut node: Node) -> serde_json::Result<Self> {
        let children = take_children(&mut node)
            .into_iter()
            .map(Self::new)
            .collect::<serde_json::Result<_>>()?;
        let needs_assets = match &node {
            Node::Element(element) => shows_image(element),
            Node::Fragment(_) | Node::Text(_) => false,
            // Other variants keep their original child representation. Use
            // the same direct children traversal as a cached JSON result.
            Node::Layer(_)
            | Node::Instance(_)
            | Node::List(_)
            | Node::RenderFunction(_)
            | Node::CreateElement(_) => true,
            Node::Branch(_) | Node::Outlet(_) | Node::Invoke(_) | Node::Placeholder(_) => false,
        };
        let materialized = needs_assets
            .then(|| serde_json::to_value(&node))
            .transpose()?;
        Ok(Self {
            node,
            children,
            materialized,
        })
    }

    fn embedded_models<'a>(&'a self, models: &mut Vec<&'a Value>) {
        if let Some(value) = &self.materialized {
            embedded_models(value, models);
        }
        for child in &self.children {
            child.embedded_models(models);
        }
    }

    fn visit_assets(&mut self, visit: &mut impl FnMut(&mut Value)) {
        if let Some(value) = &mut self.materialized {
            visit(value);
        }
        for child in &mut self.children {
            child.visit_assets(visit);
        }
    }
}

impl Serialize for Tree {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut node = match &self.materialized {
            Some(value) => std::borrow::Cow::Borrowed(value),
            None => {
                std::borrow::Cow::Owned(serde_json::to_value(&self.node).map_err(S::Error::custom)?)
            }
        };
        if self.children.is_empty() {
            return node.serialize(serializer);
        }
        node.to_mut()["children"] = Value::Null;
        WithField(&node, "children", &self.children).serialize(serializer)
    }
}

struct Entry {
    fields: Value,
    root: Tree,
}

impl Serialize for Entry {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        WithField(&self.fields, "root", &self.root).serialize(serializer)
    }
}

pub(crate) struct Document {
    pub metadata: Value,
    entries: Vec<Entry>,
}

impl Document {
    pub fn cached(metadata: Value) -> Self {
        Self {
            metadata,
            entries: vec![],
        }
    }

    pub fn new(mut model: SourceModel) -> serde_json::Result<Self> {
        let components = std::mem::take(&mut model.components);
        let mut metadata = serde_json::to_value(model)?;
        let mut entries = Vec::with_capacity(components.len());
        for mut component in components {
            let children = take_children(&mut component.root);
            let mut fields = serde_json::to_value(&component)?;
            fields["root"] = Value::Null;
            let mut root = Tree::new(component.root)?;
            root.children = children
                .into_iter()
                .map(Tree::new)
                .collect::<serde_json::Result<_>>()?;
            entries.push(Entry { fields, root });
        }
        if !entries.is_empty() {
            metadata["components"] = Value::Null;
        }
        Ok(Self { metadata, entries })
    }

    /// The page's model and those of the documents inside its frames. The page's own may lack
    /// its components.
    pub fn models(&self) -> Vec<&Value> {
        let mut models = models_of(&self.metadata);
        for entry in &self.entries {
            entry.root.embedded_models(&mut models);
        }
        models
    }

    pub fn visit_assets(&mut self, mut visit: impl FnMut(&mut Value)) {
        if let Some(components) = self
            .metadata
            .get_mut("components")
            .and_then(Value::as_array_mut)
        {
            for component in components {
                if let Some(root) = component.get_mut("root") {
                    visit(root);
                }
            }
        }
        for entry in &mut self.entries {
            entry.root.visit_assets(&mut visit);
        }
    }
}

/// The models of the documents inside the frames below a node.
fn embedded_models<'a>(node: &'a Value, models: &mut Vec<&'a Value>) {
    if let Some(model) = node.get("embeddedDocument") {
        models.push(model);
        roots_of(model, models);
    }
    for child in node["children"].as_array().into_iter().flatten() {
        embedded_models(child, models);
    }
}

fn roots_of<'a>(model: &'a Value, models: &mut Vec<&'a Value>) {
    for component in model["components"].as_array().into_iter().flatten() {
        embedded_models(&component["root"], models);
    }
}

/// A model and the models of the documents inside its frames.
pub(crate) fn models_of(model: &Value) -> Vec<&Value> {
    let mut models = vec![model];
    roots_of(model, &mut models);
    models
}

impl Serialize for Document {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.entries.is_empty() {
            return self.metadata.serialize(serializer);
        }
        WithField(&self.metadata, "components", &self.entries).serialize(serializer)
    }
}
