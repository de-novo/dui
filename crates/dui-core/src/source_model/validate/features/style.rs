//! Features needed by style declarations and values.

use super::scan::{FeatureScan, added_keyword};
use crate::source_model::property::StyleProperty;
use crate::source_model::reader::ReaderFeature;
use crate::source_model::transform::TransformOperation;
use crate::source_model::tree::{Condition, StyleDeclaration};
use crate::source_model::value::{GridTrack, StyleValue};

impl FeatureScan {
    pub(in crate::source_model::validate) fn property(
        &mut self,
        property: StyleProperty,
        pointer: &str,
    ) {
        use StyleProperty as P;
        if property.simple().is_some()
            || matches!(
                property,
                P::OverflowY
                    | P::WritingDirection
                    | P::BoxSizing
                    | P::GridTemplateColumns
                    | P::GridTemplateRows
                    | P::GridTemplateAreas
                    | P::GridAutoFlow
                    | P::GridAutoColumns
                    | P::GridAutoRows
                    | P::GridColumnStart
                    | P::GridColumnEnd
                    | P::GridColumnSpan
                    | P::GridRowStart
                    | P::GridRowEnd
                    | P::GridRowSpan
                    | P::Transform
                    | P::TransformOriginX
                    | P::TransformOriginY
                    | P::Isolation
                    | P::FontOpticalSize
                    | P::LineSpacing
                    | P::ColorScheme
                    | P::JustifyItems
                    | P::JustifySelf
                    | P::AlignSelf
                    | P::BackgroundClip
                    | P::WordBreak
                    | P::AlignContent
                    | P::Float
                    | P::Clear
                    | P::ContainerType
                    | P::MaxLines
                    | P::BlockEllipsis
                    | P::TextIndent
                    | P::TextShadow
                    | P::LineBreakStrategy
                    | P::FieldSizing
                    | P::Zoom
                    | P::ClipShape
                    | P::ScrollbarWidth
                    | P::ScrollbarColor
                    | P::ScrollbarGutter
                    | P::FillPaint
                    | P::FillOpacity
                    | P::StrokePaint
                    | P::StrokeWidth
                    | P::StrokeLineCap
                    | P::StrokeLineJoin
                    | P::StrokeMiterlimit
                    | P::StrokeDashArray
                    | P::StrokeDashOffset
                    | P::StrokeOpacity
                    | P::TableLayout
                    | P::BorderSpacing
                    | P::ReplacedContentFit
                    | P::ReplacedContentPosition
                    | P::OutlineColor
                    | P::OutlineStyle
                    | P::OutlineWidth
                    | P::OutlineOffset
                    | P::BorderImage
                    | P::MaskBorder
                    | P::Reflection
                    | P::OffsetPath
                    | P::WrapShape
                    | P::ImageCrop
                    | P::ImageSlice
                    | P::ForegroundLayers
                    | P::BoxShape
            )
        {
            self.mark(ReaderFeature::StyleProperty(property), pointer);
        }
    }

    pub(super) fn length(&mut self, pointer: &str, length: &crate::source_model::Length) {
        if length.unit == crate::source_model::LengthUnit::Sp {
            self.mark(ReaderFeature::SpLength, pointer);
        }
        if matches!(
            length.unit,
            crate::source_model::LengthUnit::Ch
                | crate::source_model::LengthUnit::Ex
                | crate::source_model::LengthUnit::Cap
                | crate::source_model::LengthUnit::Ic
                | crate::source_model::LengthUnit::Lh
                | crate::source_model::LengthUnit::Rlh
                | crate::source_model::LengthUnit::Rex
                | crate::source_model::LengthUnit::Rch
                | crate::source_model::LengthUnit::Rcap
                | crate::source_model::LengthUnit::Ric
        ) {
            self.mark(ReaderFeature::FontRelativeLength, pointer);
        }
        if matches!(
            length.unit,
            crate::source_model::LengthUnit::Cqw
                | crate::source_model::LengthUnit::Cqh
                | crate::source_model::LengthUnit::Cqi
                | crate::source_model::LengthUnit::Cqb
                | crate::source_model::LengthUnit::Cqmin
                | crate::source_model::LengthUnit::Cqmax
        ) {
            self.mark(ReaderFeature::ContainerQueryLength, pointer);
        }
    }

