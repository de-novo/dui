//! CSS Borders 4 `border-shape` as the model's box shape.
//!
//! `none | [<basic-shape> <geometry-box>?]{1,2}`: each shape becomes one clip of a clip-shape
//! value, with its box when one is written. A `shape()` with a command the model cannot
//! represent stays unresolved.

use dui_core::source_model::{self as m, StyleValue as V};

const UNMODELED_REASON: &str = "border-shape shape() has a command that is not modeled";

/// The model value of a `border-shape` declaration. Invalid values are `None`.
pub fn value(raw: &str) -> Option<V> {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("none") {
        return Some(V::Keyword {
            value: "none".into(),
        });
    }
    let lower = trimmed.to_ascii_lowercase();
    let mut clips: Vec<m::ClipShapeClip> = Vec::new();
    // The letters of path data have a meaning in either case.
    let written = crate::value::css_components(trimmed)?;
    for (token, written) in crate::value::css_components(&lower)?
        .into_iter()
        .zip(written)
    {
        let Some(open) = token.find('(') else {
            let clip = clips.last_mut()?;
            if clip.reference_box.is_some() {
                return None;
            }
            clip.reference_box = Some(crate::clip::geometry_box(token)?);
            continue;
        };
        let name = &token[..open];
        let inner = token.get(open + 1..)?.strip_suffix(')')?;
        let shape = match name {
            "shape" => match crate::box_path::box_path(inner) {
                Some(shape) => shape,
                None => {
                    return Some(V::Unresolved {
                        text: trimmed.into(),
                        reason: UNMODELED_REASON.into(),
                        refinement: None,
                    });
                }
            },
            "path" => crate::clip::path(written.get(open + 1..)?.strip_suffix(')')?)?,
            _ => crate::clip::basic_shape(name, inner)?,
        };
        clips.push(m::ClipShapeClip {
            shape,
            reference_box: None,
        });
    }
    (1..=2)
        .contains(&clips.len())
        .then_some(V::ClipShape { clips })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxes(raw: &str) -> Vec<Option<m::ClipShapeReferenceBox>> {
        match value(raw) {
            Some(V::ClipShape { clips }) => clips.iter().map(|clip| clip.reference_box).collect(),
            other => panic!("{raw}: {other:?}"),
        }
    }

    #[test]
    fn one_or_two_shapes_each_with_an_optional_box() {
        assert_eq!(boxes("circle(50%)"), vec![None]);
        assert_eq!(
            boxes("inset(-4px) content-box inset(0px) content-box"),
            vec![
                Some(m::ClipShapeReferenceBox::ContentBox),
                Some(m::ClipShapeReferenceBox::ContentBox)
            ]
        );
        assert_eq!(
            boxes("inset(0 round 20px) inset(10px round 10px)"),
            vec![None, None]
        );
        assert!(matches!(value("none"), Some(V::Keyword { value }) if value == "none"));
        assert_eq!(
            boxes("path('M0 0H10V10z') padding-box"),
            vec![Some(m::ClipShapeReferenceBox::PaddingBox)]
        );
        assert_eq!(
            boxes("shape(from 0 0, line to 100% 0, line to 50% 100%)"),
            vec![None]
        );
        assert!(matches!(
            value("shape(from 0 0, bend to 1px 1px)"),
            None | Some(V::Unresolved { .. })
        ));
        for invalid in [
            "",
            "border-box",
            "circle() circle() circle()",
            "circle() border-box border-box",
        ] {
            assert!(value(invalid).is_none(), "{invalid}");
        }
    }
}
