//! `boxPath`: a clip shape drawn as a path whose coordinates are lengths or percentages of
//! its reference box, as CSS Shapes 2 [`shape()`](https://drafts.csswg.org/css-shapes-2/#shape-function)
//! writes it. A percentage of an x coordinate or an x radius counts from the box's width, of
//! a y coordinate or a y radius from its height, so the path stretches with the box.

use serde::{Deserialize, Serialize};

use super::length_sum::LengthSum;
use super::number::number;
use super::{ClipShapeFillRule, PathSegment};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClipShapeBoxPath {
    pub box_path: BoxPathShape,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoxPathShape {
    pub segments: Vec<BoxPathSegment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_rule: Option<ClipShapeFillRule>,
}

/// One absolute command of a box path, as in [`PathSegment`] with lengths for coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum BoxPathSegment {
    Move {
        x: LengthSum,
        y: LengthSum,
    },
    Line {
        x: LengthSum,
        y: LengthSum,
    },
    Cubic {
        x1: LengthSum,
        y1: LengthSum,
        x2: LengthSum,
        y2: LengthSum,
        x: LengthSum,
        y: LengthSum,
    },
    Quadratic {
        x1: LengthSum,
        y1: LengthSum,
        x: LengthSum,
        y: LengthSum,
    },
    /// An elliptical arc with SVG 2 §9.3.8 endpoint parameters; `rotation` is in degrees.
    Arc {
        rx: LengthSum,
        ry: LengthSum,
        #[serde(serialize_with = "number")]
        rotation: f64,
        #[serde(rename = "largeArc")]
        large_arc: bool,
        sweep: bool,
        x: LengthSum,
        y: LengthSum,
    },
    Close,
}

impl BoxPathSegment {
    /// Every length with whether it counts along the width (true) or the height.
    pub fn lengths(&self) -> Vec<(&LengthSum, bool)> {
        match self {
            Self::Move { x, y } | Self::Line { x, y } => vec![(x, true), (y, false)],
            Self::Cubic {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => vec![
                (x1, true),
                (y1, false),
                (x2, true),
                (y2, false),
                (x, true),
                (y, false),
            ],
            Self::Quadratic { x1, y1, x, y } => {
                vec![(x1, true), (y1, false), (x, true), (y, false)]
            }
            Self::Arc { rx, ry, x, y, .. } => vec![(rx, true), (ry, false), (x, true), (y, false)],
            Self::Close => Vec::new(),
        }
    }
}

impl BoxPathShape {
    /// The path in pixels of a reference box `width` by `height`. `length` resolves one length
    /// against the side it counts along; a length it cannot resolve leaves the path unknown.
    pub fn resolve(
        &self,
        width: f64,
        height: f64,
        length: impl Fn(&LengthSum, f64) -> Option<f64>,
    ) -> Option<Vec<PathSegment>> {
        let at = |value: &LengthSum, horizontal: bool| {
            length(value, if horizontal { width } else { height }).filter(|v| v.is_finite())
        };
        let x = |value: &LengthSum| at(value, true);
        let y = |value: &LengthSum| at(value, false);
        self.segments
            .iter()
            .map(|segment| {
                Some(match segment {
                    BoxPathSegment::Move { x: px, y: py } => PathSegment::Move {
                        x: x(px)?,
                        y: y(py)?,
                    },
                    BoxPathSegment::Line { x: px, y: py } => PathSegment::Line {
                        x: x(px)?,
                        y: y(py)?,
                    },
                    BoxPathSegment::Cubic {
                        x1,
                        y1,
                        x2,
                        y2,
                        x: px,
                        y: py,
                    } => PathSegment::Cubic {
                        x1: x(x1)?,
                        y1: y(y1)?,
                        x2: x(x2)?,
                        y2: y(y2)?,
                        x: x(px)?,
                        y: y(py)?,
                    },
                    BoxPathSegment::Quadratic {
                        x1,
                        y1,
                        x: px,
                        y: py,
                    } => PathSegment::Quadratic {
                        x1: x(x1)?,
                        y1: y(y1)?,
                        x: x(px)?,
                        y: y(py)?,
                    },
                    BoxPathSegment::Arc {
                        rx,
                        ry,
                        rotation,
                        large_arc,
                        sweep,
                        x: px,
                        y: py,
                    } => PathSegment::Arc {
                        rx: x(rx)?.abs(),
                        ry: y(ry)?.abs(),
                        rotation: *rotation,
                        large_arc: *large_arc,
                        sweep: *sweep,
                        x: x(px)?,
                        y: y(py)?,
                    },
                    BoxPathSegment::Close => PathSegment::Close,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::{Length, LengthUnit};

    fn pct(value: f64) -> LengthSum {
        LengthSum::Length(Length {
            value,
            unit: LengthUnit::Percent,
        })
    }

    fn resolve(length: &LengthSum, basis: f64) -> Option<f64> {
        let length = length.single()?;
        match length.unit {
            LengthUnit::Percent => Some(length.value * basis / 100.0),
            LengthUnit::Px => Some(length.value),
            _ => None,
        }
    }

    #[test]
    fn percentages_stretch_with_each_side_of_the_box() {
        let shape: BoxPathShape = serde_json::from_value(serde_json::json!({
            "segments": [
                {"kind": "move", "x": {"value": 50, "unit": "percent"}, "y": {"value": 0, "unit": "px"}},
                {"kind": "arc", "rx": {"value": 50, "unit": "percent"}, "ry": {"value": 50, "unit": "percent"},
                 "rotation": 0, "largeArc": false, "sweep": true,
                 "x": {"value": 50, "unit": "percent"}, "y": {"value": 100, "unit": "percent"}},
                {"kind": "close"}
            ]
        }))
        .expect("box path");
        let path = shape.resolve(200.0, 100.0, resolve).expect("resolved");
        assert_eq!(path[0], PathSegment::Move { x: 100.0, y: 0.0 });
        assert_eq!(
            path[1],
            PathSegment::Arc {
                rx: 100.0,
                ry: 50.0,
                rotation: 0.0,
                large_arc: false,
                sweep: true,
                x: 100.0,
                y: 100.0
            }
        );
        let em = BoxPathShape {
            segments: vec![BoxPathSegment::Line {
                x: pct(1.0),
                y: LengthSum::Length(Length {
                    value: 1.0,
                    unit: LengthUnit::Em,
                }),
            }],
            fill_rule: None,
        };
        assert_eq!(em.resolve(10.0, 10.0, resolve), None);
    }
}
