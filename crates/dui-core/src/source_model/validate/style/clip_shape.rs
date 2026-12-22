//! Clip shapes.

use crate::source_model::validate::check::Check;

impl<'a> Check<'a> {
    pub(super) fn clip_length(
        &mut self,
        pointer: &str,
        length: &crate::source_model::Length,
        nonnegative: bool,
    ) {
        if !length.value.is_finite() {
            self.error(format!("{pointer}/value"), "must be a finite number");
        }
        if nonnegative && length.value < 0.0 {
            self.error(format!("{pointer}/value"), "must not be negative");
        }
    }

    fn clip_shape_corners(
        &mut self,
        pointer: &str,
        corners: &crate::source_model::ClipShapeCorners,
    ) {
        for (name, corner) in [
            ("topLeft", &corners.top_left),
            ("topRight", &corners.top_right),
            ("bottomRight", &corners.bottom_right),
            ("bottomLeft", &corners.bottom_left),
        ] {
            for (axis, length) in [("x", &corner.x), ("y", &corner.y)] {
                self.clip_length(&format!("{pointer}/{name}/{axis}"), length, false);
            }
        }
    }

    fn clip_shape_center(&mut self, pointer: &str, center: &crate::source_model::ClipShapeCenter) {
        for (axis, value) in [("x", &center.x), ("y", &center.y)] {
            if !value.alignment.is_finite() {
                self.error(
                    format!("{pointer}/{axis}/alignment"),
                    "must be a finite number",
                );
            }
            if let Some(offset) = &value.offset {
                self.clip_length(&format!("{pointer}/{axis}/offset"), offset, false);
            }
        }
    }

    fn clip_shape_radius(&mut self, pointer: &str, radius: &crate::source_model::ClipShapeRadius) {
        if let crate::source_model::ClipShapeRadius::Length(length) = radius {
            self.clip_length(pointer, length, true);
        }
    }

    pub(in crate::source_model::validate) fn clip_shape_clip(
        &mut self,
        pointer: &str,
        clip: &crate::source_model::ClipShapeClip,
    ) {
        let shape_pointer = format!("{pointer}/shape");
        match &clip.shape {
            crate::source_model::ClipShape::Inset(inset) => {
                for (name, length) in [
                    ("top", &inset.inset.top),
                    ("right", &inset.inset.right),
                    ("bottom", &inset.inset.bottom),
                    ("left", &inset.inset.left),
                ] {
                    self.clip_length(&format!("{shape_pointer}/inset/{name}"), length, false);
                }
                if let Some(round) = &inset.inset.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/inset/round"), round);
                }
            }
            crate::source_model::ClipShape::Xywh(xywh) => {
                for (name, length, nonnegative) in [
                    ("x", &xywh.xywh.x, false),
                    ("y", &xywh.xywh.y, false),
                    ("width", &xywh.xywh.width, true),
                    ("height", &xywh.xywh.height, true),
                ] {
                    self.clip_length(&format!("{shape_pointer}/xywh/{name}"), length, nonnegative);
                }
                if let Some(round) = &xywh.xywh.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/xywh/round"), round);
                }
            }
            crate::source_model::ClipShape::Rect(rect) => {
                for (name, edge) in [
                    ("top", &rect.rect.top),
                    ("right", &rect.rect.right),
                    ("bottom", &rect.rect.bottom),
                    ("left", &rect.rect.left),
                ] {
                    if let crate::source_model::ClipShapeRectEdge::Length(length) = edge {
                        self.clip_length(&format!("{shape_pointer}/rect/{name}"), length, false);
                    }
                }
                if let Some(round) = &rect.rect.round {
                    self.clip_shape_corners(&format!("{shape_pointer}/rect/round"), round);
                }
            }
            crate::source_model::ClipShape::Circle(circle) => {
                if let Some(radius) = &circle.circle.radius {
                    self.clip_shape_radius(&format!("{shape_pointer}/circle/radius"), radius);
                }
                if let Some(center) = &circle.circle.center {
                    self.clip_shape_center(&format!("{shape_pointer}/circle/center"), center);
                }
            }
            crate::source_model::ClipShape::Ellipse(ellipse) => {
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
            crate::source_model::ClipShape::Box(_) => {}
            crate::source_model::ClipShape::Path(path) => {
                for (index, segment) in path.path.segments.iter().enumerate() {
                    let numbers = crate::source_model::path_segment_numbers(segment);
                    let named: Vec<(&str, f64)> = numbers.iter().map(|(n, v)| (*n, *v)).collect();
                    self.finite_numbers(&format!("{shape_pointer}/path/segments/{index}"), &named);
                }
                if !matches!(
                    path.path.segments.first(),
                    None | Some(crate::source_model::PathSegment::Move { .. })
                ) {
                    self.error(
                        format!("{shape_pointer}/path/segments/0"),
                        "must start with a move",
                    );
                }
            }
            crate::source_model::ClipShape::Ray(ray) => {
                self.finite_numbers(&format!("{shape_pointer}/ray"), &[("angle", ray.ray.angle)]);
                if let Some(center) = &ray.ray.center {
                    self.clip_shape_center(&format!("{shape_pointer}/ray/center"), center);
                }
            }
            crate::source_model::ClipShape::Polygon(polygon) => {
                if polygon.polygon.points.is_empty() {
                    self.error(
                        format!("{shape_pointer}/polygon/points"),
                        "must list at least one vertex",
                    );
                }
                for (index, point) in polygon.polygon.points.iter().enumerate() {
                    for (axis, length) in [("x", &point.x), ("y", &point.y)] {
                        self.clip_length(
                            &format!("{shape_pointer}/polygon/points/{index}/{axis}"),
                            length,
                            false,
                        );
                    }
                }
                if let Some(round) = &polygon.polygon.round {
                    self.clip_length(&format!("{shape_pointer}/polygon/round"), round, false);
                }
            }
        }
    }
}
