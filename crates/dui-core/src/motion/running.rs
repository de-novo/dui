//! Which animations take part in a moment, and how far each of them is.

use crate::motion::copies::Lag;
use crate::motion::moment::Moment;
use crate::motion::sample::{MotionNote, MotionNoteKind};
use crate::motion::timing::{self, Progress};
use crate::source_model::animation::{
    Animation, AnimationFill, AnimationIterations, AnimationReducedMotion, AnimationTimeline,
    AnimationTiming, AnimationTrigger, TimelineRange,
};
use crate::source_model::{Motion, ReducedMotion, SourceModel, StyleValue};
use std::collections::BTreeMap;

/// An animation with an effect at the moment.
pub struct Running {
    pub animation: Animation,
    pub progress: Progress,
}

/// The animations of `model` with an effect, in the order they apply.
pub fn running(
    model: &SourceModel,
    moment: &Moment,
    lags: &BTreeMap<String, Lag>,
    tokens: &BTreeMap<String, StyleValue>,
    notes: &mut Vec<MotionNote>,
) -> Vec<Running> {
    let mut running = Vec::new();
    for mut animation in all(model, moment) {
        let lag = lags.get(&animation.id).copied().unwrap_or_default();
        match progress(&animation, moment, lag) {
            Ok(None) => {}
            Ok(Some(progress)) => {
                resolve_tokens(&mut animation, tokens);
                running.push(Running {
                    animation,
                    progress,
                });
            }
            Err(kind) => notes.push(MotionNote {
                animation: animation.id,
                target: animation.target,
                property: None,
                kind,
            }),
        }
    }
    running.sort_by_key(|running| running.animation.order);
    running
}

/// Every animation of `model` in the union form.
pub fn all(model: &SourceModel, moment: &Moment) -> impl Iterator<Item = Animation> {
    (model.motion.iter())
        .map(|motion| from_motion(motion, moment.reduced_motion))
        .chain(model.animations.iter().cloned())
}

/// A motion item in the union form. Its replacement for less motion is a value that stands.
fn from_motion(motion: &Motion, reduced: bool) -> Animation {
    let mut animation = Animation::from(motion);
    match &motion.reduced_motion {
        Some(ReducedMotion::Replacement { value }) if reduced => {
            for keyframe in (animation.tracks.iter_mut()).flat_map(|track| &mut track.keyframes) {
                keyframe.value = Some(value.clone());
            }
        }
        Some(ReducedMotion::None) => {
            animation.reduced_motion = Some(AnimationReducedMotion::Finish);
        }
        Some(ReducedMotion::Replacement { .. }) | None => {}
    }
    animation
}

fn progress(
    animation: &Animation,
    moment: &Moment,
    lag: Lag,
) -> Result<Option<Progress>, MotionNoteKind> {
    let started = moment.started.get(&animation.id).copied();
    let start = match &animation.trigger {
        None => started.or(animation.start_ms).unwrap_or_default(),
        Some(
            AnimationTrigger::State { .. }
            | AnimationTrigger::Presence { .. }
            | AnimationTrigger::Gesture
            | AnimationTrigger::Change,
        ) => started.ok_or(MotionNoteKind::Waiting)?,
    };
    if animation.keyframes.is_some() {
        return Err(MotionNoteKind::Open(
            "its keyframes are still in the style sheet; expansion gives them values",
        ));
    }
    if animation.timing.speed.is_some() {
        return Err(MotionNoteKind::Open(
            "it takes as long as its way needs, and the way was not laid out",
        ));
    }
    if start > moment.time_ms {
        return Err(MotionNoteKind::Waiting);
    }
    let timing = &animation.timing;
    if moment.reduced_motion {
        match animation.reduced_motion {
            Some(AnimationReducedMotion::Omit) => return Ok(None),
            Some(AnimationReducedMotion::Finish) => return at_end(timing),
            None => {}
        }
    }
    let Some(timeline) = &animation.timeline else {
        let time = moment.time_ms - start;
        let over = lag.is_some() && timing::is_over(timing, time - lag.first_ms);
        if over {
            return Ok(None);
        }
        return timing::progress(timing, time - lag.own_ms).map_err(MotionNoteKind::Open);
    };
    let along = moment
        .progress
        .get(&animation.id)
        .ok_or(MotionNoteKind::Open(
            "the progress of its scroll timeline is not given",
        ))?;
    let (AnimationTimeline::Scroll { range, .. } | AnimationTimeline::View { range, .. }) =
        timeline;
    on_timeline(timing, *along, *range)
}