    pub(in crate::source_model::validate) fn property_value(
        &mut self,
        property: StyleProperty,
        pointer: &str,
        value: &StyleValue,
    ) {
        if let Some(feature) = added_keyword(property, value) {
            self.mark(feature, pointer);
        }
        self.style_value(pointer, value);
    }

    pub(in crate::source_model::validate) fn declaration(
        &mut self,
        pointer: &str,
        declaration: &StyleDeclaration,
    ) {
        if declaration.font_size_evidence.is_some() {
            self.mark(
                ReaderFeature::FontSizeEvidence,
                &format!("{pointer}/fontSizeEvidence"),
            );
        }
        if declaration.cascade.is_some() {
            self.mark(
                ReaderFeature::BuiltCssCascade,
                &format!("{pointer}/cascade"),
            );
        }
        self.property(declaration.property, &format!("{pointer}/property"));
        self.property_value(
            declaration.property,
            &format!("{pointer}/value"),
            &declaration.value,
        );
        if let Some(condition) = &declaration.when {
            self.condition(&format!("{pointer}/when"), condition);
        }
    }

    pub(in crate::source_model::validate) fn length_expression(
        &mut self,
        pointer: &str,
        expression: &crate::source_model::LengthExpressionNode,
    ) {
        use crate::source_model::LengthExpressionNode as Node;
        match expression {
            Node::Dimension { value, unit } => {
                self.length(
                    pointer,
                    &crate::source_model::Length {
                        value: *value,
                        unit: *unit,
                    },
                );
            }
            Node::Number { .. } => {}
            Node::Sum { terms } => {
                for (index, term) in terms.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/terms/{index}"), term);
                }
            }
            Node::Negate { value } | Node::Invert { value } => {
                self.length_expression(&format!("{pointer}/value"), value);
            }
            Node::Product { factors } => {
                for (index, factor) in factors.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/factors/{index}"), factor);
                }
            }
            Node::Min { values } | Node::Max { values } => {
                for (index, value) in values.iter().enumerate() {
                    self.length_expression(&format!("{pointer}/values/{index}"), value);
                }
            }
            Node::Clamp {
                min,
                preferred,
                max,
            } => {
                self.length_expression(&format!("{pointer}/min"), min);
                self.length_expression(&format!("{pointer}/preferred"), preferred);
                self.length_expression(&format!("{pointer}/max"), max);
            }
            Node::Anchor { fallback, .. } => {
                self.mark(ReaderFeature::AnchorFunction, pointer);
                if let Some(fallback) = fallback {
                    self.length_expression(&format!("{pointer}/fallback"), fallback);
                }
            }
        }
    }

    pub(in crate::source_model::validate) fn style_value(
        &mut self,
        pointer: &str,
        value: &StyleValue,
    ) {
        match value {
            StyleValue::Length { value, unit } => {
                self.length(
                    pointer,
                    &crate::source_model::Length {
                        value: *value,
                        unit: *unit,
                    },
                );
            }
            StyleValue::Clamp {
                min,
                preferred,
                max,
            } => {
                self.length(&format!("{pointer}/min"), min);
                self.length(&format!("{pointer}/preferred"), preferred);
                self.length(&format!("{pointer}/max"), max);
            }
            StyleValue::LengthExpression { expression } => {
                self.mark(ReaderFeature::LengthExpressionValue, pointer);
                self.length_expression(&format!("{pointer}/expression"), expression);
            }
            StyleValue::BorderSpacing {
                horizontal,
                vertical,
            } => {
                self.length_expression(&format!("{pointer}/horizontal"), horizontal);
                self.length_expression(&format!("{pointer}/vertical"), vertical);
            }
            StyleValue::TextShadows { layers } => {
                for (index, layer) in layers.iter().enumerate() {
                    for (key, length) in [("x", &layer.x), ("y", &layer.y), ("blur", &layer.blur)] {
                        self.length(&format!("{pointer}/layers/{index}/{key}"), length);
                    }
                }
            }
            StyleValue::Color { .. } | StyleValue::Number { .. } | StyleValue::Keyword { .. } => {}
            StyleValue::Tracks { tracks } => {
                self.mark(ReaderFeature::TracksValue, pointer);
                for (index, track) in tracks.iter().enumerate() {
                    self.grid_track(&format!("{pointer}/tracks/{index}"), track);
                }
            }
            StyleValue::GridAreas { .. } => {
                self.mark(ReaderFeature::GridAreasValue, pointer);
            }
            StyleValue::GridLine { .. } => {
                self.mark(ReaderFeature::GridLineValue, pointer);
            }
            StyleValue::Transforms { operations } => {
                self.mark(ReaderFeature::TransformsValue, pointer);
                for (index, operation) in operations.iter().enumerate() {
                    self.transform_operation(&format!("{pointer}/operations/{index}"), operation);
                }
            }
            StyleValue::FillLayers { .. } => {}
            StyleValue::Filters { .. } => {}
            StyleValue::Image { .. } => {}
            StyleValue::ScrollbarColor { .. } => {}
            StyleValue::ClipShape { clips } => {
                for (index, clip) in clips.iter().enumerate() {
                    self.clip_shape_clip(&format!("{pointer}/clips/{index}"), clip);
                }
            }
            StyleValue::FontFeatures { .. } | StyleValue::FontVariationAxes { .. } => {}
            StyleValue::DashPattern { dashes } => {
                for (index, dash) in dashes.iter().enumerate() {
                    self.length(&format!("{pointer}/dashes/{index}"), dash);
                }
            }
            StyleValue::Reflection { offset, mask, .. } => {
                self.length(&format!("{pointer}/offset"), offset);
                if let Some(mask) = mask {
                    self.style_value(&format!("{pointer}/mask"), mask);
                }
            }
            StyleValue::NineSlice { width, outset, .. } => {
                for (name, edges) in [("width", width), ("outset", outset)] {
                    for (side, amount) in
                        ["top", "right", "bottom", "left"].iter().zip(edges.iter())
                    {
                        if let crate::source_model::NineSliceAmount::Length(length) = amount {
                            self.length(&format!("{pointer}/{name}/{side}"), length);
                        }
                    }
                }
            }
            // A slice is a number or a percentage, which needs no reader feature.
            StyleValue::ImageSlice { .. } => {}
            StyleValue::Position { x, y } => {
                for (axis, value) in [("x", x), ("y", y)] {
                    if let Some(offset) = &value.offset {
                        self.length(&format!("{pointer}/{axis}/offset"), offset);
                    }
                }
            }
            StyleValue::Token { resolved, .. } => {
                if let Some(resolved) = resolved {
                    self.style_value(&format!("{pointer}/resolved"), resolved);
                }
            }
            StyleValue::Unresolved { refinement, .. } => {
                if let Some(refinement) = refinement {
                    self.style_value(&format!("{pointer}/refinement"), refinement);
                }
            }
        }
    }

    pub(in crate::source_model::validate) fn clip_shape_clip(
        &mut self,
        pointer: &str,
        clip: &crate::source_model::ClipShapeClip,
    ) {
        let scan_corners =
            |scan: &mut Self, pointer: &str, corners: &crate::source_model::ClipShapeCorners| {
                for corner in [
                    &corners.top_left,
                    &corners.top_right,
                    &corners.bottom_right,
                    &corners.bottom_left,
                ] {
                    scan.length(pointer, &corner.x);
                    scan.length(pointer, &corner.y);
                }
            };
        let scan_center = |scan: &mut Self, center: &crate::source_model::ClipShapeCenter| {
            for axis in [&center.x, &center.y] {
                if let Some(offset) = &axis.offset {
                    scan.length(pointer, offset);
                }
            }
        };
        let scan_radius = |scan: &mut Self, radius: &crate::source_model::ClipShapeRadius| {
            if let crate::source_model::ClipShapeRadius::Length(length) = radius {
                scan.length(pointer, length);
            }
        };
        match &clip.shape {
            crate::source_model::ClipShape::Inset(inset) => {
                for length in [
                    &inset.inset.top,
                    &inset.inset.right,
                    &inset.inset.bottom,
                    &inset.inset.left,
                ] {
                    self.length(pointer, length);
                }
                if let Some(round) = &inset.inset.round {
                    scan_corners(self, pointer, round);
                }
            }
            crate::source_model::ClipShape::Xywh(xywh) => {
                for length in [
                    &xywh.xywh.x,
                    &xywh.xywh.y,
                    &xywh.xywh.width,
                    &xywh.xywh.height,
                ] {
                    self.length(pointer, length);
                }
                if let Some(round) = &xywh.xywh.round {
                    scan_corners(self, pointer, round);
                }
            }
            crate::source_model::ClipShape::Rect(rect) => {
                for edge in [
                    &rect.rect.top,
                    &rect.rect.right,
                    &rect.rect.bottom,
                    &rect.rect.left,
                ] {
                    if let crate::source_model::ClipShapeRectEdge::Length(length) = edge {
                        self.length(pointer, length);
                    }
                }
                if let Some(round) = &rect.rect.round {
                    scan_corners(self, pointer, round);
                }
            }
            crate::source_model::ClipShape::Circle(circle) => {
                if let Some(radius) = &circle.circle.radius {
                    scan_radius(self, radius);
                }
                if let Some(center) = &circle.circle.center {
                    scan_center(self, center);
                }
            }
            crate::source_model::ClipShape::Ellipse(ellipse) => {
                for radius in [&ellipse.ellipse.radius_x, &ellipse.ellipse.radius_y]
                    .into_iter()
                    .flatten()
                {
                    scan_radius(self, radius);
                }
                if let Some(center) = &ellipse.ellipse.center {
                    scan_center(self, center);
                }
            }
            crate::source_model::ClipShape::Box(_) | crate::source_model::ClipShape::Path(_) => {}
            crate::source_model::ClipShape::Ray(ray) => {
                if let Some(center) = &ray.ray.center {
                    scan_center(self, center);
                }
            }
            crate::source_model::ClipShape::Polygon(polygon) => {
                for point in &polygon.polygon.points {
                    self.length(pointer, &point.x);
                    self.length(pointer, &point.y);
                }
                if let Some(round) = &polygon.polygon.round {
                    self.length(pointer, round);
                }
            }
        }
    }

    pub(in crate::source_model::validate) fn grid_track(
        &mut self,
        pointer: &str,
        track: &GridTrack,
    ) {
        match track {
            GridTrack::Length(length) => self.length(pointer, length),
            GridTrack::Fraction(_) | GridTrack::Keyword(_) => {}
            GridTrack::MinMax(minmax) => {
                self.grid_track(&format!("{pointer}/min"), &minmax.min);
                self.grid_track(&format!("{pointer}/max"), &minmax.max);
            }
        }
    }

    pub(in crate::source_model::validate) fn transform_operation(
        &mut self,
        pointer: &str,
        operation: &TransformOperation,
    ) {
        if let TransformOperation::Translate(translate) = operation {
            self.length(&format!("{pointer}/translate/x"), &translate.translate.x);
            self.length(&format!("{pointer}/translate/y"), &translate.translate.y);
            if let Some(z) = &translate.translate.z {
                self.length(&format!("{pointer}/translate/z"), z);
            }
        }
        if let TransformOperation::Perspective(perspective) = operation
            && let Some(distance) = &perspective.perspective.distance
        {
            self.length(&format!("{pointer}/perspective/distance"), distance);
        }
    }

    pub(in crate::source_model::validate) fn condition(
        &mut self,
        pointer: &str,
        condition: &Condition,
    ) {
        for (name, length) in [
            ("minWidth", &condition.min_width),
            ("maxWidth", &condition.max_width),
        ] {
            if let Some(length) = length {
                self.length(&format!("{pointer}/{name}"), length);
            }
        }
        if let Some(expr) = &condition.expr {
            self.expr(&format!("{pointer}/expr"), expr);
        }
    }
}
