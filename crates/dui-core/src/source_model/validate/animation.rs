//! Checks of the `animations` list.

use super::check::Check;
use super::scope::Scope;
use crate::source_model::animation::{
    Animation, AnimationIterations, AnimationTimeline, AnimationTiming, AnimationTrack,
    AnimationTrigger, Easing, GeometryChange, GeometryTransition, PathCurve, PathPoints,
    StepPosition,
};
use crate::source_model::length::{Length, LengthUnit};
use crate::source_model::property::StyleProperty;
use crate::source_model::reader::ReaderFeature;
use crate::source_model::validate::features::scan::FeatureScan;

impl<'a> Check<'a> {
    fn finite(&mut self, pointer: String, value: Option<f64>, non_negative: bool) {
        let Some(value) = value else { return };
        if !value.is_finite() || non_negative && value < 0.0 {
            let kind = if non_negative {
                "must be a finite non-negative number"
            } else {
                "must be a finite number"
            };
            self.error(pointer, kind);
        }
    }

    pub(super) fn animation(&mut self, pointer: &str, animation: &'a Animation) {
        self.non_empty(format!("{pointer}/id"), &animation.id);
        self.location(&format!("{pointer}/location"), &animation.location);
        let scope = self.nodes.get(animation.target.as_str()).map(|node| Scope {
            component: node.component,
            slots: node
                .component
                .slots
                .iter()
                .map(|slot| (slot.id.as_str(), slot))
                .collect(),
            lists: node.lists.clone(),
            bindings: node.bindings.clone(),
        });
        if scope.is_none() {
            self.error(
                format!("{pointer}/target"),
                format!("unknown node {:?}", animation.target),
            );
        }
        if let Some(AnimationTrigger::State { condition }) = &animation.trigger
            && let Some(scope) = &scope
        {
            self.condition(&format!("{pointer}/trigger/condition"), condition, scope);
        }
        self.timeline(pointer, animation);
        self.timing(pointer, &animation.timing);
        self.speed(pointer, animation);
        if let Some(name) = &animation.keyframes {
            self.non_empty(format!("{pointer}/keyframes"), name);
        }
        self.finite(format!("{pointer}/startMs"), animation.start_ms, false);
        let silent = animation.tracks.is_empty() && animation.geometry.is_none();
        if silent && animation.keyframes.is_none() {
            self.error(pointer.to_owned(), "an animation changes nothing");
        }
        if let Some(geometry) = &animation.geometry {
            if let Some(anchor) = geometry.anchor {
                let at = format!("{pointer}/geometry/anchor");
                self.finite(format!("{at}/x"), Some(anchor.x), false);
                self.finite(format!("{at}/y"), Some(anchor.y), false);
            }
            if let Some(scaled) = geometry.scaled {
                let at = format!("{pointer}/geometry/scaled");
                self.finite(format!("{at}/x"), Some(scaled.x), false);
                self.finite(format!("{at}/y"), Some(scaled.y), false);
                if geometry.anchor.is_some() {
                    self.error(at, "content at a scale has no point that is held");
                }
            }
            if let Some(radii) = &geometry.clip_radii {
                self.clip_radii(
                    format!("{pointer}/geometry/clipRadii"),
                    radii,
                    geometry.clip,
                );
            }
            let sized = geometry.changes != GeometryChange::Position;
            for (name, given) in [
                ("scaled", geometry.scaled.is_some()),
                ("keepsPlace", geometry.keeps_place),
                ("keepsContent", geometry.keeps_content),
            ] {
                if given && !sized {
                    self.error(
                        format!("{pointer}/geometry/{name}"),
                        "a box that only moves has one size",
                    );
                }
            }
            for (name, end) in [("from", geometry.from), ("to", geometry.to)] {
                let Some(end) = end else { continue };
                let at = format!("{pointer}/geometry/{name}");
                self.finite(format!("{at}/width"), Some(end.width), true);
                self.finite(format!("{at}/height"), Some(end.height), true);
            }
            if geometry.keeps_content && (geometry.anchor.is_some() || geometry.scaled.is_some()) {
                let at = format!("{pointer}/geometry/keepsContent");
                self.error(
                    at,
                    "an anchor and a scale keep the content at its final size already",
                );
            }
            self.held_box(pointer, geometry);
            self.geometry_path(pointer, geometry);
        }
        self.tracks(pointer, animation);
    }

