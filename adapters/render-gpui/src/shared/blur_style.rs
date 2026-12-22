//! Which parts of a blurred outer shadow are drawn (`shadowBlurStyle`, Flutter `BlurStyle`).
//!
//! The styles are defined on the shadow's own shape: `normal` is fuzzy inside and
//! outside, `solid` is solid inside and fuzzy outside, `outer` is nothing inside and fuzzy
//! outside, and `inner` is fuzzy inside and nothing outside. With `b` the blurred shape's
//! coverage and `m` the sharp shape's, a pixel covers `b`, `max(m, b)`, `b·(1 − m)` and
//! `b·m`. The box still covers its own outer shadow, as for every outer shadow. Inset
//! shadows have no blur style on the platforms that define it, so a box with one and a
//! style other than `normal` is reported.

use super::style_values::{Values, keyword};

pub(super) const INSET: &str =
    "a blur style other than normal applies to outer shadows; inset shadows are drawn normal";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum BlurStyle {
    #[default]
    Normal,
    Solid,
    Outer,
    Inner,
}

impl BlurStyle {
    pub(super) fn of(values: &Values) -> Self {
        match keyword(values, "shadowBlurStyle") {
            Some("solid") => Self::Solid,
            Some("outer") => Self::Outer,
            Some("inner") => Self::Inner,
            Some(_) | None => Self::Normal,
        }
    }

    /// The coverage of a pixel the blurred shape covers by `blurred` and the sharp shape by
    /// `sharp`.
    pub(super) fn coverage(self, blurred: f32, sharp: f32) -> f32 {
        match self {
            Self::Normal => blurred,
            Self::Solid => blurred.max(sharp),
            Self::Outer => blurred * (1.0 - sharp),
            Self::Inner => blurred * sharp,
        }
    }
}

/// Whether `shadowBlurStyle` is drawn as the box asks. `None` for other properties.
pub(crate) fn support(values: &Values, property: &str) -> Option<Result<(), &'static str>> {
    if property != "shadowBlurStyle" {
        return None;
    }
    let inset = super::box_shadow::layers(values, 1.0, 1.0)
        .iter()
        .any(|shadow| shadow.inset);
    Some(if BlurStyle::of(values) != BlurStyle::Normal && inset {
        Err(INSET)
    } else {
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_style_keeps_its_side_of_the_outline() {
        // Inside the shape (sharp 1) the blur has 0.75; outside (sharp 0) it has 0.25.
        let inside = |style: BlurStyle| style.coverage(0.75, 1.0);
        let outside = |style: BlurStyle| style.coverage(0.25, 0.0);
        assert_eq!(
            (inside(BlurStyle::Normal), outside(BlurStyle::Normal)),
            (0.75, 0.25)
        );
        assert_eq!(
            (inside(BlurStyle::Solid), outside(BlurStyle::Solid)),
            (1.0, 0.25)
        );
        assert_eq!(
            (inside(BlurStyle::Outer), outside(BlurStyle::Outer)),
            (0.0, 0.25)
        );
        assert_eq!(
            (inside(BlurStyle::Inner), outside(BlurStyle::Inner)),
            (0.75, 0.0)
        );
    }
}