/// The end state. An endless animation has none, so its first iteration ends it.
fn at_end(timing: &AnimationTiming) -> Result<Option<Progress>, MotionNoteKind> {
    let mut timing = timing.clone();
    if matches!(timing.iterations, Some(AnimationIterations::Endless(_))) {
        timing.iterations = None;
        timing.fill = Some(AnimationFill::Both);
    }
    timing.paused = false;
    timing.playback_rate = None;
    let end = length_ms(&timing).map_err(MotionNoteKind::Open)?;
    timing::progress(&timing, end).map_err(MotionNoteKind::Open)
}

/// The time from the start of the delay to the end of the end delay.
fn length_ms(timing: &AnimationTiming) -> Result<f64, &'static str> {
    let count = match timing.iterations {
        None => 1.0,
        Some(AnimationIterations::Count(count)) => count,
        Some(AnimationIterations::Endless(_)) => {
            return Err("an endless animation has no place on a scroll timeline");
        }
    };
    let duration = timing::iteration_ms(timing).ok_or("a spring without damping never settles")?;
    let delays = timing.delay_ms.unwrap_or_default() + timing.end_delay_ms.unwrap_or_default();
    Ok(duration * count + delays)
}

/// Web Animations 2 §4.4: on a progress timeline the delays and the duration keep their
/// proportions and together fill the range.
fn on_timeline(
    timing: &AnimationTiming,
    along: f64,
    range: Option<TimelineRange>,
) -> Result<Option<Progress>, MotionNoteKind> {
    let range = range.unwrap_or(TimelineRange {
        start: 0.0,
        end: 1.0,
    });
    let local = (along - range.start) / (range.end - range.start);
    let mut timing = timing.clone();
    if timing.duration_ms.unwrap_or_default() == 0.0 {
        timing.duration_ms = Some(1000.0);
    }
    // At the very end of a timeline the animation is still active.
    if (0.0..=1.0).contains(&local) {
        timing.fill = Some(AnimationFill::Both);
    }
    let length = length_ms(&timing).map_err(MotionNoteKind::Open)?;
    timing::progress(&timing, local * length).map_err(MotionNoteKind::Open)
}

/// The values of the tokens that have one value in every mode.
pub fn token_values(model: &SourceModel) -> BTreeMap<String, StyleValue> {
    (model.tokens.iter())
        .filter(|token| token.modes.is_empty())
        .map(|token| (token.id.clone(), token.value.clone()))
        .collect()
}

/// A token stands for its value; one whose value depends on a mode stays as it is.
fn resolve_tokens(animation: &mut Animation, tokens: &BTreeMap<String, StyleValue>) {
    for track in &mut animation.tracks {
        let values = track
            .keyframes
            .iter_mut()
            .map(|keyframe| &mut keyframe.value);
        for value in values.chain([&mut track.base]).flatten() {
            *value = without_token(value.clone(), tokens);
        }
    }
}

pub fn without_token(value: StyleValue, tokens: &BTreeMap<String, StyleValue>) -> StyleValue {
    let StyleValue::Token { token, resolved } = &value else {
        return value;
    };
    let known = resolved.as_deref().or_else(|| tokens.get(token)).cloned();
    known.unwrap_or(value)
}
