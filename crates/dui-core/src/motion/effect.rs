//! One track of keyframes at one progress (Web Animations 1 §5.3).

use crate::motion::easing::{EasingInput, ease};
use crate::motion::interpolate::{Blend, compose, interpolate};
use crate::motion::timing::Progress;
use crate::source_model::StyleValue;
use crate::source_model::animation::{
    AnimationComposition, AnimationKeyframe, AnimationTrack, Easing,
};

/// A keyframe of the track, or the value under the animation at an end without one.
#[derive(Clone, Copy)]
struct Frame<'a> {
    offset: f64,
    keyframe: Option<&'a AnimationKeyframe>,
}

const UNKNOWN: &str = "its value without the animation is unknown";

/// The value the track gives over `under`, the value below it. That one may be unknown as
/// long as the keyframes do not build on it.
pub fn value(
    track: &AnimationTrack,
    composition: AnimationComposition,
    progress: &Progress,
    under: Option<&StyleValue>,
) -> Blend<StyleValue> {
    let frames = frames(track);
    let at = |frame: &Frame<'_>| {
        let own = frame.keyframe.and_then(|k| Some((k, k.value.as_ref()?)));
        let how = own.map(|(keyframe, _)| keyframe.composition.unwrap_or(composition));
        match (own, under) {
            (Some((_, value)), _) if how == Some(AnimationComposition::Replace) => {
                Blend::Value(value.clone())
            }
            (Some((_, value)), Some(under)) => {
                compose(track.property, under, value, how.unwrap_or_default())
            }
            (None, Some(under)) => Blend::Value(under.clone()),
            (_, None) => Blend::Unsupported(UNKNOWN),
        }
    };
    let (start, end) = match segment(&frames, progress.value) {
        Segment::Rest(frame) => return at(&frame),
        Segment::Between(start, end) => (start, end),
    };
    let span = end.offset - start.offset;
    let easing = start.keyframe.and_then(|keyframe| keyframe.easing.as_ref());
    let way = ease(
        easing.unwrap_or(&Easing::Linear),
        EasingInput {
            progress: (progress.value - start.offset) / span,
            duration_ms: span * progress.duration_ms,
            before: progress.before,
        },
    );
    match (at(&start), at(&end)) {
        (Blend::Value(from), Blend::Value(to)) => {
            interpolate(track.property, &from, &to, way, track.into())
        }
        (Blend::Unsupported(reason), _) | (_, Blend::Unsupported(reason)) => {
            Blend::Unsupported(reason)
        }
        (Blend::Discrete, _) | (_, Blend::Discrete) => Blend::Discrete,
    }
}

/// The keyframes with both ends present.
fn frames(track: &AnimationTrack) -> Vec<Frame<'_>> {
    let end = |offset| Frame {
        offset,
        keyframe: None,
    };
    let mut frames: Vec<Frame<'_>> = (track.keyframes.iter())
        .map(|keyframe| Frame {
            offset: keyframe.offset,
            keyframe: Some(keyframe),
        })
        .collect();
    if frames.first().is_none_or(|frame| frame.offset > 0.0) {
        frames.insert(0, end(0.0));
    }
    if frames.last().is_none_or(|frame| frame.offset < 1.0) {
        frames.push(end(1.0));
    }
    frames
}

enum Segment<'a> {
    Rest(Frame<'a>),
    Between(Frame<'a>, Frame<'a>),
}

