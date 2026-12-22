//! CSS transitions between two states of a screen (CSS Transitions 1 §3, CSS Transitions 2
//! §3).

use super::declared::Lists;
use super::nodes::{Nodes, Styled, telling};
use super::parts::PARTS;
use super::probe::{Marks, Side};
use super::tracks::{is_size, track};
use crate::cascade::{is_inherited_property, shorthand_or_logical_overlap, style_css_property};
use dui_core::motion::interpolate::is_continuous;
use dui_core::motion::{MotionNote, MotionNoteKind};
use dui_core::source_model as sm;
use dui_css::transition::{ListedTransition, listed_transitions};
use sm::animation::{
    Animation, AnimationFill, AnimationKeyframe, AnimationTiming, AnimationTrack, TransformPart,
};
use sm::{StyleProperty, StyleValue};
use std::collections::{BTreeMap, BTreeSet};

/// Two states of one screen, both by the ids of the new one.
pub(super) struct Change<'a> {
    pub before: &'a Nodes,
    pub after: &'a Nodes,
    /// Both states with one part of each transform alone.
    pub parts: &'a BTreeMap<TransformPart, (Nodes, Nodes)>,
    /// The nodes that were not drawn before: a value they inherit is that of the parent's
    /// new state.
    pub appearing: &'a BTreeSet<String>,
}

type Values = (StyleValue, StyleValue);
type Running = BTreeMap<(String, StyleProperty), (Values, Animation)>;

/// The elements whose transform changes while they have transitions. Each individual property
/// of the transform has a transition of its own.
pub(super) fn split_transforms(before: &Nodes, after: &Nodes) -> Marks {
    let mut marks = Marks::default();
    let transform = StyleProperty::Transform;
    for (id, node) in &after.0 {
        let old = before.0.get(id).map(|old| old.value(transform));
        let listed = lists(node).ok().flatten().unwrap_or_default();
        if !listed.is_empty() && old.is_some_and(|old| old != node.value(transform)) {
            let (element, side) = Side::split(id);
            marks.add(element, &format!("{side:?}"));
        }
    }
    marks
}

fn lists(node: &Styled) -> Result<Option<Vec<ListedTransition>>, &'static str> {
    let lists = Lists::transition(node);
    if lists.is_empty() {
        return Ok(None);
    }
    let values = lists.values().ok_or("transition")?;
    listed_transitions(&values).map(Some)
}

pub(super) fn transitions(change: &Change<'_>, notes: &mut Vec<MotionNote>) -> Vec<Animation> {
    let mut running = Running::new();
    let mut open = Vec::new();
    let mut animations = Vec::new();
    for (id, node) in &change.after.0 {
        let Some(old) = change.before.0.get(id) else {
            continue;
        };
        let (changed, unknown) = changed(old, node);
        if changed.is_empty() && unknown.is_empty() {
            continue;
        }
        let listed = match lists(node) {
            Ok(listed) => listed.unwrap_or_default(),
            Err(property) => {
                notes.push(note(
                    id,
                    property.into(),
                    None,
                    "the value of this property cannot be read",
                ));
                continue;
            }
        };
        if !listed.is_empty() {
            notes.extend(
                (unknown.into_iter())
                    .map(|property| note(id, "transition".into(), Some(property), UNKNOWN)),
            );
        }
        for (property, values) in changed {
            if property == StyleProperty::Transform {
                animations.extend(part_transitions(change, id, &listed));
            } else if let Some(animation) = own_transition(change, id, property, &values, &listed) {
                running.insert((id.clone(), property), (values, animation));
            } else {
                open.push((id, property, values));
            }
        }
    }
    let followers = follow(change, &mut running, open, notes);
    animations.extend(running.into_values().map(|(_, animation)| animation));
    animations.extend(followers);
    animations
}

pub(super) fn note(
    target: &str,
    animation: String,
    property: Option<StyleProperty>,
    reason: &'static str,
) -> MotionNote {
    MotionNote {
        animation,
        target: target.to_owned(),
        property,
        kind: MotionNoteKind::Open(reason),
    }
}

pub(super) const UNKNOWN: &str = "its value in one of the two states is unknown";

/// The properties with another value, and those with a value in only one of the states.
fn changed(old: &Styled, node: &Styled) -> (Vec<(StyleProperty, Values)>, Vec<StyleProperty>) {
    let (before, after) = (old.values(), node.values());
    let differing = (before.keys().chain(after.keys()).copied())
        .filter(|property| before.get(property) != after.get(property))
        .filter(|property| old.value(*property) != node.value(*property))
        .collect();
    let mut changed = Vec::new();
    let mut unknown = Vec::new();
    for property in telling(differing) {
        match old.value(property).zip(node.value(property)) {
            Some(values) => changed.push((property, values)),
            None => unknown.push(property),
        }
    }
    (changed, unknown)
}

/// The transition the element itself declares for the property.
fn own_transition(
    change: &Change<'_>,
    id: &str,
    property: StyleProperty,
    values: &Values,
    listed: &[ListedTransition],
) -> Option<Animation> {
    let css = style_css_property(property)?;
    let names = |listed: &&ListedTransition| {
        listed.property == "all" || shorthand_or_logical_overlap(&listed.property, css)
    };
    let listed = last_match(listed, names)?;
    let track = state_track(change, id, property, values);
    let runs = runs(listed, &track, values);
    runs.then(|| transition(change, id, css, listed, vec![track]))
}

