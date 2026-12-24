//! CSS Shapes 1 `shape-outside` as the model's float wrap shape.
//!
//! `none | [ <basic-shape> || <shape-box> ] | <image>` (CSS Shapes 1 §6.1). Basic shapes and
//! `path()` reuse the clip-shape value; a box alone is that box's outline. A `url()` image or
//! a gradient is an image value: its alpha is the shape, read by layout from the gradient or
//! from the alpha the producer gives with the image's archived asset. The other image functions stay
//! unresolved with that reason.

use dui_core::source_model::{self as m, StyleValue as V};

const IMAGE_REASON: &str =
    "wrapShape from this image function is not modeled: only url() images and gradients are";
const SHAPE_REASON: &str = "wrapShape shape() commands are not modeled";

fn shape_box(word: &str) -> Option<m::ClipShapeReferenceBox> {
    Some(match word {
        "margin-box" => m::ClipShapeReferenceBox::MarginBox,
        "border-box" => m::ClipShapeReferenceBox::BorderBox,
        "padding-box" => m::ClipShapeReferenceBox::PaddingBox,
        "content-box" => m::ClipShapeReferenceBox::ContentBox,
        _ => return None,
    })
}

fn is_image_function(name: &str) -> bool {
    matches!(
        name,
        "url" | "image" | "image-set" | "-webkit-image-set" | "cross-fade" | "element" | "paint"
    ) || name.ends_with("gradient")
}

fn unresolved(raw: &str, reason: &str) -> V {
    V::Unresolved {
        text: raw.into(),
        reason: reason.into(),
        refinement: None,
    }
}

/// The model value of a `shape-outside` declaration. Invalid values are `None`.
pub fn value(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Some(V::Keyword {
            value: "none".into(),
        });
    }
    let mut shape = None;
    let mut reference_box = None;
    for token in crate::value::css_components(raw)? {
        if let Some(open) = token.find('(') {
            let inner = token.strip_suffix(')')?.get(open + 1..)?;
            let name = token[..open].to_ascii_lowercase();
            if is_image_function(&name) {
                // An image stands alone: no box goes with it.
                if token != raw {
                    return None;
                }
                return Some(match crate::fill::parse_image_paint(raw) {
                    Some(paint) => V::Image {
                        paint,
                        intrinsic_width: None,
                        intrinsic_height: None,
                        intrinsic_ratio: None,
                    },
                    None => unresolved(raw, IMAGE_REASON),
                });
            }
            let parsed = match name.as_str() {
                "shape" => return Some(unresolved(raw, SHAPE_REASON)),
                // Path data is case-sensitive: `L` is absolute, `l` relative.
                "path" => crate::motion::path_function(inner)?,
                other => crate::clip::basic_shape(other, &inner.to_ascii_lowercase())?,
            };
            if shape.replace(parsed).is_some() {
                return None;
            }
        } else {
            let found = shape_box(&token.to_ascii_lowercase())?;
            if reference_box.replace(found).is_some() {
                return None;
            }
        }
    }
    let shape = match (shape, reference_box) {
        (Some(shape), _) => shape,
        // CSS Shapes 1 §6.1: a box alone is the shape of that box, rounded by the
        // element's border radius.
        (None, Some(shaped_box)) => m::ClipShape::Box(m::ClipShapeBox { shaped_box }),
        (None, None) => return None,
    };
    Some(V::ClipShape {
        clips: vec![m::ClipShapeClip {
            shape,
            // The default reference box of shape-outside is the margin box.
            reference_box: Some(reference_box.unwrap_or(m::ClipShapeReferenceBox::MarginBox)),
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(raw: &str) -> m::ClipShapeClip {
        match value(raw) {
            Some(V::ClipShape { mut clips }) if clips.len() == 1 => clips.remove(0),
            other => panic!("{raw}: {other:?}"),
        }
    }

    #[test]
    fn basic_shapes_paths_and_boxes_become_one_clip_with_a_reference_box() {
        let circle = clip("circle(50%)");
        assert!(matches!(circle.shape, m::ClipShape::Circle(_)));
        assert_eq!(
            circle.reference_box,
            Some(m::ClipShapeReferenceBox::MarginBox)
        );
        let inset = clip("content-box inset(10px round 5px)");
        assert!(matches!(inset.shape, m::ClipShape::Inset(_)));
        assert_eq!(
            inset.reference_box,
            Some(m::ClipShapeReferenceBox::ContentBox)
        );
        assert!(matches!(
            clip("path('M0 0 L100 0 L0 100 Z')").shape,
            m::ClipShape::Path(_)
        ));
        let outline = clip("border-box");
        assert_eq!(
            outline.shape,
            m::ClipShape::Box(m::ClipShapeBox {
                shaped_box: m::ClipShapeReferenceBox::BorderBox
            })
        );
        assert!(matches!(
            clip("polygon(0 0, 100% 0, 0 100%)").shape,
            m::ClipShape::Polygon(_)
        ));
    }

    #[test]
    fn url_images_and_gradients_are_image_values() {
        for raw in [
            "url(a.png)",
            "linear-gradient(to right, black 50%, transparent 50%)",
            "radial-gradient(circle, black 40%, transparent 41%)",
        ] {
            assert!(
                matches!(value(raw), Some(V::Image { .. })),
                "{raw}: {:?}",
                value(raw)
            );
        }
        assert_eq!(value("url(a.png) border-box"), None);
    }

    #[test]
    fn other_images_stay_unresolved_and_invalid_values_are_none() {
        for raw in [
            "image-set(url(a.png) 1x)",
            "shape(from 0 0, line to 10px 10px)",
        ] {
            assert!(
                matches!(value(raw), Some(V::Unresolved { .. })),
                "{raw}: {:?}",
                value(raw)
            );
        }
        for raw in ["fill-box", "ray(45deg)", "circle(50%) circle(10%)", "bogus"] {
            assert_eq!(value(raw), None, "{raw}");
        }
        assert_eq!(
            value("none"),
            Some(V::Keyword {
                value: "none".into()
            })
        );
    }
}
