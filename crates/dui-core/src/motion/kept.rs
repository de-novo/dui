//! A box whose content has the layout of its final size while the box itself changes.

use crate::motion::cut::Window;
use crate::motion::geometry::{Cut, is_right_to_left, margins, px, sized};
use crate::source_model::animation::GeometryTransition;
use crate::source_model::{LengthUnit, StyleProperty as P, StyleValue as V};

/// The sizes of such a box in one moment.
pub struct Kept {
    /// Of the changing box.
    pub now: (f64, f64),
    /// Of the box in the other state.
    pub before: (f64, f64),
    /// Of the final box, which is that of the content.
    pub full: (f64, f64),
}

impl Kept {
    /// The size that the box has in the layout: that of the content where the content is
    /// larger. One that cuts its content does not get smaller itself.
    pub fn laid(&self, cuts: bool) -> (f64, f64) {
        let least = if cuts { self.before } else { self.now };
        (least.0.max(self.full.0), least.1.max(self.full.1))
    }

    pub fn styles(
        &self,
        transition: &GeometryTransition,
        clip: Option<Cut<'_>>,
        own: &impl Fn(P) -> Option<V>,
    ) -> Result<Vec<(P, V)>, &'static str> {
        let cuts = clip.is_some();
        let laid = self.laid(cuts);
        let seen = if transition.keeps_place {
            self.full
        } else {
            self.now
        };
        let mut styles = margins([0.0, laid.0 - seen.0, laid.1 - seen.1, 0.0], own)?;
        styles.extend(sized(laid, own));
        let right = if is_right_to_left(own) {
            P::PaddingStart
        } else {
            P::PaddingEnd
        };
        for (property, more) in [
            (right, laid.0 - self.full.0),
            (P::PaddingBottom, laid.1 - self.full.1),
        ] {
            if more > 0.0 {
                styles.push((property, px(padding(property, own)? + more)));
            }
        }
        let (right, bottom) = (laid.0 - self.now.0, laid.1 - self.now.1);
        if right > 0.0 || bottom > 0.0 {
            let window = Window {
                cuts: [0.0, right, bottom, 0.0],
                size: self.now,
                scale: (1.0, 1.0),
                radii: clip.and_then(|clip| clip.radii),
            };
            if cuts {
                styles.push(window.of_node(own)?);
            } else {
                // The box is smaller than its content: it paints itself at its own size.
                styles.push((P::DecorationArea, window.area()));
                styles.extend(content_cut(&window, own)?);
            }
        }
        Ok(styles)
    }
}

/// What cuts the content at the changing box. A clip of all that the node paints would take its
/// shadow away, so a node that has one clips its overflow, at the corners of the window.
fn content_cut(
    window: &Window<'_>,
    own: &impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let is_none = |value: &V| {
        matches!(value, V::Keyword { value } if value == "none")
            || matches!(value, V::Length { value, .. } if *value == 0.0)
    };
    let casts = [P::BoxShadow, P::Elevation]
        .iter()
        .any(|shadow| own(*shadow).is_some_and(|value| !is_none(&value)));
    if !casts {
        return Ok(vec![window.of_node(own)?]);
    }
    let clip = || V::Keyword {
        value: "clip".to_owned(),
    };
    let radius = window
        .radius()
        .ok_or("a changing box with a shadow cuts its content at corners of different sizes")?;
    Ok(vec![
        (P::OverflowX, clip()),
        (P::OverflowY, clip()),
        (P::OverflowClipRadius, px(radius)),
    ])
}

fn padding(property: P, own: &impl Fn(P) -> Option<V>) -> Result<f64, &'static str> {
    match own(property) {
        None => Ok(0.0),
        Some(V::Length {
            value,
            unit: LengthUnit::Px,
        }) => Ok(value),
        Some(_) => Err("a padding of a changing box is not in pixels"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::Length;

    fn window(radii: Option<&[Length; 4]>) -> Window<'_> {
        Window {
            cuts: [0.0; 4],
            size: (60.0, 40.0),
            scale: (1.0, 1.0),
            radii,
        }
    }

    #[test]
    fn a_box_with_a_shadow_cuts_only_its_content_at_the_corners_of_the_window() {
        let raised = |property| (property == P::Elevation).then(|| px(4.0));
        let corner = |value, unit| Length { value, unit };
        let half = [(); 4].map(|()| corner(50.0, LengthUnit::Percent));
        let radius = |radii| {
            let styles = content_cut(&window(radii), &raised)?;
            Ok::<_, &str>(styles.last().cloned())
        };
        assert_eq!(radius(None), Ok(Some((P::OverflowClipRadius, px(0.0)))));
        assert_eq!(
            radius(Some(&half)),
            Ok(Some((P::OverflowClipRadius, px(20.0))))
        );
        let mut uneven = half.clone();
        uneven[2].value = 10.0;
        assert!(radius(Some(&uneven)).is_err());
        let flat = content_cut(&window(Some(&uneven)), &|_| None).expect("a clip");
        assert_eq!(flat[0].0, P::ClipShape);
    }
}