/// The transitions of the individual transform properties. Each keeps the parts it does not
/// move at their new value.
fn part_transitions(change: &Change<'_>, id: &str, listed: &[ListedTransition]) -> Vec<Animation> {
    let property = StyleProperty::Transform;
    let values: Vec<Values> = (PARTS.iter())
        .filter_map(|(part, _)| {
            let (before, after) = change.parts.get(part)?;
            let value = |nodes: &Nodes| nodes.0.get(id)?.value(property);
            Some((value(before)?, value(after)?))
        })
        .collect();
    let tracks = |moving: usize| -> Vec<AnimationTrack> {
        let parts = PARTS.iter().zip(&values).enumerate();
        parts
            .map(|(index, ((part, _), values))| {
                let mut track = state_track(change, id, property, values);
                track.part = Some(*part);
                track.base = Some(values.1.clone());
                if index != moving {
                    track.keyframes.clear();
                }
                track
            })
            .collect()
    };
    let moving = PARTS.iter().zip(&values).enumerate();
    moving
        .filter(|(_, (_, (from, to)))| from != to)
        .filter_map(|(index, ((_, css), values))| {
            let names =
                |listed: &&ListedTransition| listed.property == "all" || listed.property == *css;
            let listed = last_match(listed, names)?;
            let tracks = tracks(index);
            runs(listed, &tracks[index], values)
                .then(|| transition(change, id, css, listed, tracks))
        })
        .collect()
}

/// CSS Transitions 1 §3: the last entry that names the property counts.
fn last_match(
    listed: &[ListedTransition],
    names: impl Fn(&&ListedTransition) -> bool,
) -> Option<&ListedTransition> {
    listed.iter().rev().find(names)
}

/// CSS Transitions 1 §3 and CSS Transitions 2 §3: a transition takes time and has values on
/// its way, or is allowed to swap them.
fn runs(listed: &ListedTransition, track: &AnimationTrack, (from, to): &Values) -> bool {
    listed.duration_ms.max(0.0) + listed.delay_ms > 0.0
        && (listed.discrete || is_continuous(track.property, from, to, track.into()))
}

pub(super) fn keyframe(offset: f64, value: &StyleValue) -> AnimationKeyframe {
    AnimationKeyframe {
        offset,
        value: Some(value.clone()),
        easing: None,
        composition: None,
    }
}

/// The track from the value of the state before to the one after.
fn state_track(
    change: &Change<'_>,
    id: &str,
    property: StyleProperty,
    values: &Values,
) -> AnimationTrack {
    let space = |nodes: &Nodes| nodes.0.get(id)?.spaces.get(&property).copied();
    AnimationTrack {
        interpolation: space(change.before).or_else(|| space(change.after)),
        layout_sizes: is_size(property) && change.after.blends_layout_sizes(id),
        ..track(
            property,
            vec![keyframe(0.0, &values.0), keyframe(1.0, &values.1)],
        )
    }
}

fn transition(
    change: &Change<'_>,
    id: &str,
    css: &str,
    listed: &ListedTransition,
    tracks: Vec<AnimationTrack>,
) -> Animation {
    Animation {
        id: format!("{id}/transition-{css}"),
        target: id.to_owned(),
        trigger: None,
        start_ms: None,
        timeline: None,
        timing: AnimationTiming {
            duration_ms: Some(listed.duration_ms),
            delay_ms: Some(listed.delay_ms).filter(|delay| *delay != 0.0),
            fill: Some(AnimationFill::Backwards),
            easing: Some(listed.easing.clone()),
            ..AnimationTiming::default()
        },
        composition: None,
        order: 0,
        tracks,
        keyframes: None,
        geometry: None,
        reduced_motion: None,
        location: change.after.0[id].location.clone(),
    }
}

/// Values that change without a transition of their own because they are those of another
/// value: inherited ones, and colors that are the text color.
fn follow(
    change: &Change<'_>,
    running: &mut Running,
    open: Vec<(&String, StyleProperty, Values)>,
    notes: &mut Vec<MotionNote>,
) -> Vec<Animation> {
    if !change.appearing.is_empty() {
        let inherited: Vec<_> = (running.iter())
            .filter(|((id, _), _)| change.appearing.contains(id))
            .filter(|((id, property), (values, _))| {
                source(change, running, id, *property, values).is_some()
            })
            .map(|(key, _)| key.clone())
            .collect();
        running.retain(|key, _| !inherited.contains(key));
    }
    let mut followers = Vec::new();
    for (id, property, values) in open {
        if let Some(animation) = source(change, running, id, property, &values) {
            followers.push(Animation {
                id: format!("{}/{id}/{property:?}", animation.id),
                target: id.clone(),
                tracks: vec![state_track(change, id, property, &values)],
                ..animation.clone()
            });
        } else if depends_on_font_size(&values)
            && (change.after.chain(id))
                .any(|id| running.contains_key(&(id.to_owned(), StyleProperty::FontSize)))
        {
            let reason = "its value follows a font size in transition";
            notes.push(note(id, "transition".into(), Some(property), reason));
        }
    }
    followers
}

fn depends_on_font_size((from, to): &Values) -> bool {
    matches!(
        (from, to),
        (StyleValue::Length { .. }, StyleValue::Length { .. })
    )
}

/// The transition of the value that `property` of `id` takes over.
fn source<'a>(
    change: &Change<'_>,
    running: &'a Running,
    id: &str,
    property: StyleProperty,
    values: &Values,
) -> Option<&'a Animation> {
    let same = |id: &str, property| {
        let (other, animation) = running.get(&(id.to_owned(), property))?;
        (other == values).then_some(animation)
    };
    if is_inherited_property(property) {
        let mut ancestors = change.after.chain(id).skip(1);
        if let Some(animation) = ancestors.find_map(|id| same(id, property)) {
            return Some(animation);
        }
    }
    if matches!(values.0, StyleValue::Color { .. }) && property != StyleProperty::Color {
        return (change.after.chain(id)).find_map(|id| same(id, StyleProperty::Color));
    }
    None
}
