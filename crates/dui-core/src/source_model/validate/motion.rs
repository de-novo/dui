//! Checks motions.

use super::accepts::{accepts, accepts_refinement};
use super::check::Check;
use super::scope::Scope;
use crate::source_model::motion::{Motion, MotionEasing, MotionTrigger, ReducedMotion};
use crate::source_model::property::StyleProperty;
use crate::source_model::value::StyleValue;

impl<'a> Check<'a> {
    pub(super) fn motion_style_value(
        &mut self,
        pointer: &str,
        property: StyleProperty,
        value: &StyleValue,
    ) {
        self.style_value(pointer, value);
        let checked = match value {
            StyleValue::Token { token, resolved } => {
                if !self.tokens.contains_key(token.as_str()) {
                    self.error(
                        format!("{pointer}/token"),
                        format!("unknown token {token:?}"),
                    );
                }
                resolved
                    .as_deref()
                    .map(|resolved| (format!("{pointer}/resolved"), resolved))
            }
            other @ (StyleValue::Length { .. }
            | StyleValue::Clamp { .. }
            | StyleValue::LengthExpression { .. }
            | StyleValue::TextShadows { .. }
            | StyleValue::BorderSpacing { .. }
            | StyleValue::Color { .. }
            | StyleValue::Number { .. }
            | StyleValue::Keyword { .. }
            | StyleValue::Tracks { .. }
            | StyleValue::GridAreas { .. }
            | StyleValue::GridLine { .. }
            | StyleValue::Transforms { .. }
            | StyleValue::FillLayers { .. }
            | StyleValue::Filters { .. }
            | StyleValue::Image { .. }
            | StyleValue::ClipShape { .. }
            | StyleValue::ScrollbarColor { .. }
            | StyleValue::FontFeatures { .. }
            | StyleValue::FontVariationAxes { .. }
            | StyleValue::DashPattern { .. }
            | StyleValue::NineSlice { .. }
            | StyleValue::ImageSlice { .. }
            | StyleValue::Reflection { .. }
            | StyleValue::Position { .. }
            | StyleValue::Unresolved { .. }) => Some((pointer.to_owned(), other)),
        };
        if let Some((pointer, value)) = checked
            && !accepts(property, value)
        {
            self.error(pointer, format!("not a value for {:?}", property));
        }
        if let StyleValue::Unresolved {
            refinement: Some(refinement),
            ..
        } = value
            && !accepts_refinement(property, refinement)
        {
            self.error(
                format!("{pointer}/refinement"),
                format!("not a value for {:?}", property),
            );
        }
    }

    pub(super) fn motion(&mut self, pointer: &str, motion: &'a Motion) {
        self.non_empty(format!("{pointer}/id"), &motion.id);
        self.location(&format!("{pointer}/location"), &motion.location);
        let scope = self.nodes.get(motion.target.as_str()).map(|node| Scope {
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
                format!("unknown node {:?}", motion.target),
            );
        }
        self.motion_style_value(&format!("{pointer}/from"), motion.property, &motion.from);
        self.motion_style_value(&format!("{pointer}/to"), motion.property, &motion.to);
        if !motion.duration_ms.is_finite() || motion.duration_ms < 0.0 {
            self.error(
                format!("{pointer}/durationMs"),
                "must be a finite non-negative number",
            );
        }
        if let Some(delay) = motion.delay_ms
            && !delay.is_finite()
        {
            self.error(format!("{pointer}/delayMs"), "must be a finite number");
        }
        if let Some(iterations) = motion.iterations
            && (!iterations.is_finite() || iterations <= 0.0)
        {
            self.error(
                format!("{pointer}/iterations"),
                "must be a finite positive number",
            );
        }
        if let MotionEasing::CubicBezier { points } = &motion.easing {
            for (index, point) in points.iter().enumerate() {
                if !point.is_finite() {
                    self.error(
                        format!("{pointer}/easing/points/{index}"),
                        "must be a finite number",
                    );
                }
            }
        }
        if let Some(reduced) = &motion.reduced_motion {
            match reduced {
                ReducedMotion::None => {}
                ReducedMotion::Replacement { value } => self.motion_style_value(
                    &format!("{pointer}/reducedMotion/value"),
                    motion.property,
                    value,
                ),
            }
        }
        if let MotionTrigger::State { condition } = &motion.trigger
            && let Some(scope) = scope
        {
            self.condition(&format!("{pointer}/trigger/condition"), condition, &scope);
        }
    }
}
