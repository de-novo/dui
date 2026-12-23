//! The clip of content at a box that changes its size.

use crate::source_model::{
    ClipShape, ClipShapeClip, ClipShapeCornerRadius, ClipShapeCorners, ClipShapeInset,
    ClipShapeInsets, ClipShapeReferenceBox, Length, LengthUnit, StyleValue as V,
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
        let [top, right, bottom, left] = self.cuts.map(px);
        let smaller = self.size.0.min(self.size.1);
        let round = self.radii.map(|radii| {
            let [top_left, top_right, bottom_right, bottom_left] = radii.each_ref().map(|radius| {
                let radius = match radius.unit {
                    LengthUnit::Percent => radius.value / 100.0 * smaller,
                    _ => radius.value,
                };
                ClipShapeCornerRadius {
                    x: px(radius / self.scale.0).into(),
                    y: px(radius / self.scale.1).into(),
                }
            });
            ClipShapeCorners {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
            }
        });
        V::ClipShape {
            clips: vec![ClipShapeClip {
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
            }],
        }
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
