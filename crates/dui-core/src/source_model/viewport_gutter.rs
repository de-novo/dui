//! The room that a page keeps free for the scrollbar of its viewport.
//!
//! Expansion leaves it out of the lengths it resolves and layout out of the boxes it places.
//! Both ask [`ViewportGutter::of`], so that `100vw` and a box of the whole width agree.

use super::{ScrollbarEnvironment, ScrollbarType};

/// The space that a scrollbar takes from the content, in CSS pixels, or why it is not proven.
///
/// `width` is the keyword of `scrollbarWidth`, `None` where it is not proven. `own` is the
/// thickness that a style gives its scrollbars itself (`scrollbarThickness`).
pub fn scrollbar_space(
    environment: Option<ScrollbarEnvironment>,
    width: Option<&str>,
    own: Option<f64>,
) -> Result<f64, &'static str> {
    let thin = match width {
        Some("none") => return Ok(0.0),
        Some("auto" | "initial" | "unset") => false,
        Some("thin") => true,
        _ => return Err("scrollbarWidth: used width keyword is not proven"),
    };
    let environment =
        environment.ok_or("scrollbarWidth: scrollbar type is not proven by the environment")?;
    if environment.kind == ScrollbarType::Overlay {
        return Ok(0.0);
    }
    if let Some(own) = own {
        return Ok(own);
    }
    let (thickness, unproven) = if thin {
        (
            environment.thin_thickness,
            "scrollbarWidth: classic thin scrollbar thickness is not proven by the environment",
        )
    } else {
        (
            environment.auto_thickness,
            "scrollbarWidth: classic auto scrollbar thickness is not proven by the environment",
        )
    };
    thickness
        .filter(|value| value.is_finite() && *value > 0.0)
        .ok_or(unproven)
}

/// What the root element of a page says about the scrollbar of its viewport. A keyword is
/// `None` where it is not proven, and `auto` where nothing declares it.
#[derive(Clone, Copy, Debug)]
pub struct AskedGutter<'a> {
    /// `scrollbarGutter`.
    pub gutter: Option<&'a str>,
    /// `scrollbarWidth`.
    pub width: Option<&'a str>,
    /// `scrollbarThickness`, in CSS pixels.
    pub own_thickness: Option<f64>,
    /// The writing mode is proven to be horizontal.
    pub horizontal: bool,
}

/// The space that the gutter of the viewport takes at each side, in CSS pixels.
///
/// `scrollbarGutter` of the root element applies to the viewport and not to its own box (CSS
/// Overflow 3 §3.3), and the viewport scrolls whatever the root's overflow is. The gutter makes
/// the containing block of the page narrower, and with it the viewport units (CSS Values 4
/// §6.1.2.1), but not the width that media conditions ask for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewportGutter {
    pub left: f64,
    pub right: f64,
    /// Why its thickness is not proven. It then takes no space.
    pub reasons: Vec<&'static str>,
}

impl ViewportGutter {
    /// None where the root asks for no gutter, or where scrollbars take no space
    /// (CSS Overflow 3 §3.3).
    pub fn of(asked: AskedGutter<'_>, environment: Option<ScrollbarEnvironment>) -> Option<Self> {
        let both = match asked.gutter {
            Some("auto" | "initial" | "unset") => return None,
            Some("stable") => Some(false),
            Some("stable both-edges") => Some(true),
            _ => None,
        };
        let space = scrollbar_space(environment, asked.width, asked.own_thickness);
        if space == Ok(0.0) {
            return None;
        }
        let reasons: Vec<_> = [
            space.err(),
            both.is_none()
                .then_some("scrollbarGutter: the gutter of the viewport is not proven"),
            (!asked.horizontal).then_some(
                "scrollbarWidth: scrollbar edges in non-horizontal writing mode are not proven",
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !reasons.is_empty() {
            return Some(Self {
                reasons,
                ..Self::default()
            });
        }
        let thickness = space.unwrap_or_default();
        // Chrome 159 keeps the scrollbar of a page on the right in both directions.
        Some(Self {
            left: if both == Some(true) { thickness } else { 0.0 },
            right: thickness,
            reasons,
        })
    }

    /// The width that viewport units leave out (CSS Values 4 §6.1.2.1).
    pub fn width(&self) -> f64 {
        self.left + self.right
    }
}
