//! The changes of the laid-out box of one node.

use super::{Frame, Stage, Write, source};
use crate::motion::moment::{BoxChange, LaidOutBox};
use crate::motion::placement::Placement;
use crate::motion::running::Running;
use crate::motion::{defaults, geometry, held};
use crate::source_model::animation::{Animation, GeometryChange, GeometryTransition};
use crate::source_model::{StyleDeclaration, StyleProperty, StyleValue};

type Styles = Vec<(StyleProperty, StyleValue)>;

impl<'a> Frame<'a> {
    /// Applies the changes of the laid-out box and returns where the node is drawn.
    pub(super) fn reshape(
        &mut self,
        node: &str,
        running: &[&'a Running],
        styles: &[&[StyleDeclaration]],
        parent: Placement,
        writes: &mut Vec<Write>,
    ) -> Placement {
        // The transforms of the ancestors do not reach a node that is painted over the screen.
        let raised = writes.iter().any(|write| {
            write.property == StyleProperty::TopLayer
                && matches!(&write.value, Some(StyleValue::Keyword { value }) if value != "none")
        });
        let parent = if raised { Placement::default() } else { parent };
        let own = styles.last().copied().unwrap_or_default();
        let value = |property| defaults::value(property, styles);
        let put = |writes: &mut Vec<Write>, property, value, animation: &Animation| {
            writes.retain(|write| write.property != property);
            writes.push(Write {
                property,
                value: Some(value),
                from: source(own, property, animation, node),
            });
        };
        let mut place = parent;
        let mut turning = None;
        for running in running.iter().copied() {
            let animation = &running.animation;
            let Some(transition) = &animation.geometry else {
                continue;
            };
            let changed = self.change(node, transition).and_then(|change| {
                let laid = match self.stage {
                    Stage::Draft(_) => None,
                    Stage::Drawn(places) => places.get(node),
                };
                let progress = running.progress.value;
                let sized = self.size(node, transition, running, &change, &value)?;
                let origin = geometry::origin(transition, &change, laid, progress, value)?;
                let drawn = geometry::placement(transition, &change, laid, progress);
                Ok((sized, origin, drawn))
            });
            let (sized, origin, drawn) = match changed {
                Ok(changed) => changed,
                Err(reason) => {
                    self.note(animation, None, reason);
                    continue;
                }
            };
            place = match transition.changes {
                GeometryChange::Size => drawn.carried(place),
                GeometryChange::Position | GeometryChange::Both => drawn,
            };
            turning = Some((origin, animation));
            for (property, value) in sized {
                put(writes, property, value, animation);
            }
        }
        let moved = place.within(parent);
        if let Some((origin, animation)) = turning
            && moved != Placement::default()
        {
            let transform = StyleProperty::Transform;
            let under = (writes.iter().find(|write| write.property == transform))
                .and_then(|write| write.value.clone())
                .or_else(|| value(transform));
            if let Some(under) = under {
                put(writes, transform, moved.over(under, origin), animation);
            }
        }
        place
    }

    /// The box in the two states, the first one seen from the node that takes it along.
    fn change(
        &self,
        node: &str,
        transition: &GeometryTransition,
    ) -> Result<BoxChange, &'static str> {
        const UNKNOWN: &str = "the boxes of its two states are not given";
        let boxes = &self.moment.boxes;
        let change = *boxes.get(node).ok_or(UNKNOWN)?;
        let Some(frame) = &transition.moves_with else {
            return Ok(change);
        };
        let frame = boxes.get(frame).ok_or(UNKNOWN)?;
        let from = LaidOutBox {
            x: change.from.x + frame.to.x - frame.from.x,
            y: change.from.y + frame.to.y - frame.from.y,
            ..change.from
        };
        Ok(BoxChange { from, ..change })
    }

    fn size(
        &self,
        node: &str,
        transition: &GeometryTransition,
        running: &Running,
        change: &BoxChange,
        own: &impl Fn(StyleProperty) -> Option<StyleValue>,
    ) -> Result<Styles, &'static str> {
        if !transition.holds {
            return geometry::size(transition, change, &running.progress, own);
        }
        match (transition.changes, self.stage) {
            (GeometryChange::Position, _) => Ok(Vec::new()),
            (_, Stage::Draft(taken)) => Ok(held::draft_size(change, taken.get(node), own)),
            (_, Stage::Drawn(places)) => held::size(change, places.get(node), own),
        }
    }
}
