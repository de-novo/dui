//! `repeatedCopyDelay`: every next copy of a box's content plays its motions later than the
//! copy before it (Core Animation `CAReplicatorLayer.instanceDelay`).
//!
//! The copies then look different in one moment, so the later ones become nodes of the model,
//! each copy in an element with [`GENERATED_COPY_TAG`]. dui-layout lays them out as the content
//! of the box and moves and tints them as it does copies that look alike.
//!
//! As a `CARenderer` draws it (`fixtures/native-motion/copy-delay.json`): copy `k` shows the
//! content as it was `k` delays earlier, also where that is before the screen appeared, and the
//! delays of boxes within boxes add up. An animation that does not hold its last value is over
//! for all copies as soon as it is over for one of them.

use crate::controls::copy::copies;
use crate::motion::moment::Moment;
use crate::motion::running::all;
use crate::motion::sample::{drawn_children, own_style};
use crate::source_model::animation::Animation;
use crate::source_model::{
    Element, GENERATED_COPY_TAG, Node, SourceModel, StyleProperty, StyleValue,
};
use std::collections::{BTreeMap, BTreeSet};

/// The most copies drawn of one box.
pub const MOST_COPIES: usize = 256;

/// How far the clock of an animation in a copy is behind that of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lag {
    pub own_ms: f64,
    /// That of the copy which is ahead of all others.
    pub first_ms: f64,
}

impl Lag {
    pub fn is_some(self) -> bool {
        self != Self::default()
    }
}

/// A model whose later copies are nodes, with the moment that names their animations.
pub struct Later {
    pub model: SourceModel,
    pub moment: Moment,
    /// By animation id.
    pub lags: BTreeMap<String, Lag>,
    /// The source ids of copied nodes and animations, by the ids of the copies.
    sources: BTreeMap<String, String>,
}

impl Later {
    /// `None` where no copy moves later than another.
    pub fn of(model: &SourceModel, moment: &Moment) -> Option<Self> {
        let roots = model.components.iter().map(|component| &component.root);
        if !roots.into_iter().any(delays_within) {
            return None;
        }
        let mut later = Self {
            model: model.clone(),
            moment: moment.clone(),
            lags: BTreeMap::new(),
            sources: BTreeMap::new(),
        };
        later.model.animations = all(model, moment).collect();
        later.model.motion.clear();
        let mut components = std::mem::take(&mut later.model.components);
        for component in &mut components {
            later.visit(&mut component.root);
        }
        later.model.components = components;
        (!later.lags.is_empty()).then_some(later)
    }

    /// Puts the id of the source in place of that of a copy.
    pub fn name_source(&self, id: &mut String) {
        while let Some(source) = self.sources.get(id) {
            id.clone_from(source);
        }
    }

    /// The copies of the inner boxes come first, so that the outer ones copy them too.
    fn visit(&mut self, node: &mut Node) {
        for child in node.children_mut() {
            self.visit(child);
        }
        let Some(step) = Step::of(node) else {
            return;
        };
        let Node::Element(element) = node else {
            return;
        };
        let ids = ids_within(&element.children);
        let moved = |animation: &&Animation| ids.contains(&animation.target);
        let animations: Vec<Animation> =
            (self.model.animations.iter().filter(moved).cloned()).collect();
        if animations.is_empty() {
            return;
        }
        let content = element.children.clone();
        for k in 1..step.count {
            let place = format!("{}/copy-{k}", element.id);
            let copy = holder(element, &place, copies(&content, &place));
            element.children.push(copy);
            self.name_copies(&place, &ids);
            let behind = k as f64 * step.delay_ms;
            for animation in &animations {
                self.copy_animation(animation, &place, &ids, behind, step.first_ms());
            }
        }
        for animation in &animations {
            let lag = self.lags.entry(animation.id.clone()).or_default();
            lag.first_ms += step.first_ms();
        }
    }

    fn name_copies(&mut self, place: &str, ids: &BTreeSet<String>) {
        for id in ids {
            let copy = format!("{place}/{id}");
            if let Some(change) = self.moment.boxes.get(id).copied() {
                self.moment.boxes.insert(copy.clone(), change);
            }
            self.sources.insert(copy, id.clone());
        }
    }

    fn copy_animation(
        &mut self,
        animation: &Animation,
        place: &str,
        ids: &BTreeSet<String>,
        behind: f64,
        first: f64,
    ) {
        let own = |id: &mut String| {
            if ids.contains(id) {
                *id = format!("{place}/{id}");
            }
        };
        let mut copy = animation.clone();
        copy.id = format!("{place}/{}", animation.id);
        own(&mut copy.target);
        if let Some(geometry) = &mut copy.geometry {
            let others = [
                &mut geometry.matched,
                &mut geometry.moves_with,
                &mut geometry.clip_within,
            ];
            others.into_iter().flatten().for_each(own);
        }
        let lag = self.lags.get(&animation.id).copied().unwrap_or_default();
        let lag = Lag {
            own_ms: lag.own_ms + behind,
            first_ms: lag.first_ms + first,
        };
        self.lags.insert(copy.id.clone(), lag);
        for times in [&mut self.moment.started, &mut self.moment.progress] {
            if let Some(time) = times.get(&animation.id).copied() {
                times.insert(copy.id.clone(), time);
            }
        }
        self.sources.insert(copy.id.clone(), animation.id.clone());
        self.model.animations.push(copy);
    }
}

/// How many copies a box shows and how much later each next one is.
struct Step {
    count: usize,
    delay_ms: f64,
}

impl Step {
    fn of(node: &Node) -> Option<Self> {
        let number = |property| {
            let declared = own_style(node).iter().rev();
            let mut declared = declared.filter(|declaration| declaration.property == property);
            match declared.next().map(|declaration| &declaration.value) {
                Some(StyleValue::Number { value }) => Some(*value),
                _ => None,
            }
        };
        let count = number(StyleProperty::RepeatedCopies).filter(|count| *count >= 2.0)?;
        let delay_ms = number(StyleProperty::RepeatedCopyDelay).filter(|delay| *delay != 0.0)?;
        let count = (count as usize).min(MOST_COPIES);
        Some(Self { count, delay_ms })
    }

    /// The lag of the copy that is ahead of the others.
    fn first_ms(&self) -> f64 {
        ((self.count - 1) as f64 * self.delay_ms).min(0.0)
    }
}

fn delays_within(node: &Node) -> bool {
    Step::of(node).is_some() || drawn_children(node).into_iter().any(delays_within)
}

fn ids_within(nodes: &[Node]) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    let mut left: Vec<&Node> = nodes.iter().collect();
    while let Some(node) = left.pop() {
        ids.insert(node.id().to_owned());
        left.extend(drawn_children(node));
    }
    ids
}

/// The element that holds the content of one copy of `replicator`.
fn holder(replicator: &Element, id: &str, children: Vec<Node>) -> Node {
    Node::Element(Element::plain(
        id.to_owned(),
        GENERATED_COPY_TAG,
        children,
        replicator.location.clone(),
    ))
}

#[cfg(test)]
mod tests;
