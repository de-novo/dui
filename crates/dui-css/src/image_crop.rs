//! CSS Images 5 `object-view-box` as the model's image crop.
//!
//! `none | <basic-shape-rect>`: an `inset()`, `xywh()` or `rect()` in the coordinates of the
//! image's natural size. It reuses the clip-shape value with no reference box.

use dui_core::source_model::{self as m, StyleValue as V};

/// The model value of an `object-view-box` declaration. Invalid values are `None`.
pub fn value(raw: &str) -> Option<V> {
    let raw = raw.trim();
    if raw.eq_ignore_ascii_case("none") {
        return Some(V::Keyword {
            value: "none".into(),
        });
    }
    let open = raw.find('(')?;
    let name = raw[..open].trim().to_ascii_lowercase();
    if !matches!(name.as_str(), "inset" | "xywh" | "rect") {
        return None;
    }
    let inner = raw.strip_suffix(')')?.get(open + 1..)?;
    let shape = crate::clip::basic_shape(&name, &inner.to_ascii_lowercase())?;
    Some(V::ClipShape {
        clips: vec![m::ClipShapeClip {
            shape,
            reference_box: None,
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_shapes_become_one_clip_without_a_box() {
        for raw in [
            "inset(10% 20%)",
            "xywh(5px 0 10px 8px)",
            "rect(0 10px 8px 0)",
        ] {
            match value(raw) {
                Some(V::ClipShape { clips }) => {
                    assert_eq!(clips.len(), 1, "{raw}");
                    assert!(clips[0].reference_box.is_none(), "{raw}");
                }
                other => panic!("{raw}: {other:?}"),
            }
        }
        assert!(matches!(value("none"), Some(V::Keyword { value }) if value == "none"));
        for invalid in ["circle(10px)", "inset(10px) border-box", "url(a.png)", ""] {
            assert!(value(invalid).is_none(), "{invalid}");
        }
    }
}
