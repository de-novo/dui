//! A box on its way from one place and size to another.

use crate::motion::interpolate::mix;
use crate::motion::moment::{BoxChange, LaidOutBox};
use crate::motion::path;
use crate::motion::placement::{Placement, fitted};
use crate::source_model::animation::{
    GeometryAnchor, GeometryChange, GeometryFraction, GeometryScale, GeometryTransition,
};
use crate::source_model::{
    ClipShape, ClipShapeClip, ClipShapeInset, ClipShapeInsets, ClipShapeReferenceBox, Length,
    LengthUnit, StyleProperty as P, StyleValue as V,
};

/// Where the node of `change` is drawn `p` of the way.
pub fn placement(transition: &GeometryTransition, change: &BoxChange, p: f64) -> Placement {
    let to = &change.to;
    let from = match transition.changes {
        GeometryChange::Size => *to,
        // A box that only moves has its final size all the way.
        GeometryChange::Position => LaidOutBox {
            width: to.width,
            height: to.height,
            ..change.from
        },
        GeometryChange::Both => change.from,
    };
    let at = frame(transition, &from, to, p);
    let Some(scaled) = &transition.scaled else {
        return Placement::onto(to, (1.0, 1.0), (at.x, at.y));
    };
    let into = extent(transition, change, p);
    let (scale, rest) = fitted(scaled, (to.width, to.height), into);
    Placement::onto(to, scale, (at.x + rest.0, at.y + rest.1))
}

/// The box between two others, `p` of the way.
fn frame(
    transition: &GeometryTransition,
    from: &LaidOutBox,
    to: &LaidOutBox,
    p: f64,
) -> LaidOutBox {
    if let Some(way) = &transition.path {
        return path::frame(way, from, to, p);
    }
    LaidOutBox {
        x: mix(from.x, to.x, p),
        y: mix(from.y, to.y, p),
        width: mix(from.width, to.width, p),
        height: mix(from.height, to.height, p),
    }
}

/// The width and height of the changing box `p` of the way.
fn extent(transition: &GeometryTransition, change: &BoxChange, p: f64) -> (f64, f64) {
    let part = |fraction: Option<GeometryFraction>, other: &LaidOutBox| match fraction {
        Some(part) => LaidOutBox {
            width: change.to.width * part.width,
            height: change.to.height * part.height,
            ..*other
        },
        None => *other,
    };
    let from = part(transition.from, &change.from);
    let to = part(transition.to, &change.to);
    let at = frame(transition, &from, &to, p);
    (at.width.max(0.0), at.height.max(0.0))
}

/// The style that gives the node its size `p` of the way. `own` are the values the node has
/// without the change.
pub fn size(
    transition: &GeometryTransition,
    change: &BoxChange,
    p: f64,
    own: impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let mut styles = Vec::new();
    if transition.changes != GeometryChange::Position {
        let size = extent(transition, change, p);
        let full = (change.to.width, change.to.height);
        if let Some(anchor) = transition.anchor {
            return anchored(anchor, transition.clip, size, full, own);
        }
        if let Some(scaled) = &transition.scaled {
            return drawn_at_scale(scaled, transition, size, full, own);
        }
        if transition.keeps_place {
            styles = margins([0.0, size.0 - full.0, size.1 - full.1, 0.0], &own)?;
        }
        styles.extend([
            (P::Width, px(size.0)),
            (P::Height, px(size.1)),
            (P::BoxSizing, keyword("border-box")),
        ]);
    }
    if transition.clip {
        styles.extend([
            (P::OverflowX, keyword("clip")),
            (P::OverflowY, keyword("clip")),
        ]);
    }
    Ok(styles)
}

/// The full box, with margins that let the boxes around it see only the changing one.
fn anchored(
    anchor: GeometryAnchor,
    clip: bool,
    size: (f64, f64),
    full: (f64, f64),
    own: impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let (across, down) = (full.0 - size.0, full.1 - size.1);
    let (left, top) = (across * anchor.x, down * anchor.y);
    let cuts = [top, across - left, down - top, left];
    let mut styles = margins(cuts, &own)?;
    if clip {
        styles.push(cut(cuts, own)?);
    }
    Ok(styles)
}

