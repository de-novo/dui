//! A box on its way from one place and size to another.

use crate::motion::interpolate::mix;
use crate::motion::moment::{BoxChange, LaidOutBox};
use crate::motion::path;
use crate::source_model::animation::{
    GeometryAnchor, GeometryChange, GeometryFraction, GeometryTransition,
};
use crate::source_model::{
    ClipShape, ClipShapeClip, ClipShapeInset, ClipShapeInsets, ClipShapeReferenceBox, Length,
    LengthUnit, StyleProperty as P, StyleValue as V, TransformOperation, TranslateAxes,
    TranslateOperation,
};

/// How far a node is drawn from its laid-out place.
pub type Shift = (f64, f64);

/// Where the node of `change` stands `p` of the way, relative to its place in the layout.
pub fn shift(transition: &GeometryTransition, change: &BoxChange, p: f64) -> Shift {
    if transition.changes == GeometryChange::Size {
        return (0.0, 0.0);
    }
    let to = &change.to;
    // A box that only moves has its final size all the way.
    let from = LaidOutBox {
        width: to.width,
        height: to.height,
        ..change.from
    };
    let from = match transition.changes {
        GeometryChange::Position => from,
        GeometryChange::Both | GeometryChange::Size => change.from,
    };
    let at = frame(transition, &from, to, p);
    (at.x - to.x, at.y - to.y)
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
        if let Some(anchor) = transition.anchor {
            return anchored(anchor, transition.clip, size, &change.to, own);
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
    full: &LaidOutBox,
    own: impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let (across, down) = (full.width - size.0, full.height - size.1);
    let (left, top) = (across * anchor.x, down * anchor.y);
    let right_to_left = own(P::WritingDirection) == Some(keyword("rtl"));
    let (start, end) = if right_to_left {
        (P::MarginEnd, P::MarginStart)
    } else {
        (P::MarginStart, P::MarginEnd)
    };
    let hidden = [
        (P::MarginTop, top),
        (end, across - left),
        (P::MarginBottom, down - top),
        (start, left),
    ];
    let mut styles = Vec::new();
    for (property, cut) in hidden {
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
    if clip {
        if own(P::ClipShape).is_some_and(|value| value != keyword("none")) {
            return Err("a changing box cuts a node that has a clip of its own");
        }
        let edge = |(_, cut): (P, f64)| length(cut);
        let [top, right, bottom, left] = hidden.map(edge);
        styles.push((P::ClipShape, inset(top, right, bottom, left)));
    }
    Ok(styles)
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

/// The transform list `under` seen from a place `shift` away.
pub fn moved(shift: Shift, under: V) -> V {
    let V::Transforms { mut operations } = under else {
        return under;
    };
    operations.push(TransformOperation::Translate(TranslateOperation {
        translate: TranslateAxes {
            x: length(shift.0),
            y: length(shift.1),
            z: None,
        },
    }));
    V::Transforms { operations }
}
