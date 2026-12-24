//! The motion of a part, such as that of the bar of an unknown progress. The look writes the
//! timing and the keyframes of the model; the values are those of any style of the look.

use super::table::Values;
use super::value::{Context, Style, apply};
use crate::source_model::Location;
use crate::source_model::animation::{
    Animation, AnimationKeyframe, AnimationTiming, AnimationTrack, Easing,
};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Moves {
    #[serde(default)]
    pub only: Vec<String>,
    timing: AnimationTiming,
    keyframes: Vec<Frame>,
}

/// The styles of a moment. Every keyframe has the same properties.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    offset: f64,
    style: Values,
    /// The curve to the next keyframe. Absent means linear.
    easing: Option<Easing>,
}

impl Moves {
    /// The animation with its id, of the node with the other id.
    pub fn animation(
        &self,
        (id, target): (String, &str),
        location: &Location,
        context: &dyn Context,
    ) -> Result<Animation, String> {
        let mut tracks: Vec<AnimationTrack> = Vec::new();
        for (at, frame) in self.keyframes.iter().enumerate() {
            let mut style = Style::new();
            apply(&mut style, &frame.style, context)?;
            if at > 0 && !style.keys().eq(tracks.iter().map(|track| &track.property)) {
                return Err(format!("the keyframes of {id} have other properties"));
            }
            for (track, (property, value)) in style.into_iter().enumerate() {
                if at == 0 {
                    tracks.push(empty(property));
                }
                tracks[track].keyframes.push(AnimationKeyframe {
                    offset: frame.offset,
                    value: Some(value),
                    easing: frame.easing.clone(),
                    composition: None,
                });
            }
        }
        Ok(Animation {
            id,
            target: target.to_owned(),
            trigger: None,
            start_ms: None,
            timeline: None,
            timing: self.timing.clone(),
            composition: None,
            order: 0,
            tracks,
            keyframes: None,
            geometry: None,
            reduced_motion: None,
            location: location.clone(),
        })
    }
}

fn empty(property: crate::source_model::StyleProperty) -> AnimationTrack {
    AnimationTrack {
        property,
        part: None,
        base: None,
        keyframes: Vec::new(),
        layout_sizes: false,
        images: None,
        interpolation: None,
        discrete: false,
    }
}
