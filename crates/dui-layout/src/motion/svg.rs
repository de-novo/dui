//! The offset transform of an SVG element (CSS Motion Path 1 on SVG, as SVG Animations 2 §3.6
//! moves an element along a path): its user space moves from its origin to the point at the
//! offset distance of `path()`, turned with the path as `offset-rotate` says. The anchor is the
//! origin of the user space, the transform origin of SVG elements (CSS Transforms 1 §8).

use std::collections::BTreeMap;

use dui_core::source_model as sm;

use super::{Path, rotation_of};

/// The transform `[a, b, c, d, e, f]` that moves the element along its offset path, or `None`
/// without one. `lengths` resolves a length against a basis, as the offset distance counts in
/// the length of the path.
pub fn svg_offset_transform(
    values: &BTreeMap<sm::StyleProperty, sm::StyleValue>,
    lengths: &dyn Fn(&sm::StyleValue, f64) -> Option<f64>,
) -> Result<Option<[f64; 6]>, String> {
    let segments = match values.get(&sm::StyleProperty::OffsetPath) {
        None => return Ok(None),
        Some(sm::StyleValue::Keyword { value }) if value == "none" => return Ok(None),
        Some(sm::StyleValue::ClipShape { clips }) => match clips.as_slice() {
            [clip] => match &clip.shape {
                sm::ClipShape::Path(path) => &path.path.segments,
                _ => return Err("offsetPath: only a path() moves an SVG element here".into()),
            },
            _ => return Err("offsetPath: the value is not one path".into()),
        },
        Some(sm::StyleValue::Unresolved { reason, .. }) => {
            return Err(format!("offsetPath: {reason}"));
        }
        Some(_) => return Err("offsetPath: the value is not a path".into()),
    };
    for anchor in [
        sm::StyleProperty::OffsetAnchorX,
        sm::StyleProperty::OffsetAnchorY,
    ] {
        match values.get(&anchor) {
            None => {}
            Some(sm::StyleValue::Keyword { value }) if value == "auto" => {}
            Some(_) => return Err("offsetAnchor: an anchor of its own is not drawn on SVG".into()),
        }
    }
    let path = Path::from_segments(segments, (0.0, 0.0))?;
    let length = path.length();
    let distance = match values.get(&sm::StyleProperty::OffsetDistance) {
        None => 0.0,
        Some(value) => lengths(value, length).ok_or("offsetDistance: length is unresolved")?,
    };
    let along = if !path.closed {
        distance.clamp(0.0, length)
    } else if length > 0.0 {
        distance.rem_euclid(length)
    } else {
        0.0
    };
    let ((x, y), direction) = path.at(along);
    let (sin, cos) = rotation_of(values, direction)?.to_radians().sin_cos();
    Ok(Some([cos, sin, -sin, cos, x, y]))
}

#[cfg(test)]
mod tests {
    use super::svg_offset_transform;
    use dui_core::source_model as sm;
    use std::collections::BTreeMap;

    fn values(
        down: bool,
        distance: f64,
        rotate: &str,
    ) -> BTreeMap<sm::StyleProperty, sm::StyleValue> {
        let end = if down { (0.0, 100.0) } else { (100.0, 0.0) };
        let segments = vec![
            sm::PathSegment::Move { x: 0.0, y: 0.0 },
            sm::PathSegment::Line { x: end.0, y: end.1 },
        ];
        let path = sm::ClipShapePath {
            path: sm::ClipShapePathShape {
                segments,
                fill_rule: None,
            },
        };
        let clip = sm::ClipShapeClip {
            shape: sm::ClipShape::Path(path),
            reference_box: None,
        };
        let mut values = BTreeMap::new();
        values.insert(
            sm::StyleProperty::OffsetPath,
            sm::StyleValue::ClipShape { clips: vec![clip] },
        );
        let percent = sm::StyleValue::Length {
            value: distance,
            unit: sm::LengthUnit::Percent,
        };
        values.insert(sm::StyleProperty::OffsetDistance, percent);
        values.insert(
            sm::StyleProperty::OffsetRotateMode,
            sm::StyleValue::Keyword {
                value: rotate.into(),
            },
        );
        values
    }

    fn percent(value: &sm::StyleValue, basis: f64) -> Option<f64> {
        match value {
            sm::StyleValue::Length {
                value,
                unit: sm::LengthUnit::Percent,
            } => Some(value / 100.0 * basis),
            _ => None,
        }
    }

    #[test]
    fn the_user_space_moves_along_the_path_and_turns_with_it() {
        let fixed = values(false, 25.0, "fixed");
        assert_eq!(
            svg_offset_transform(&fixed, &percent),
            Ok(Some([1.0, 0.0, -0.0, 1.0, 25.0, 0.0]))
        );
        let turned = svg_offset_transform(&values(true, 50.0, "auto"), &percent)
            .expect("a transform")
            .expect("a path");
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(
            near(turned[0], 0.0)
                && near(turned[1], 1.0)
                && near(turned[4], 0.0)
                && near(turned[5], 50.0),
            "{turned:?}"
        );
        assert_eq!(svg_offset_transform(&BTreeMap::new(), &percent), Ok(None));
    }
}
