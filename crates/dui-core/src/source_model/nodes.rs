//! Reads and edits of any node.

use super::first_letter;
use super::source::Location;
use super::tree::{Element, GeneratedBoxes, Node};
use std::collections::BTreeMap;

impl Node {
    pub fn id(&self) -> &str {
        match self {
            Self::Fragment(node) => &node.id,
            Self::Element(node) => &node.id,
            Self::Layer(node) => &node.id,
            Self::Instance(node) => &node.id,
            Self::Text(node) => &node.id,
            Self::Branch(node) => &node.id,
            Self::List(node) => &node.id,
            Self::Outlet(node) => &node.id,
            Self::RenderFunction(node) => &node.id,
            Self::Invoke(node) => &node.id,
            Self::CreateElement(node) => &node.id,
            Self::Placeholder(node) => &node.id,
        }
    }

    pub fn location(&self) -> &Location {
        match self {
            Self::Fragment(node) => &node.location,
            Self::Element(node) => &node.location,
            Self::Layer(node) => &node.location,
            Self::Instance(node) => &node.location,
            Self::Text(node) => &node.location,
            Self::Branch(node) => &node.location,
            Self::List(node) => &node.location,
            Self::Outlet(node) => &node.location,
            Self::RenderFunction(node) => &node.location,
            Self::Invoke(node) => &node.location,
            Self::CreateElement(node) => &node.location,
            Self::Placeholder(node) => &node.location,
        }
    }

    /// Direct child nodes, including every branch arm.
    pub fn children(&self) -> Vec<&Node> {
        match self {
            Self::Fragment(node) => node.children.iter().collect(),
            Self::Element(node) => node.children.iter().collect(),
            Self::Layer(node) => node.children.iter().collect(),
            Self::Instance(node) => node.children.iter().collect(),
            Self::List(node) => node.children.iter().collect(),
            Self::Branch(node) => node.arms.iter().flat_map(|arm| &arm.children).collect(),
            Self::RenderFunction(node) => node.children.iter().collect(),
            Self::CreateElement(node) => node.children.iter().collect(),
            Self::Text(_) | Self::Outlet(_) | Self::Invoke(_) | Self::Placeholder(_) => Vec::new(),
        }
    }

    /// Whether this node or a descendant draws a box outside its child list: a generated one, or
    /// its shadow tree.
    pub fn has_generated_boxes(&self) -> bool {
        matches!(self, Self::Element(element) if element.generated_boxes.is_some()
            || element.shadow_root.as_ref().is_some_and(|root| root.is_drawn()))
            || self
                .children()
                .into_iter()
                .any(|child| child.has_generated_boxes())
    }

    /// Move every generated box to its painted position: before the first child or after
    /// the last. A shadow tree that is drawn ([`ShadowRoot::is_drawn`]) takes the place of the
    /// light children. Layout and renderers draw this tree; source readers keep the original.
    ///
    /// [`ShadowRoot::is_drawn`]: super::ShadowRoot::is_drawn
    pub fn attach_generated_boxes(&mut self) {
        if let Self::Element(element) = self
            && let Some(root) = element.shadow_root.take_if(|root| root.is_drawn())
        {
            element.children = root.children.unwrap_or_default();
        }
        if let Self::Element(element) = self
            && let Some(boxes) = element.generated_boxes.take()
        {
            let GeneratedBoxes {
                before,
                after,
                first_letter,
                first_line,
            } = *boxes;
            if let Some(before) = before {
                element.children.insert(0, before);
            }
            element.children.extend(after);
            // Descendants first: a nested block's own first letter wins over this one
            // (Chrome 160 applies only the innermost rule), and its `::before` text is in
            // place before this element searches.
            for child in &mut element.children {
                child.attach_generated_boxes();
            }
            if let Some(Node::Element(letter)) = first_letter {
                first_letter::wrap(element, letter);
            }
            element.children.extend(first_line);
            return;
        }
        for child in self.children_mut() {
            child.attach_generated_boxes();
        }
    }

    pub fn id_mut(&mut self) -> &mut String {
        match self {
            Self::Fragment(node) => &mut node.id,
            Self::Element(node) => &mut node.id,
            Self::Layer(node) => &mut node.id,
            Self::Instance(node) => &mut node.id,
            Self::Text(node) => &mut node.id,
            Self::Branch(node) => &mut node.id,
            Self::List(node) => &mut node.id,
            Self::Outlet(node) => &mut node.id,
            Self::RenderFunction(node) => &mut node.id,
            Self::Invoke(node) => &mut node.id,
            Self::CreateElement(node) => &mut node.id,
            Self::Placeholder(node) => &mut node.id,
        }
    }

    /// Mutable direct child nodes, including every branch arm.
    pub fn children_mut(&mut self) -> Vec<&mut Node> {
        match self {
            Self::Fragment(node) => node.children.iter_mut().collect(),
            Self::Element(node) => node.children.iter_mut().collect(),
            Self::Layer(node) => node.children.iter_mut().collect(),
            Self::Instance(node) => node.children.iter_mut().collect(),
            Self::List(node) => node.children.iter_mut().collect(),
            Self::Branch(node) => node
                .arms
                .iter_mut()
                .flat_map(|arm| &mut arm.children)
                .collect(),
            Self::RenderFunction(node) => node.children.iter_mut().collect(),
            Self::CreateElement(node) => node.children.iter_mut().collect(),
            Self::Text(_) | Self::Outlet(_) | Self::Invoke(_) | Self::Placeholder(_) => Vec::new(),
        }
    }
}

impl Element {
    /// An element with content and nothing else.
    pub fn plain(id: String, tag: &str, children: Vec<Node>, location: Location) -> Self {
        Self {
            prop_sources: Vec::new(),
            id,
            tag: tag.to_owned(),
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            props: BTreeMap::new(),
            class_evidence: None,
            style: Vec::new(),
            unresolved_style: Vec::new(),
            unmodeled_style: Vec::new(),
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            embedded_document: None,
            children,
            shadow_root: None,
            location,
        }
    }
}