    fn held_box(&mut self, pointer: &str, geometry: &GeometryTransition) {
        let more = geometry.from.is_some()
            || geometry.to.is_some()
            || geometry.anchor.is_some()
            || geometry.scaled.is_some()
            || geometry.keeps_place
            || geometry.keeps_content
            || geometry.clip
            || geometry.clips_fading
            || geometry.path.is_some()
            || geometry.moves_with.is_some()
            || geometry.clip_within.is_some();
        if geometry.holds && more {
            let at = format!("{pointer}/geometry/holds");
            self.error(at, "a box that is held has no other way to its place");
        }
        if geometry.moves_with.is_some() && geometry.changes == GeometryChange::Size {
            let at = format!("{pointer}/geometry/movesWith");
            self.error(at, "a box that only changes its size moves with its parent");
        }
    }

    fn clip_radii(&mut self, pointer: String, radii: &[Length; 4], clips: bool) {
        let known = radii.iter().all(|radius| {
            matches!(radius.unit, LengthUnit::Px | LengthUnit::Percent)
                && radius.value.is_finite()
                && radius.value >= 0.0
        });
        if !known {
            self.error(pointer, "the radii of a cut are in pixels or percent");
        } else if !clips {
            self.error(pointer, "only a cut has corners");
        }
    }

    fn geometry_path(&mut self, pointer: &str, geometry: &GeometryTransition) {
        let Some(path) = &geometry.path else { return };
        let reason = if geometry.changes == GeometryChange::Size {
            Some("a path needs a box that moves")
        } else {
            match &path.curve {
                PathCurve::QuarterEllipse { .. } | PathCurve::CircleArc => None,
                PathCurve::Stretch => (path.points != PathPoints::Corners)
                    .then_some("a box that stretches moves by its sides, not by points"),
                PathCurve::LimitedArc {
                    min_across,
                    min_down,
                    max,
                } => (![min_across, min_down, max]
                    .iter()
                    .all(|angle| (0.0..=90.0).contains(*angle)))
                .then_some("an arc has at most 90 degrees"),
                PathCurve::Pattern { segments } => {
                    let finite = segments.iter().flatten().all(|value| value.is_finite());
                    let ends = segments.last().is_some_and(|end| end[4..] == [1.0, 0.0]);
                    (!finite || !ends).then_some("a pattern runs from (0, 0) to (1, 0)")
                }
            }
        };
        if let Some(reason) = reason {
            self.error(format!("{pointer}/geometry/path"), reason);
        }
    }

    fn speed(&mut self, pointer: &str, animation: &Animation) {
        let timing = &animation.timing;
        let Some(speed) = timing.speed else { return };
        let moves = |track: &AnimationTrack| {
            track.property == StyleProperty::Transform
                && [track.keyframes.first(), track.keyframes.last()]
                    .into_iter()
                    .all(|end| end.is_some_and(|end| end.value.is_some()))
        };
        let reason = if !(speed.is_finite() && speed > 0.0) {
            "must be a finite positive number"
        } else if timing.duration_ms.is_some() {
            "a duration and a speed say the same thing twice"
        } else if !animation.tracks.iter().any(moves) {
            "a speed needs a transform with both ends of the way"
        } else {
            return;
        };
        self.error(format!("{pointer}/timing/speed"), reason);
    }

    fn timing(&mut self, pointer: &str, timing: &AnimationTiming) {
        let at = |name: &str| format!("{pointer}/timing/{name}");
        self.finite(at("delayMs"), timing.delay_ms, false);
        self.finite(at("endDelayMs"), timing.end_delay_ms, false);
        self.finite(at("durationMs"), timing.duration_ms, true);
        self.finite(at("iterationStart"), timing.iteration_start, true);
        self.finite(at("playbackRate"), timing.playback_rate, true);
        if let Some(AnimationIterations::Count(count)) = timing.iterations {
            self.finite(at("iterations"), Some(count), true);
        }
        if let Some(easing) = &timing.easing {
            self.easing(&at("easing"), easing);
        }
        if let Some(easing) = &timing.reverse_easing {
            self.easing(&at("reverseEasing"), easing);
        }
    }

