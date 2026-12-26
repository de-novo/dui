//! CSS animations and transitions as model animations (source model §9).
//!
//! The values of a keyframe follow the whole cascade: variables, `inherit`, `currentcolor`,
//! relative lengths and shorthands. Rather than computing them a second time, this module
//! expands the screen once without animations and once for each keyframe, with the
//! keyframe's declarations in the place CSS Cascade 5 §6.1 gives the animation origin. What
//! differs is what the keyframe changes, on the element and on everything that depends on it.

mod begun;
mod colors;
mod declared;
pub(crate) mod definitions;
mod halfway;
mod keyframes;
mod nodes;
mod pairs;
mod parts;
mod past;
pub(crate) mod placed;
pub(crate) mod probe;
mod smil;
mod timelines;
mod tracks;
mod transitions;

pub(crate) use declared::{is_list_property, is_starting_style};
pub use keyframes::BEGAN_BEFORE;

use crate::expansion::expand_model_inner;
use crate::options::{ExpandError, ExpandOptions, ExpandedModel};
use declared::Source;
use dui_core::motion::MotionNote;
use dui_core::source_model as sm;
use nodes::Nodes;
use pairs::Pairs;
use past::{Past, State};
use probe::Marks;
use sm::animation::{Animation, TransformPart};
use std::collections::{BTreeMap, BTreeSet};

/// An expansion that knows its motion.
#[derive(Clone, Debug)]
pub struct MotionExpansion {
    /// The screen without its animations; they are in `model.animations`.
    pub expanded: ExpandedModel,
    /// The screen that a change of state left, with ids of its own.
    pub before: Option<ExpandedModel>,
    /// Animations of the source that are not in the model, with the reason.
    pub notes: Vec<MotionNote>,
}

/// Expands `options.component` with the animations and entry transitions that start when it
/// appears. `dui_core::motion::sample` gives the screen of one moment.
pub fn expand_with_motion(
    model: &sm::SourceModel,
    options: &ExpandOptions,
) -> Result<MotionExpansion, ExpandError> {
    let mut notes = Vec::new();
    let animated = smil::with_smil(model, &mut notes);
    let model = animated.as_ref().unwrap_or(model);
    let source = Source::new(model, options.viewport);
    let mut expanded = still(&source, options)?;
    let nodes = Nodes::of(&expanded.model, &source.colors);
    let scripted = scripted(&mut expanded.model.animations);
    let mut animations = keyframes::animations(&source, options, &nodes, &scripted, &mut notes)?;
    if let Some(starting) = source.starting_style() {
        let past = Past::none(Some((&starting, options)), &nodes);
        let states = States::of(&past, (&source, options), &nodes)?;
        animations.extend(transitions::transitions(&states.change(), &mut notes));
    }
    finish(&mut expanded, animations);
    Ok(MotionExpansion {
        expanded,
        before: None,
        notes,
    })
}

/// Expands the state `after` with the transitions that lead to it from the state `before` of
/// the same component, together with its animations.
pub fn expand_change(
    before: (&sm::SourceModel, &ExpandOptions),
    after: (&sm::SourceModel, &ExpandOptions),
) -> Result<MotionExpansion, ExpandError> {
    let old_source = Source::new(before.0, before.1.viewport);
    let source = Source::new(after.0, after.1.viewport);
    let left = still(&old_source, before.1)?;
    let mut expanded = still(&source, after.1)?;
    let nodes = Nodes::of(&expanded.model, &source.colors);
    let pairs = Pairs::of(&left, &expanded);
    let old = Nodes::of(&left.model, &old_source.colors).renamed(&pairs);
    let mut notes = keyframes::continued((&old_source, &old), (&source, &nodes));
    notes.extend(smil::began_before(after.0));
    let scripted = scripted(&mut expanded.model.animations);
    let mut animations = keyframes::animations(&source, after.1, &nodes, &scripted, &mut notes)?;

    let starting = source.starting_style();
    let starting = starting.as_ref().map(|starting| (starting, after.1));
    let past = Past::of(((&old_source, before.1), &pairs), starting, &old, &nodes);
    let states = States::of(&past, (&source, after.1), &nodes)?;
    let change = states.change();
    animations.extend(transitions::transitions(&change, &mut notes));
    let left_screen = begun::Left {
        animations: &left.model.animations,
        kept: &pairs.reversed(),
        sources: &left.report.sources,
    };
    let own = std::mem::take(&mut expanded.model.animations);
    let own = begun::begun(
        own,
        &expanded.report.sources,
        &left_screen,
        &change,
        &mut notes,
    );
    animations.extend(own);
    finish(&mut expanded, animations);
    Ok(MotionExpansion {
        expanded,
        before: Some(left),
        notes,
    })
}

/// Takes the animations whose values are still those of a keyframes definition.
fn scripted(animations: &mut Vec<Animation>) -> Vec<Animation> {
    let (scripted, own) = std::mem::take(animations)
        .into_iter()
        .partition(|animation| animation.keyframes.is_some());
    *animations = own;
    scripted
}

fn still(source: &Source, options: &ExpandOptions) -> Result<ExpandedModel, ExpandError> {
    expand_model_inner(&source.still, options, false, &Marks::default())
}

/// The nodes of a screen before and after it came to its state.
struct States<'a> {
    before: Nodes,
    after: &'a Nodes,
    parts: BTreeMap<TransformPart, (Nodes, Nodes)>,
    appearing: &'a BTreeSet<String>,
}

impl<'a> States<'a> {
    fn of(past: &'a Past<'_>, after: State<'_>, nodes: &'a Nodes) -> Result<Self, ExpandError> {
        let before = past.nodes(|(source, options), _| {
            Ok(Nodes::of(&still(source, options)?.model, &source.colors))
        })?;
        let marks = transitions::split_transforms(&before, nodes);
        let mut parts = BTreeMap::new();
        if !marks.is_empty() {
            for (part, _) in parts::PARTS {
                let isolated = |(source, options): State<'_>, marks: &Marks| {
                    let model = parts::isolated(&source.still, part);
                    let expanded = expand_model_inner(&model, options, false, marks)?;
                    Ok(Nodes::of(&expanded.model, &source.colors))
                };
                let before = past.nodes(|state, pairs| match pairs {
                    Some(pairs) => isolated(state, &marks.renamed(&pairs.reversed())),
                    None => isolated(state, &marks),
                })?;
                parts.insert(part, (before, isolated(after, &marks)?));
            }
        }
        Ok(Self {
            before,
            after: nodes,
            parts,
            appearing: &past.appearing,
        })
    }

    fn change(&self) -> transitions::Change<'_> {
        transitions::Change {
            before: &self.before,
            after: self.after,
            parts: &self.parts,
            appearing: self.appearing,
        }
    }
}

fn finish(expanded: &mut ExpandedModel, animations: Vec<Animation>) {
    for component in &mut expanded.model.components {
        declared::forget_lists(&mut component.root);
    }
    let reasons = &mut expanded.report.unresolved_style_entries_by_reason;
    reasons.retain(|reason, _| !declared::is_about_lists(reason));
    expanded.model.animations.extend(animations);
    expanded.model.animations.sort_by(|a, b| a.id.cmp(&b.id));
}
