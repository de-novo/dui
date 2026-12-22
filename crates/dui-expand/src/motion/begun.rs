//! Animations of the source model that a change of state starts (source model §9).

use super::nodes::Nodes;
use super::placed::Copies;
use super::transitions::{Change, UNKNOWN, keyframe, note};
use dui_core::motion::MotionNote;
use dui_core::source_model::animation::{
    Animation, AnimationTrack, AnimationTrigger, GeometryTransition,
};
use dui_core::source_model::{PresencePhase, StyleValue};
use std::collections::{BTreeMap, BTreeSet};

/// The screen that a change leaves.
pub(super) struct Left<'a> {
    /// Its animations, with the ids it has itself.
    pub animations: &'a [Animation],
    /// The ids of its nodes that the new screen has too, by their new ids.
    pub kept: &'a BTreeMap<String, String>,
    pub sources: &'a [(String, String)],
}

/// The animations of the new state after the change: those that it starts begin at time
/// zero, those without a change go away, and the others wait on.
pub(super) fn begun(
    animations: Vec<Animation>,
    new_sources: &[(String, String)],
    left: &Left<'_>,
    change: &Change<'_>,
    notes: &mut Vec<MotionNote>,
) -> Vec<Animation> {
    let (old, new) = (Copies::of(left.sources), Copies::of(new_sources));
    let kept: BTreeSet<&str> = left.kept.values().map(String::as_str).collect();
    for animation in left.animations {
        if is_presence(animation, PresencePhase::Exit) && !kept.contains(animation.target.as_str())
        {
            let (id, reason) = (animation.id.clone(), "the new state does not have its node");
            notes.push(note(&animation.target, id, None, reason));
        }
    }
    let mut begin = |mut animation: Animation| {
        if is_presence(&animation, PresencePhase::Enter) && enters(change, &animation.target) {
            animation.trigger = None;
        }
        if animation.trigger != Some(AnimationTrigger::Change) {
            return Some(animation);
        }
        animation.trigger = None;
        animation.geometry = animation.geometry.take().and_then(|geometry| {
            let target = &animation.target;
            // The node with the same key on the screen before; without one nothing moves.
            let matched = match &geometry.matched {
                None => left.kept.get(target)?.clone(),
                Some(source) => {
                    let (index, count) = new.position(target);
                    old.beside(source, index, count)?.to_owned()
                }
            };
            Some(GeometryTransition {
                matched: Some(matched),
                ..geometry
            })
        });
        let tracks = std::mem::take(&mut animation.tracks).into_iter();
        animation.tracks = tracks
            .filter_map(|track| changed_track(change, &animation, track, notes))
            .collect();
        (animation.geometry.is_some() || !animation.tracks.is_empty()).then_some(animation)
    };
    animations.into_iter().filter_map(&mut begin).collect()
}

fn is_presence(animation: &Animation, phase: PresencePhase) -> bool {
    animation.trigger == Some(AnimationTrigger::Presence { phase })
}

/// The first new node of a branch appears; what is inside it was always there for it.
fn enters(change: &Change<'_>, id: &str) -> bool {
    let nodes: &Nodes = change.after;
    let mut chain = nodes.chain(id).map(|id| change.appearing.contains(id));
    chain.next() == Some(true) && chain.next() != Some(true)
}

/// The track with the values of the two states at its ends. Keyframes between them stay.
fn changed_track(
    change: &Change<'_>,
    animation: &Animation,
    mut track: AnimationTrack,
    notes: &mut Vec<MotionNote>,
) -> Option<AnimationTrack> {
    let (id, property) = (&animation.target, track.property);
    let old = change.before.0.get(id)?.value(property);
    let new = change.after.0.get(id)?.value(property);
    if old == new {
        return None;
    }
    let Some((from, to)) = old.zip(new) else {
        notes.push(note(id, animation.id.clone(), Some(property), UNKNOWN));
        return None;
    };
    let mut end = |offset: f64, value: &StyleValue| {
        if !(track.keyframes.iter()).any(|keyframe| keyframe.offset == offset) {
            let place = if offset == 0.0 {
                0
            } else {
                track.keyframes.len()
            };
            track.keyframes.insert(place, keyframe(offset, value));
        }
    };
    end(0.0, &from);
    end(1.0, &to);
    Some(track)
}
