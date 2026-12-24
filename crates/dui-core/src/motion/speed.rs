//! Animations that give a speed instead of a duration.
//!
//! How long such an animation takes follows from its way, and the way from layout. Whoever has
//! a layout measures where the box is drawn on each screen of [`Way::ends`] and puts the
//! distance back with [`settle`]; from then on the animation has an ordinary duration.

use super::layout_sizes::put;
use crate::source_model::{
    Length, LengthUnit, SourceModel, StyleProperty, StyleValue, TransformOperation, TranslateAxes,
    TranslateOperation,
};

/// The way of an animation with a speed: the transforms at its two ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    pub animation: String,
    /// The node that moves.
    pub node: String,
    from: StyleValue,
    to: StyleValue,
}

/// The ways that layout has to measure.
pub fn ways(model: &SourceModel) -> Vec<Way> {
    let moving = model.animations.iter().filter(|a| a.timing.speed.is_some());
    let way = |animation: &crate::source_model::animation::Animation| {
        let mut tracks = animation.tracks.iter();
        let track = tracks.find(|track| track.property == StyleProperty::Transform)?;
        Some(Way {
            animation: animation.id.clone(),
            node: animation.target.clone(),
            from: track.keyframes.first()?.value.clone()?,
            to: track.keyframes.last()?.value.clone()?,
        })
    };
    moving.filter_map(way).collect()
}

impl Way {
    /// The still screens in which the node stands at the start and at the end of its way.
    pub fn ends(&self, model: &SourceModel) -> [SourceModel; 2] {
        [&self.from, &self.to].map(|value| {
            let mut model = model.clone();
            for component in &mut model.components {
                put(
                    &mut component.root,
                    &self.node,
                    StyleProperty::Transform,
                    value,
                );
            }
            model
        })
    }
}

/// Gives the animation the duration of its way, which goes `x` and `y` px from its start. The
/// box is then moved by px from the start: where it stands after some time does not depend on
/// how well the sizes behind its end were measured.
pub fn settle(model: &mut SourceModel, way: &Way, (x, y): (f64, f64)) {
    let mut animations = model.animations.iter_mut();
    let Some(animation) = animations.find(|animation| animation.id == way.animation) else {
        return;
    };
    let Some(speed) = animation.timing.speed.take() else {
        return;
    };
    animation.timing.duration_ms = Some(x.hypot(y) / speed * 1000.0);
    let mut tracks = animation.tracks.iter_mut();
    let track = tracks.find(|track| track.property == StyleProperty::Transform);
    if let Some([first, last]) = track.map(|track| track.keyframes.as_mut_slice())
        && let StyleValue::Transforms { operations } = &way.from
    {
        let from_start = |x, y| StyleValue::Transforms {
            operations: [operations.as_slice(), &[translation(x, y)]].concat(),
        };
        first.value = Some(from_start(0.0, 0.0));
        last.value = Some(from_start(x, y));
    }
}

fn translation(x: f64, y: f64) -> TransformOperation {
    let px = |value| Length {
        value,
        unit: LengthUnit::Px,
    };
    TransformOperation::Translate(TranslateOperation {
        translate: TranslateAxes {
            x: px(x),
            y: px(y),
            z: None,
        },
    })
}

#[cfg(test)]
mod tests;
