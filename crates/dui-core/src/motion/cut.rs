//! The clip of content at a box that changes its size.

use crate::motion::moment::LaidOutBox;
use crate::motion::placement::Placement;
use crate::source_model::{
    ClipShape, ClipShapeClip, ClipShapeCornerRadius, ClipShapeCorners, ClipShapeInset,
    ClipShapeInsets, ClipShapeReferenceBox, Length, LengthUnit, StyleProperty as P,
    StyleValue as V,
};

/// The changing box as the content sees it.
pub struct Window<'a> {
    /// What it leaves out of the border box: at the top, the right, the bottom and the left.
    pub cuts: [f64; 4],
    pub size: (f64, f64),
    /// The scale that the content is drawn at.
    pub scale: (f64, f64),
    /// Of its corners from the top left on. A percentage is of the smaller side.
    pub radii: Option<&'a [Length; 4]>,
}

impl Window<'_> {
    pub fn clip(&self) -> V {
        let clips = vec![self.shape()];
        V::ClipShape { clips }
    }

    /// What it leaves of the border box, as a rectangle.
    pub fn area(&self) -> V {
        let clips = vec![ClipShapeClip {
            reference_box: None,
            ..self.shape()
        }];
        V::ClipShape { clips }
    }

    /// The declaration of the clip for a node, which has none of its own.
    pub fn of_node(&self, own: &impl Fn(P) -> Option<V>) -> Result<(P, V), &'static str> {
        let none = |value: &V| matches!(value, V::Keyword { value } if value == "none");
        if own(P::ClipShape).is_some_and(|value| !none(&value)) {
            return Err("a changing box cuts a node that has a clip of its own");
        }
        Ok((P::ClipShape, self.clip()))
    }

    /// The radii in pixels on the screen.
    fn corners(&self) -> Option<[f64; 4]> {
        let smaller = self.size.0.min(self.size.1);
        let pixels = |radius: &Length| match radius.unit {
            LengthUnit::Percent => radius.value / 100.0 * smaller,
            _ => radius.value,
        };
        self.radii.map(|radii| radii.each_ref().map(pixels))
    }

    /// The radius of all its corners, unless they differ.
    pub fn radius(&self) -> Option<f64> {
        let [first, rest @ ..] = self.corners().unwrap_or_default();
        rest.iter().all(|radius| *radius == first).then_some(first)
    }

    fn shape(&self) -> ClipShapeClip {
        let [top, right, bottom, left] = self.cuts.map(px);
        let round = self.corners().map(|radii| {
            let corner = |radius: f64| ClipShapeCornerRadius {
                x: px(radius / self.scale.0).into(),
                y: px(radius / self.scale.1).into(),
            };
            let [top_left, top_right, bottom_right, bottom_left] = radii.map(corner);
            ClipShapeCorners {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            }
        });
        ClipShapeClip {
            shape: ClipShape::Inset(ClipShapeInset {
                inset: ClipShapeInsets {
                    top: top.into(),
                    right: right.into(),
                    bottom: bottom.into(),
                    left: left.into(),
                    round,
                },
            }),
            reference_box: Some(ClipShapeReferenceBox::BorderBox),
        }
    }
}

/// A changing box that cuts its content, on the screen.
pub struct Cutting {
    pub at: LaidOutBox,
    pub radii: Option<[Length; 4]>,
}

impl Cutting {
    /// The cut as a clip of a node inside, which layout puts at `laid` and which is drawn at
    /// `place`. `None` for a node without a size on the screen.
    pub fn of(&self, laid: &LaidOutBox, place: Placement) -> Option<ClipShapeClip> {
        let (across, down) = place.scale;
        if across <= 0.0 || down <= 0.0 {
            return None;
        }
        let left = (self.at.x - place.offset.0) / across - laid.x;
        let top = (self.at.y - place.offset.1) / down - laid.y;
        let window = Window {
            cuts: [
                top,
                laid.width - left - self.at.width / across,
                laid.height - top - self.at.height / down,
                left,
            ],
            size: (self.at.width, self.at.height),
            scale: place.scale,
            radii: self.radii.as_ref(),
        };
        Some(window.shape())
    }
}

fn px(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Px,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corners_keep_their_radius_on_the_screen_whatever_the_scale() {
        let corner = |value, unit| Length { value, unit };
        let radii = [
            corner(16.0, LengthUnit::Px),
            corner(50.0, LengthUnit::Percent),
            corner(0.0, LengthUnit::Px),
            corner(0.0, LengthUnit::Px),
        ];
        let window = Window {
            cuts: [0.0; 4],
            size: (60.0, 40.0),
            scale: (0.5, 2.0),
            radii: Some(&radii),
        };
        let clip = serde_json::to_value(window.clip()).expect("a clip");
        let round = &clip["clips"][0]["shape"]["inset"]["round"];
        let radius = |corner: &str| {
            ["x", "y"].map(|axis| round[corner][axis]["value"].as_f64().unwrap_or(f64::NAN))
        };
        assert_eq!(radius("topLeft"), [32.0, 8.0]);
        assert_eq!(radius("topRight"), [40.0, 10.0]);
    }
}