/// The two keyframes around the progress. Several keyframes at one end are a jump there.
fn segment<'a>(frames: &[Frame<'a>], progress: f64) -> Segment<'a> {
    let first = frames.partition_point(|frame| frame.offset <= 0.0);
    let last = frames.partition_point(|frame| frame.offset < 1.0);
    if progress < 0.0 && first > 1 {
        return Segment::Rest(frames[0]);
    }
    if progress >= 1.0 && frames.len() - last > 1 {
        return Segment::Rest(frames[frames.len() - 1]);
    }
    let after = frames.partition_point(|frame| frame.offset <= progress);
    let start = after.clamp(first, last) - 1;
    Segment::Between(frames[start], frames[start + 1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::StyleProperty;
    use crate::source_model::animation::StepPosition;

    fn keyframe(offset: f64, value: f64) -> AnimationKeyframe {
        AnimationKeyframe {
            offset,
            value: Some(StyleValue::Number { value }),
            easing: None,
            composition: None,
        }
    }

    fn at(keyframes: Vec<AnimationKeyframe>, how: AnimationComposition, progress: f64) -> f64 {
        let track = AnimationTrack {
            property: StyleProperty::StrokeMiterlimit,
            part: None,
            base: None,
            keyframes,
            interpolation: None,
            layout_sizes: false,
            discrete: false,
            images: None,
        };
        let progress = Progress {
            value: progress,
            iteration: 0,
            before: false,
            ended: false,
            duration_ms: 1000.0,
        };
        let under = StyleValue::Number { value: 10.0 };
        let Blend::Value(StyleValue::Number { value }) =
            value(&track, how, &progress, Some(&under))
        else {
            panic!("a number");
        };
        value
    }

    #[test]
    fn missing_ends_are_the_value_below() {
        let middle = || vec![keyframe(0.5, 20.0)];
        let replace = AnimationComposition::Replace;
        assert_eq!(at(middle(), replace, 0.25), 15.0);
        assert_eq!(at(middle(), replace, 0.5), 20.0);
        assert_eq!(at(middle(), replace, 0.75), 15.0);
        assert_eq!(at(Vec::new(), replace, 0.3), 10.0);
        assert_eq!(at(middle(), AnimationComposition::Add, 0.5), 30.0);
    }

    #[test]
    fn progress_outside_the_ends_continues_the_nearest_segment() {
        let line = || {
            vec![
                keyframe(0.0, 10.0),
                keyframe(0.5, 20.0),
                keyframe(1.0, 40.0),
            ]
        };
        let replace = AnimationComposition::Replace;
        assert_eq!(at(line(), replace, -0.1), 8.0);
        assert_eq!(at(line(), replace, 1.1), 44.0);
    }

    #[test]
    fn several_keyframes_at_one_offset_are_a_jump() {
        let jump = || {
            vec![
                keyframe(0.0, 1.0),
                keyframe(0.5, 2.0),
                keyframe(0.5, 5.0),
                keyframe(1.0, 7.0),
                keyframe(1.0, 9.0),
            ]
        };
        let replace = AnimationComposition::Replace;
        assert_eq!(at(jump(), replace, 0.5), 5.0);
        assert_eq!(at(jump(), replace, 0.25), 1.5);
        assert_eq!(at(jump(), replace, 0.75), 6.0);
        assert_eq!(at(jump(), replace, 1.0), 9.0);
    }

    #[test]
    fn a_segment_has_its_own_curve() {
        let mut frames = vec![keyframe(0.0, 0.0), keyframe(0.5, 10.0), keyframe(1.0, 20.0)];
        frames[1].easing = Some(Easing::Steps {
            count: 2,
            position: StepPosition::JumpEnd,
        });
        let replace = AnimationComposition::Replace;
        assert_eq!(at(frames.clone(), replace, 0.25), 5.0);
        assert_eq!(at(frames.clone(), replace, 0.7), 10.0);
        assert_eq!(at(frames, replace, 0.75), 15.0);
    }
    /// A layer that fades cuts at its box until its opacity is 1, and the clip of the element
    /// itself stays (`fadeCuts` in `fixtures/native-motion/samples.json`).
    #[test]
    fn a_clip_can_cut_what_the_one_below_leaves() {
        let clip = |edge: f64| {
            let edge = serde_json::json!({ "value": edge, "unit": "px" });
            let inset =
                serde_json::json!({ "top": edge, "right": edge, "bottom": edge, "left": edge });
            serde_json::json!({ "kind": "clipShape", "clips": [{ "shape": { "inset": inset } }] })
        };
        let track: AnimationTrack = serde_json::from_value(serde_json::json!({
            "property": "clipShape",
            "keyframes": [
                { "offset": 0, "value": clip(0.0), "composition": "intersect" },
                { "offset": 1, "value": clip(0.0), "composition": "intersect" },
                { "offset": 1 }
            ]
        }))
        .expect("a track");
        let clips = |progress: f64, under: serde_json::Value| {
            let progress = Progress {
                value: progress,
                iteration: 0,
                before: false,
                ended: false,
                duration_ms: 1000.0,
            };
            let under = serde_json::from_value(under).expect("a value");
            match value(
                &track,
                AnimationComposition::Replace,
                &progress,
                Some(&under),
            ) {
                Blend::Value(StyleValue::ClipShape { clips }) => clips.len(),
                Blend::Value(StyleValue::Keyword { .. }) => 0,
                Blend::Value(_) | Blend::Unsupported(_) | Blend::Discrete => panic!("a clip"),
            }
        };
        let none = serde_json::json!({ "kind": "keyword", "value": "none" });
        assert_eq!([0.0, 0.5, 1.0].map(|at| clips(at, clip(4.0))), [2, 2, 1]);
        assert_eq!([0.0, 0.5, 1.0].map(|at| clips(at, none.clone())), [1, 1, 0]);
    }
}
