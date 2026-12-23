//! What each node of a screen looked like before the screen came to its state.

use super::declared::Source;
use super::nodes::Nodes;
use super::pairs::Pairs;
use crate::options::{ExpandError, ExpandOptions};
use dui_core::source_model::{StyleProperty, StyleValue};
use std::collections::BTreeSet;

/// One expansion of a screen: the source and the options of a state.
pub(super) type State<'a> = (&'a Source, &'a ExpandOptions);

/// The state before. A node that was not drawn then has the values of `@starting-style`, or
/// none at all (CSS Transitions 2 §3.3).
pub(super) struct Past<'a> {
    pub old: Option<(State<'a>, &'a Pairs)>,
    pub starting: Option<State<'a>>,
    /// The nodes that were not drawn before, in the ids of the new state.
    pub appearing: BTreeSet<String>,
}

impl<'a> Past<'a> {
    /// The past of a screen that appears.
    pub fn none(starting: Option<State<'a>>, new: &Nodes) -> Self {
        Self {
            old: None,
            starting,
            appearing: new.0.keys().cloned().collect(),
        }
    }

    /// The past of a screen that was in the state `before`, which `old` shows.
    pub fn of(
        before: (State<'a>, &'a Pairs),
        starting: Option<State<'a>>,
        old: &Nodes,
        new: &Nodes,
    ) -> Self {
        let appearing = (new.0.keys())
            .filter(|id| !old.0.contains_key(*id) || !is_drawn(old, id))
            .cloned()
            .collect();
        Self {
            old: Some(before),
            starting,
            appearing,
        }
    }

    /// The nodes before, in the ids of the new state. `expand` shows a state; it gets the
    /// pairs when the state has ids of its own.
    pub fn nodes(
        &self,
        expand: impl Fn(State<'a>, Option<&Pairs>) -> Result<Nodes, ExpandError>,
    ) -> Result<Nodes, ExpandError> {
        let mut nodes = match self.old {
            Some((state, pairs)) => expand(state, Some(pairs))?.renamed(pairs),
            None => Nodes::default(),
        };
        nodes.0.retain(|id, _| !self.appearing.contains(id));
        if let Some(starting) = self.starting.filter(|_| !self.appearing.is_empty()) {
            let starting = expand(starting, None)?.0.into_iter();
            (nodes.0).extend(starting.filter(|(id, _)| self.appearing.contains(id)));
        }
        Ok(nodes)
    }
}

fn is_drawn(nodes: &Nodes, id: &str) -> bool {
    let hidden = |id: &str| {
        let display = nodes.0.get(id)?.value(StyleProperty::Display)?;
        Some(matches!(display, StyleValue::Keyword { value } if value == "none"))
    };
    !nodes.chain(id).any(|id| hidden(id) == Some(true))
}