    fn tracks(&mut self, pointer: &str, animation: &'a Animation) {
        let declares_only = matches!(animation.trigger, Some(AnimationTrigger::Change));
        for (index, track) in animation.tracks.iter().enumerate() {
            let at = format!("{pointer}/tracks/{index}");
            if track.part.is_some() && track.property != StyleProperty::Transform {
                self.error(format!("{at}/part"), "only a transform has parts");
            }
            if track.base.is_some() && track.part.is_none() {
                self.error(format!("{at}/base"), "only a transform part has a base");
            }
            if track.keyframes.is_empty() && track.part.is_none() && !declares_only {
                self.error(format!("{at}/keyframes"), "a track needs a keyframe");
            }
            if let Some(base) = &track.base {
                self.motion_style_value(&format!("{at}/base"), track.property, base);
            }
            let mut last = 0.0;
            for (index, keyframe) in track.keyframes.iter().enumerate() {
                let at = format!("{at}/keyframes/{index}");
                if !(last..=1.0).contains(&keyframe.offset) {
                    self.error(
                        format!("{at}/offset"),
                        "offsets lie in [0, 1] in ascending order",
                    );
                } else {
                    last = keyframe.offset;
                }
                if let Some(value) = &keyframe.value {
                    self.motion_style_value(&format!("{at}/value"), track.property, value);
                }
                if let Some(easing) = &keyframe.easing {
                    self.easing(&format!("{at}/easing"), easing);
                }
            }
        }
    }

    fn timeline(&mut self, pointer: &str, animation: &'a Animation) {
        let (node, range) = match &animation.timeline {
            None => return,
            Some(AnimationTimeline::Scroll { source, range, .. }) => (source, range),
            Some(AnimationTimeline::View { subject, range, .. }) => (subject, range),
        };
        if let Some(node) = node
            && !self.nodes.contains_key(node.as_str())
        {
            self.error(
                format!("{pointer}/timeline"),
                format!("unknown node {node:?}"),
            );
        }
        if let Some(range) = range
            && !(range.start.is_finite() && range.end.is_finite() && range.start <= range.end)
        {
            self.error(
                format!("{pointer}/timeline/range"),
                "a range is finite and ascending",
            );
        }
    }

    fn easing(&mut self, pointer: &str, easing: &Easing) {
        let problem = match easing {
            Easing::Linear | Easing::HalfCosine | Easing::CircularArc => None,
            Easing::CubicBezier {
                points: [x1, y1, x2, y2],
            } => {
                let input = 0.0..=1.0;
                (!(input.contains(x1) && input.contains(x2) && y1.is_finite() && y2.is_finite()))
                    .then_some("control points are finite and their inputs lie in [0, 1]")
            }
            Easing::Steps { count, position } => {
                let least = if *position == StepPosition::JumpNone {
                    2
                } else {
                    1
                };
                (*count < least).then_some("too few steps")
            }
            Easing::Points { points } => (points.is_empty()
                || points
                    .iter()
                    .any(|p| !p.input.is_finite() || !p.output.is_finite())
                || points.windows(2).any(|pair| pair[1].input < pair[0].input))
            .then_some("points are finite, in ascending order of input, and at least one"),
            Easing::Spring {
                mass,
                stiffness,
                damping,
                velocity,
                step_ms,
            } => (!(mass.is_finite() && *mass > 0.0)
                || !(stiffness.is_finite() && *stiffness > 0.0)
                || !(damping.is_finite() && *damping >= 0.0)
                || !velocity.unwrap_or_default().is_finite()
                || step_ms.is_some_and(|step| !(step.is_finite() && step > 0.0)))
            .then_some(
                "a spring has positive mass, stiffness and step and a damping of at least 0",
            ),
            Easing::Decay { rate }
            | Easing::Power { exponent: rate }
            | Easing::Elastic { period: rate } => {
                (!(rate.is_finite() && *rate > 0.0)).then_some("must be a finite positive number")
            }
            Easing::Cycle { count } => (!count.is_finite()).then_some("must be a finite number"),
            Easing::BezierPath { segments } => {
                let mut start = 0.0;
                let ordered = segments.iter().all(|[x1, y1, x2, y2, x, y]| {
                    let inside = start..=*x;
                    let good = inside.contains(x1)
                        && inside.contains(x2)
                        && [y1, y2, y].iter().all(|v| v.is_finite());
                    start = *x;
                    good
                });
                (!ordered
                    || segments
                        .last()
                        .is_none_or(|end| end[4] != 1.0 || end[5] != 1.0))
                .then_some("the curves run from (0, 0) to (1, 1) with ascending inputs")
            }
            Easing::Flipped { easing } => {
                self.easing(&format!("{pointer}/easing"), easing);
                None
            }
            Easing::Interval { start, end, easing } => {
                self.easing(&format!("{pointer}/easing"), easing);
                (!(0.0..=1.0).contains(start) || !(*start..=1.0).contains(end))
                    .then_some("an interval lies in [0, 1]")
            }
            Easing::Split { at, first, second } => {
                self.easing(&format!("{pointer}/first"), first);
                self.easing(&format!("{pointer}/second"), second);
                (!(0.0..=1.0).contains(at)).then_some("the split lies in [0, 1]")
            }
            Easing::Sawtooth { count } => (*count == 0).then_some("must be at least 1"),
        };
        if let Some(problem) = problem {
            self.error(pointer.to_owned(), problem);
        }
    }
}

