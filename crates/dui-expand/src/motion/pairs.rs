//! Which node of one state of a screen is which node of the other.

use crate::options::ExpandedModel;
use dui_core::source_model as sm;
use std::collections::{BTreeMap, VecDeque};

/// The ids of the new state by those of the old one.
#[derive(Clone, Debug, Default)]
pub(super) struct Pairs(pub BTreeMap<String, String>);

/// The source node of each expanded node, by expanded id.
pub(super) type Sources<'a> = BTreeMap<&'a str, &'a str>;

impl Pairs {
    /// Two nodes are the same when they come from the same place of the source, below the
    /// same parent, with the same key, and stand at the same place among their equals.
    pub fn of(before: &ExpandedModel, after: &ExpandedModel) -> Self {
        let mut pairs = Self::default();
        let sources = [before, after].map(|state| {
            (state.report.sources.iter())
                .map(|(id, source)| (id.as_str(), source.as_str()))
                .collect()
        });
        // An expanded model has one component.
        let roots = (before.model.components.first()).zip(after.model.components.first());
        if let Some((before, after)) = roots {
            pairs.add(&before.root, &after.root, &sources);
        }
        pairs
    }

    fn add(&mut self, before: &sm::Node, after: &sm::Node, sources: &[Sources<'_>; 2]) {
        self.0.insert(before.id().to_owned(), after.id().to_owned());
        let mut waiting: BTreeMap<Identity, VecDeque<&sm::Node>> = BTreeMap::new();
        for child in children(after) {
            let same = waiting.entry(Identity::of(child, &sources[1])).or_default();
            same.push_back(child);
        }
        for child in children(before) {
            let same = waiting.get_mut(&Identity::of(child, &sources[0]));
            if let Some(after) = same.and_then(VecDeque::pop_front) {
                self.add(child, after, sources);
            }
        }
    }

    /// The ids of the old state by those of the new one.
    pub fn reversed(&self) -> BTreeMap<String, String> {
        (self.0.iter())
            .map(|(before, after)| (after.clone(), before.clone()))
            .collect()
    }
}

fn children(node: &sm::Node) -> Vec<&sm::Node> {
    let mut children = Vec::new();
    if let sm::Node::Element(element) = node {
        let shadow = element.shadow_root.as_ref();
        children.extend(
            shadow
                .and_then(|root| root.children.as_ref())
                .into_iter()
                .flatten(),
        );
    }
    children.extend(node.children());
    children
}

#[derive(Eq, Ord, PartialEq, PartialOrd)]
struct Identity {
    source: Option<String>,
    tag: Option<String>,
    key: Option<String>,
}

/// Nodes that a program made have a number in place of a source.
const NUMBERED: &str = "dui-runtime-";

impl Identity {
    fn of(node: &sm::Node, sources: &Sources<'_>) -> Self {
        let source = sources.get(node.id()).copied();
        let (tag, key) = match node {
            sm::Node::Element(element) => (Some(element.tag.clone()), key(element)),
            _ => (None, None),
        };
        Self {
            source: source
                .filter(|source| !source.starts_with(NUMBERED))
                .map(str::to_owned),
            tag,
            key,
        }
    }
}

fn key(element: &sm::Element) -> Option<String> {
    let Some(sm::Expr::Literal { value }) = element.props.get("key") else {
        return None;
    };
    Some(value.to_string())
}
