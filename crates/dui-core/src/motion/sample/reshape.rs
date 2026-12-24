//! The changes of the laid-out box of one node.

use super::{Around, Frame, Stage, Write, source};
use crate::motion::cut::Cutting;
use crate::motion::moment::{BoxChange, LaidOutBox};
use crate::motion::placement::Placement;
use crate::motion::running::Running;
use crate::motion::{defaults, geometry, held};
use crate::source_model::animation::{Animation, GeometryChange, GeometryTransition};
use crate::source_model::{StyleDeclaration, StyleProperty, StyleValue};

type Styles = Vec<(StyleProperty, StyleValue)>;

/// One change of the box, worked out for this moment.
struct Shaped {
    sized: Styles,
    /// The box in the layout of this moment, and the point its transforms turn around.
    local: LaidOutBox,
    origin: (f64, f64),
    drawn: Placement,
    cutting: Option<Result<Cutting, &'static str>>,
}

impl<'a> Frame<'a> {
    /// Applies the changes of the laid-out box and returns where the node is drawn.
    pub(super) fn reshape(
        &mut self,
        node: &str,
        running: &[&'a Running],
        styles: &[&[StyleDeclaration]],
        around: Around,
        writes: &mut Vec<Write>,
    ) -> Placement {
        // The transforms of the ancestors below the scope do not reach a node painted over it.
        let raised = writes.iter().any(|write| {
            write.property == StyleProperty::TopLayer
                && matches!(&write.value, Some(StyleValue::Keyword { value }) if value != "none")
        });
        let parent = if raised { around.scope } else { around.parent };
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
            let fades = matches!(
                present(writes, StyleProperty::Opacity, &value),
                Some(StyleValue::Number { value }) if value < 1.0
            );
            let shaped = match self.shaped(node, (transition, fades), running, &value) {
                Ok(shaped) => shaped,
                Err(reason) => {
                    self.note(animation, None, reason);
                    continue;
                }
            };
            place = match transition.changes {
                GeometryChange::Size => shaped.drawn.carried(place),
                GeometryChange::Position | GeometryChange::Both => shaped.drawn,
            };
            for (property, value) in shaped.sized {
                put(writes, property, value, animation);
            }
            if let Some(cutting) = shaped.cutting {
                self.cuts.insert(node.to_owned(), cutting);
            }
            if let Some(outer) = &transition.clip_within {
                match self.cut_by(outer, &shaped.local, place, writes, &value) {
                    Ok(Some(clip)) => put(writes, StyleProperty::ClipShape, clip, animation),
                    Ok(None) => {}
                    Err(reason) => self.note(animation, None, reason),
                }
            }
            turning = Some((shaped.origin, animation));
        }
        let moved = place.within(parent);
        if let Some((origin, animation)) = turning
            && moved != Placement::default()
        {
            let transform = StyleProperty::Transform;
            if let Some(under) = present(writes, transform, &value) {
                put(writes, transform, moved.over(under, origin), animation);
            }
        }
        place
    }

    fn shaped(
        &self,
        node: &str,
        (transition, fades): (&GeometryTransition, bool),
        running: &Running,
        own: &impl Fn(StyleProperty) -> Option<StyleValue>,
    ) -> Result<Shaped, &'static str> {
        let change = self.change(node, transition)?;
        let laid = match self.stage {
            Stage::Draft => None,
            Stage::Drawn(places) => places.get(node),
        };
        let progress = running.progress.value;
        let local = geometry::local(transition, &change, laid, &running.progress);
        let window = geometry::window(transition, &change, laid, &running.progress).transpose();
        Ok(Shaped {
            sized: self.size(node, (transition, fades), running, &change, own)?,
            local,
            origin: geometry::origin(&local, own)?,
            drawn: geometry::placement(transition, &change, laid, progress),
            cutting: window.map(|at| {
                let radii = transition.clip_radii.clone();
                at.map(|at| Cutting { at, radii })
            }),
        })
    }

    /// The clips of a node drawn at `place`, with the cut that the moving node `outer` makes.
    /// `None` when that one cuts nothing.
    fn cut_by(
        &self,
        outer: &str,
        local: &LaidOutBox,
        place: Placement,
        writes: &[Write],
        own: &impl Fn(StyleProperty) -> Option<StyleValue>,
    ) -> Result<Option<StyleValue>, &'static str> {
        let Some(cutting) = self.cuts.get(outer) else {
            return Ok(None);
        };
        let Some(cut) = cutting.as_ref().map_err(|reason| *reason)?.of(local, place) else {
            return Ok(None);
        };
        let transform = present(writes, StyleProperty::Transform, own);
        if transform.is_some_and(
            |own| matches!(own, StyleValue::Transforms { operations } if !operations.is_empty()),
        ) {
            return Err("a node with a transform of its own is cut by the box of another one");
        }
        let mut clips = match present(writes, StyleProperty::ClipShape, own) {
            Some(StyleValue::ClipShape { clips }) => clips,
            _ => Vec::new(),
        };
        clips.push(cut);
        Ok(Some(StyleValue::ClipShape { clips }))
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
        (transition, fades): (&GeometryTransition, bool),
        running: &Running,
        change: &BoxChange,
        own: &impl Fn(StyleProperty) -> Option<StyleValue>,
    ) -> Result<Styles, &'static str> {
        if !transition.holds {
            return geometry::size(transition, change, &running.progress, fades, own);
        }
        match (transition.changes, self.stage) {
            (GeometryChange::Position, _) => Ok(Vec::new()),
            (_, Stage::Draft) => Ok(held::draft_size(change, own)),
            (_, Stage::Drawn(places)) => held::size(change, places.get(node), own),
        }
    }
}

/// The value that a property has so far: the written one, or that of the node itself.
fn present(
    writes: &[Write],
    property: StyleProperty,
    own: &impl Fn(StyleProperty) -> Option<StyleValue>,
) -> Option<StyleValue> {
    (writes.iter().find(|write| write.property == property))
        .and_then(|write| write.value.clone())
        .or_else(|| own(property))
}