/// The full box, which [`placement`] draws at the scale of the changing one.
fn drawn_at_scale(
    scaled: &GeometryScale,
    transition: &GeometryTransition,
    size: (f64, f64),
    full: (f64, f64),
    own: impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let mut styles = Vec::new();
    if !transition.keeps_place {
        styles = margins([0.0, full.0 - size.0, full.1 - size.1, 0.0], &own)?;
    }
    let (scale, rest) = fitted(scaled, full, size);
    if transition.clip && scale.0 > 0.0 && scale.1 > 0.0 {
        let (left, top) = (-rest.0 / scale.0, -rest.1 / scale.1);
        let cuts = [
            top,
            full.0 - size.0 / scale.0 - left,
            full.1 - size.1 / scale.1 - top,
            left,
        ];
        styles.push(cut(cuts, own)?);
    }
    Ok(styles)
}

/// The margins of a box that is `cuts` smaller for the boxes around it: at the top, the right,
/// the bottom and the left.
fn margins(
    [top, right, bottom, left]: [f64; 4],
    own: &impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let right_to_left = own(P::WritingDirection) == Some(keyword("rtl"));
    let (start, end) = if right_to_left {
        (P::MarginEnd, P::MarginStart)
    } else {
        (P::MarginStart, P::MarginEnd)
    };
    let mut styles = Vec::new();
    for (property, cut) in [
        (P::MarginTop, top),
        (end, right),
        (P::MarginBottom, bottom),
        (start, left),
    ] {
        let margin = match own(property) {
            None => 0.0,
            Some(V::Length {
                value,
                unit: LengthUnit::Px,
            }) => value,
            Some(_) => return Err("a margin of a changing box is not in pixels"),
        };
        styles.push((property, px(margin - cut)));
    }
    Ok(styles)
}

/// A clip that takes `cuts` from the border box.
fn cut(cuts: [f64; 4], own: impl Fn(P) -> Option<V>) -> Result<(P, V), &'static str> {
    if own(P::ClipShape).is_some_and(|value| value != keyword("none")) {
        return Err("a changing box cuts a node that has a clip of its own");
    }
    let [top, right, bottom, left] = cuts.map(length);
    Ok((P::ClipShape, inset(top, right, bottom, left)))
}

/// The point of the laid-out screen that transforms of the node turn around.
pub fn origin(
    transition: &GeometryTransition,
    change: &BoxChange,
    p: f64,
    own: impl Fn(P) -> Option<V>,
) -> Result<(f64, f64), &'static str> {
    let place = &change.to;
    let full = transition.changes == GeometryChange::Position
        || transition.anchor.is_some()
        || transition.scaled.is_some();
    let size = if full {
        (place.width, place.height)
    } else {
        extent(transition, change, p)
    };
    let along = |property, size: f64| match own(property) {
        None => Ok(size / 2.0),
        Some(V::Length {
            value,
            unit: LengthUnit::Percent,
        }) => Ok(value / 100.0 * size),
        Some(V::Length {
            value,
            unit: LengthUnit::Px,
        }) => Ok(value),
        Some(_) => Err("the transform origin of a changing box is not known"),
    };
    Ok((
        place.x + along(P::TransformOriginX, size.0)?,
        place.y + along(P::TransformOriginY, size.1)?,
    ))
}

fn inset(top: Length, right: Length, bottom: Length, left: Length) -> V {
    V::ClipShape {
        clips: vec![ClipShapeClip {
            shape: ClipShape::Inset(ClipShapeInset {
                inset: ClipShapeInsets {
                    top: top.into(),
                    right: right.into(),
                    bottom: bottom.into(),
                    left: left.into(),
                    round: None,
                },
            }),
            reference_box: Some(ClipShapeReferenceBox::BorderBox),
        }],
    }
}

fn length(value: f64) -> Length {
    Length {
        value,
        unit: LengthUnit::Px,
    }
}

fn px(value: f64) -> V {
    V::Length {
        value,
        unit: LengthUnit::Px,
    }
}

fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.into(),
    }
}