impl FeatureScan {
    pub(super) fn animation(&mut self, pointer: &str, animation: &Animation) {
        self.mark(ReaderFeature::Animation, pointer);
        if let Some(AnimationTrigger::State { condition }) = &animation.trigger {
            self.condition(&format!("{pointer}/trigger/condition"), condition);
        }
        for (index, track) in animation.tracks.iter().enumerate() {
            let at = format!("{pointer}/tracks/{index}");
            self.property(track.property, &format!("{at}/property"));
            if let Some(base) = &track.base {
                self.property_value(track.property, &format!("{at}/base"), base);
            }
            for (index, keyframe) in track.keyframes.iter().enumerate() {
                if let Some(value) = &keyframe.value {
                    let at = format!("{at}/keyframes/{index}/value");
                    self.property_value(track.property, &at, value);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::source_model::SourceModel;
    use serde_json::{Value, json};

    /// The pointers of the errors of a screen with one animation.
    fn errors(animation: Value) -> Vec<String> {
        let location = json!({ "file": "a.css", "line": 1, "column": 1, "start": 0, "end": 1 });
        let mut item = json!({
            "id": "a", "target": "box", "timing": { "durationMs": 100 }, "location": location,
            "tracks": [{ "property": "opacity", "keyframes": [{ "offset": 0 }] }]
        });
        let fields = item.as_object_mut().expect("an object");
        fields.extend(animation.as_object().expect("an object").clone());
        let model: SourceModel = serde_json::from_value(json!({
            "schemaVersion": 1, "extractor": { "name": "test", "version": "1" },
            "files": [{ "path": "a.css", "language": "css", "sha256": "0".repeat(64) }],
            "components": [{ "id": "c", "name": "C", "location": location, "root": {
                "kind": "element", "id": "box", "tag": "div", "children": [], "location": location
            } }],
            "animations": [item]
        }))
        .expect("the shape of a model");
        let errors = crate::source_model::validate(&model)
            .err()
            .unwrap_or_default();
        let pointers = errors.into_iter().map(|error| error.pointer);
        pointers
            .map(|pointer| pointer.replace("/animations/0", ""))
            .collect()
    }

    #[test]
    fn an_animation_has_a_target_and_an_effect() {
        assert_eq!(errors(json!({})), [""; 0]);
        assert_eq!(errors(json!({ "target": "gone" })), ["/target"]);
        assert_eq!(errors(json!({ "tracks": [] })), [""]);
        let named = json!({ "tracks": [], "keyframes": "k", "startMs": 20 });
        assert_eq!(errors(named), [""; 0]);
    }

    #[test]
    fn keyframes_ascend_and_take_values_of_their_property() {
        let track = |keyframes: Value| json!({ "tracks": [{ "property": "opacity", "keyframes": keyframes }] });
        let descending = json!([{ "offset": 0.5 }, { "offset": 0.2 }]);
        assert_eq!(errors(track(descending)), ["/tracks/0/keyframes/1/offset"]);
        let color = json!([{ "offset": 0, "value": { "kind": "color", "value": "#ff0000" } }]);
        assert_eq!(errors(track(color)), ["/tracks/0/keyframes/0/value"]);
        assert_eq!(errors(track(json!([]))), ["/tracks/0/keyframes"]);
        let mut change = track(json!([]));
        change["trigger"] = json!({ "kind": "change" });
        assert_eq!(errors(change), [""; 0], "the two states give the values");
        let part = json!({ "tracks": [{ "property": "opacity", "part": "scale" }] });
        assert_eq!(errors(part), ["/tracks/0/part"]);
    }

    #[test]
    fn curves_and_times_are_possible_ones() {
        let easing = |easing: Value| json!({ "timing": { "durationMs": 1, "easing": easing } });
        let spring = json!({ "kind": "spring", "mass": 0, "stiffness": 1, "damping": 1 });
        assert_eq!(errors(easing(spring)), ["/timing/easing"]);
        let bezier = json!({ "kind": "cubicBezier", "points": [2, 0, 1, 1] });
        let flipped = json!({ "kind": "flipped", "easing": bezier });
        assert_eq!(errors(easing(flipped)), ["/timing/easing/easing"]);
        let steps = json!({ "kind": "steps", "count": 1, "position": "jumpNone" });
        assert_eq!(errors(easing(steps)), ["/timing/easing"]);
        assert_eq!(
            errors(json!({ "timing": { "durationMs": -1 } })),
            ["/timing/durationMs"]
        );
    }
}
