//! Clip shapes.

use crate::source_model::clip_shape::{
    ClipShape, ClipShapeCenter, ClipShapeClip, ClipShapeCorners, ClipShapeRadius,
    ClipShapeRectEdge, PathSegment,
};
use crate::source_model::validate::check::Check;

impl<'a> Check<'a> {
    fn clip_shape_corners(&mut self, pointer: &str, corners: &ClipShapeCorners) {
        for (name, corner) in [
            ("topLeft", &corners.top_left),
            ("topRight", &corners.top_right),
            ("bottomRight", &corners.bottom_right),
            ("bottomLeft", &corners.bottom_left),
        ] {
            for (axis, length) in [("x", &corner.x), ("y", &corner.y)] {
                self.length_sum(&format!("{pointer}/{name}/{axis}"), length, false);
            }
        }
    }

    fn clip_shape_center(&mut self, pointer: &str, center: &ClipShapeCenter) {
        for (axis, value) in [("x", &center.x), ("y", &center.y)] {
            if !value.alignment.is_finite() {
                self.error(
                    format!("{pointer}/{axis}/alignment"),
                    "must be a finite number",
                );
            }
            if let Some(offset) = &value.offset {
                self.length_sum(&format!("{pointer}/{axis}/offset"), offset, false);
            }
        }
    }

    fn clip_shape_radius(&mut self, pointer: &str, radius: &ClipShapeRadius) {
        if let ClipShapeRadius::Length(length) = radius {
            self.length_sum(pointer, length, true);
        }
    }

    pub(in crate::source_model::validate) fn clip_shape_clip(
        &mut self,
        pointer: &str,
        clip: &ClipShapeClip,
    ) {
        let shape_pointer = format!("{pointer}/shape");
        match &clip.shape {
            ClipShape::Inset(inset) => {
                for (name, length) in [
                    ("top", &inset.inset.top),
                    ("right", &inset.inset.right),
                    ("bottom", &inset.inset.bottom),
                    ("left", &inset.inset.left),
                ] {
                    self.length_sum(&format!("{shape_pointer}/inset/{name}"), length, false);
                }
                if let Some(round) = &inset.inset.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/inset/round"), round);
                }
            }
            ClipShape::Xywh(xywh) => {
                for (name, length, nonnegative) in [
                    ("x", &xywh.xywh.x, false),
                    ("y", &xywh.xywh.y, false),
                    ("width", &xywh.xywh.width, true),
                    ("height", &xywh.xywh.height, true),
                ] {
                    self.length_sum(&format!("{shape_pointer}/xywh/{name}"), length, nonnegative);
                }
                if let Some(round) = &xywh.xywh.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/xywh/round"), round);
                }
            }
            ClipShape::Rect(rect) => {
                for (name, edge) in [
                    ("top", &rect.rect.top),
                    ("right", &rect.rect.right),
                    ("bottom", &rect.rect.bottom),
                    ("left", &rect.rect.left),
                ] {
                    if let ClipShapeRectEdge::Length(length) = edge {
                        self.length_sum(&format!("{shape_pointer}/rect/{name}"), length, false);
                    }
                }
                if let Some(round) = &rect.rect.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/rect/round"), round);
                }
            }
            ClipShape::Circle(circle) => {
                if let Some(radius) = &circle.circle.radius {
                    self.clip_shape_radius(&format!("{shape_pointer}/circle/radius"), radius);
                }
                if let Some(center) = &circle.circle.center {
                    self.clip_shape_center(&format!("{shape_pointer}/circle/center"), center);
                }
            }
            ClipShape::Ellipse(ellipse) => {
                for (name, radius) in [
                    ("radiusX", &ellipse.ellipse.radius_x),
                    ("radiusY", &ellipse.ellipse.radius_y),
                ] {
                    if let Some(radius) = radius {
                        self.clip_shape_radius(&format!("{shape_pointer}/ellipse/{name}"), radius);
                    }
                }
                if let Some(center) = &ellipse.ellipse.center {
                    self.clip_shape_center(&format!("{shape_pointer}/ellipse/center"), center);
                }
            }
            ClipShape::Box(_) => {}
            ClipShape::Path(path) => {
                for (index, segment) in path.path.segments.iter().enumerate() {
                    let numbers = crate::source_model::path_segment_numbers(segment);
                    let named: Vec<(&str, f64)> = numbers.iter().map(|(n, v)| (*n, *v)).collect();
                    self.finite_numbers(&format!("{shape_pointer}/path/segments/{index}"), &named);
                }
                if !matches!(
                    path.path.segments.first(),
                    None | Some(PathSegment::Move { .. })
                ) {
                    self.error(
                        format!("{shape_pointer}/path/segments/0"),
                        "must start with a move",
                    );
                }
            }
            ClipShape::BoxPath(path) => {
                for (index, segment) in path.box_path.segments.iter().enumerate() {
                    let pointer = format!("{shape_pointer}/boxPath/segments/{index}");
                    for (length, _) in segment.lengths() {
                        self.length_sum(&pointer, length, false);
                    }
                    if let crate::source_model::BoxPathSegment::Arc { rotation, .. } = segment {
                        self.finite_numbers(&pointer, &[("rotation", *rotation)]);
                    }
                }
                if !matches!(
                    path.box_path.segments.first(),
                    None | Some(crate::source_model::BoxPathSegment::Move { .. })
                ) {
                    self.error(
                        format!("{shape_pointer}/boxPath/segments/0"),
                        "must start with a move",
                    );
                }
            }
            ClipShape::Ray(ray) => {
                self.finite_numbers(&format!("{shape_pointer}/ray"), &[("angle", ray.ray.angle)]);
                if let Some(center) = &ray.ray.center {
                    self.clip_shape_center(&format!("{shape_pointer}/ray/center"), center);
                }
            }
            ClipShape::Polygon(polygon) => {
                if polygon.polygon.points.is_empty() {
                    self.error(
                        format!("{shape_pointer}/polygon/points"),
                        "must list at least one vertex",
                    );
                }
                for (index, point) in polygon.polygon.points.iter().enumerate() {
                    for (axis, length) in [("x", &point.x), ("y", &point.y)] {
                        self.length_sum(
                            &format!("{shape_pointer}/polygon/points/{index}/{axis}"),
                            length,
                            false,
                        );
                    }
                }
                if let Some(round) = &polygon.polygon.round {
                    self.length_sum(&format!("{shape_pointer}/polygon/round"), round, false);
                }
            }
        }
    }
}
