//! Animations of the source model on the nodes of an expanded screen.

use dui_core::source_model::animation::{Animation, AnimationTimeline};
use std::collections::BTreeMap;

/// Moves each animation to the expanded nodes that come from its target. Every copy of a
/// repeated node has its own; one whose target is not on the screen goes away. A `matched`
/// node is on another screen and keeps its source id.
pub(crate) fn place(animations: &mut Vec<Animation>, sources: &[(String, String)]) {
    if animations.is_empty() {
        return;
    }
    let copies = Copies::of(sources);
    *animations = (animations.iter())
        .flat_map(|animation| copies.placed(animation))
        .collect();
}

/// The expanded nodes of each source node, in tree order.
pub(super) struct Copies<'a>(BTreeMap<&'a str, Vec<&'a str>>);

impl<'a> Copies<'a> {
    pub fn of(sources: &'a [(String, String)]) -> Self {
        let mut copies: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (id, source) in sources {
            copies.entry(source).or_default().push(id);
        }
        Self(copies)
    }

    /// The copy of `source` that belongs to copy `index` of `count` copies of another node:
    /// the one of the same repetition, or the only one.
    pub fn beside(&self, source: &str, index: usize, count: usize) -> Option<&'a str> {
        let copies = self.0.get(source)?;
        let index = if copies.len() == count { index } else { 0 };
        copies.get(index).copied()
    }

    /// The number of copies of the source node of `sources` that is `id`, and its place
    /// among them.
    pub fn position(&self, id: &str) -> (usize, usize) {
        let mut all = self.0.values();
        let found = all.find_map(|copies| {
            let index = copies.iter().position(|copy| *copy == id)?;
            Some((index, copies.len()))
        });
        found.unwrap_or((0, 1))
    }

    fn placed(&self, animation: &Animation) -> Vec<Animation> {
        let targets = self.0.get(animation.target.as_str());
        let targets = targets.map(Vec::as_slice).unwrap_or_default();
        (targets.iter().enumerate())
            .map(|(index, target)| {
                let mut placed = animation.clone();
                if index > 0 {
                    placed.id = format!("{}@{}", animation.id, index + 1);
                }
                placed.target = (*target).to_owned();
                if let Some(
                    AnimationTimeline::Scroll {
                        source: Some(node), ..
                    }
                    | AnimationTimeline::View {
                        subject: Some(node),
                        ..
                    },
                ) = &mut placed.timeline
                    && let Some(copy) = self.beside(node, index, targets.len())
                {
                    *node = copy.to_owned();
                }
                placed
            })
            .collect()
    }
}
