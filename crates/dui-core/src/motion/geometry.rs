//! A box on its way from one place and size to another.

use crate::motion::cut::Window;
use crate::motion::interpolate::mix;
use crate::motion::kept::Kept;
use crate::motion::moment::{BoxChange, LaidOutBox};
use crate::motion::path;
use crate::motion::placement::{Placement, fitted};
use crate::motion::timing::Progress;
use crate::source_model::animation::{
    GeometryAnchor, GeometryChange, GeometryFraction, GeometryScale, GeometryTransition,
};
use crate::source_model::{Length, LengthUnit, StyleProperty as P, StyleValue as V};

/// Where the node of `change` is drawn `p` of the way. `laid` is the box that layout gives it
/// in this moment.
pub fn placement(
    transition: &GeometryTransition,
    change: &BoxChange,
    laid: Option<&LaidOutBox>,
    p: f64,
) -> Placement {
    let base = &base(transition, change, laid, p);
    let at = corner(transition, change, base, p);
    let Some(scaled) = &transition.scaled else {
        return Placement::onto(base, (1.0, 1.0), at);
    };
    let into = extent(transition, change, p);
    let (scale, rest) = fitted(scaled, (change.to.width, change.to.height), into);
    Placement::onto(base, scale, (at.0 + rest.0, at.1 + rest.1))
}

/// Where the corner of the changing box is `p` of the way. `base` is where layout puts it.
fn corner(
    transition: &GeometryTransition,
    change: &BoxChange,
    base: &LaidOutBox,
    p: f64,
) -> (f64, f64) {
    let to = match transition.changes {
        // A box that only resizes stays where its parent lays it out.
        GeometryChange::Size => base,
        GeometryChange::Position | GeometryChange::Both => &change.to,
    };
    let from = match transition.changes {
        GeometryChange::Size => *to,
        _ if transition.holds => *to,
        // A box that only moves has its final size all the way.
        GeometryChange::Position => LaidOutBox {
            width: to.width,
            height: to.height,
            ..change.from
        },
        GeometryChange::Both => change.from,
    };
    let at = frame(transition, &from, to, p);
    (at.x, at.y)
}

/// The changing box where it cuts its content, on the screen. `None` when it cuts nothing.
pub fn window(
    transition: &GeometryTransition,
    change: &BoxChange,
    laid: Option<&LaidOutBox>,
    progress: &Progress,
) -> Result<Option<LaidOutBox>, &'static str> {
    if !cuts(transition, progress) {
        return Ok(None);
    }
    if transition.anchor.is_some() {
        return Err("a box that opens from a point cuts only its own content");
    }
    let p = progress.value;
    let (x, y) = corner(transition, change, &base(transition, change, laid, p), p);
    let (width, height) = match transition.changes {
        GeometryChange::Position => (change.to.width, change.to.height),
        GeometryChange::Size | GeometryChange::Both => extent(transition, change, p),
    };
    Ok(Some(LaidOutBox {
        x,
        y,
        width,
        height,
    }))
}

/// Whether the changing box cuts its content. One that has arrived cuts nothing off any more,
/// unless it stays smaller.
fn cuts(transition: &GeometryTransition, progress: &Progress) -> bool {
    transition.clip && !(progress.ended && transition.to.is_none())
}

/// How the changing box cuts the content: at corners of these radii, or at square ones.
#[derive(Clone, Copy)]
pub struct Cut<'a> {
    pub radii: Option<&'a [Length; 4]>,
}

/// The cut in this moment. A box that has arrived still cuts what fades.
fn cut_now<'a>(
    transition: &'a GeometryTransition,
    progress: &Progress,
    fades: bool,
) -> Option<Cut<'a>> {
    if cuts(transition, progress) {
        let radii = transition.clip_radii.as_ref();
        return Some(Cut { radii });
    }
    (transition.clips_fading && fades).then_some(Cut { radii: None })
}

/// The final box of the node, moved to where layout puts it in this moment.
fn base(
    transition: &GeometryTransition,
    change: &BoxChange,
    laid: Option<&LaidOutBox>,
    p: f64,
) -> LaidOutBox {
    let Some(laid) = laid else { return change.to };
    // Margins that show the boxes around it less of the node have moved the node itself.
    let (left, top) = transition.anchor.map_or((0.0, 0.0), |anchor| {
        let size = extent(transition, change, p);
        let hidden = (change.to.width - size.0, change.to.height - size.1);
        (hidden.0 * anchor.x, hidden.1 * anchor.y)
    });
    LaidOutBox {
        x: laid.x + left,
        y: laid.y + top,
        ..change.to
    }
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

/// The style that gives the node its size at `progress`, while it `fades` or not. `own` are the
/// values the node has without the change.
pub fn size(
    transition: &GeometryTransition,
    change: &BoxChange,
    progress: &Progress,
    fades: bool,
    own: impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let p = progress.value;
    let clips = cut_now(transition, progress, fades);
    let mut styles = Vec::new();
    if transition.changes != GeometryChange::Position {
        let size = extent(transition, change, p);
        let full = (change.to.width, change.to.height);
        if let Some(anchor) = transition.anchor {
            return anchored(anchor, clips, size, full, own);
        }
        if let Some(scaled) = &transition.scaled {
            return drawn_at_scale(scaled, transition, clips, size, full, own);
        }
        if transition.keeps_content {
            return kept(transition, change, p).styles(transition, clips, &own);
        }
        if transition.keeps_place {
            styles = margins([0.0, size.0 - full.0, size.1 - full.1, 0.0], &own)?;
        }
        styles.extend(sized(size, &own));
    }
    if let Some(clip @ Cut { radii: Some(_) }) = clips {
        let size = match transition.changes {
            GeometryChange::Position => (change.to.width, change.to.height),
            GeometryChange::Size | GeometryChange::Both => extent(transition, change, p),
        };
        styles.push(clip.of_node([0.0; 4], size, (1.0, 1.0), own)?);
    } else if clips.is_some() {
        styles.extend([
            (P::OverflowX, keyword("clip")),
            (P::OverflowY, keyword("clip")),
        ]);
    }
    Ok(styles)
}

fn kept(transition: &GeometryTransition, change: &BoxChange, p: f64) -> Kept {
    Kept {
        now: extent(transition, change, p),
        before: extent(transition, change, 0.0),
        full: (change.to.width, change.to.height),
    }
}

/// The styles that give a box exactly this size, whatever the boxes around it leave for it.
pub fn sized(size: (f64, f64), own: &impl Fn(P) -> Option<V>) -> Vec<(P, V)> {
    let mut styles = vec![
        (P::Width, px(size.0)),
        (P::Height, px(size.1)),
        (P::BoxSizing, keyword("border-box")),
    ];
    let none = V::Number { value: 0.0 };
    let free = [
        (P::Grow, none.clone()),
        (P::Shrink, none),
        (P::FlexBasis, keyword("auto")),
        (P::MinWidth, keyword("auto")),
        (P::MinHeight, keyword("auto")),
        (P::MaxWidth, keyword("none")),
        (P::MaxHeight, keyword("none")),
    ];
    let differs = |(property, value): &(P, V)| own(*property).is_some_and(|own| own != *value);
    styles.extend(free.into_iter().filter(differs));
    styles
}

/// The full box, with margins that let the boxes around it see only the changing one.
fn anchored(
    anchor: GeometryAnchor,
    clips: Option<Cut<'_>>,
    size: (f64, f64),
    full: (f64, f64),
    own: impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let (across, down) = (full.0 - size.0, full.1 - size.1);
    let (left, top) = (across * anchor.x, down * anchor.y);
    let cuts = [top, across - left, down - top, left];
    let mut styles = margins(cuts, &own)?;
    if let Some(clip) = clips {
        styles.push(clip.of_node(cuts, size, (1.0, 1.0), own)?);
    }
    Ok(styles)
}

/// The full box, which [`placement`] draws at the scale of the changing one.
fn drawn_at_scale(
    scaled: &GeometryScale,
    transition: &GeometryTransition,
    clips: Option<Cut<'_>>,
    size: (f64, f64),
    full: (f64, f64),
    own: impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let mut styles = Vec::new();
    if !transition.keeps_place {
        styles = margins([0.0, full.0 - size.0, full.1 - size.1, 0.0], &own)?;
    }
    let (scale, rest) = fitted(scaled, full, size);
    let shown = scale.0 > 0.0 && scale.1 > 0.0;
    if let Some(clip) = clips.filter(|_| shown) {
        let (left, top) = (-rest.0 / scale.0, -rest.1 / scale.1);
        let cuts = [
            top,
            full.0 - size.0 / scale.0 - left,
            full.1 - size.1 / scale.1 - top,
            left,
        ];
        styles.push(clip.of_node(cuts, size, scale, own)?);
    }
    Ok(styles)
}

pub fn is_right_to_left(own: &impl Fn(P) -> Option<V>) -> bool {
    own(P::WritingDirection) == Some(keyword("rtl"))
}

/// The margins of a box that is `cuts` smaller for the boxes around it: at the top, the right,
/// the bottom and the left.
pub fn margins(
    [top, right, bottom, left]: [f64; 4],
    own: &impl Fn(P) -> Option<V>,
) -> Result<Vec<(P, V)>, &'static str> {
    let (start, end) = if is_right_to_left(own) {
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

impl Cut<'_> {
    /// The clip of the node that leaves `cuts` out, for a changing box of `size` in which it is
    /// drawn at `scale`.
    fn of_node(
        self,
        cuts: [f64; 4],
        size: (f64, f64),
        scale: (f64, f64),
        own: impl Fn(P) -> Option<V>,
    ) -> Result<(P, V), &'static str> {
        let window = Window {
            cuts,
            size,
            scale,
            radii: self.radii,
        };
        window.of_node(&own)
    }
}

/// The box of the node in the layout of this moment, whatever it is drawn at.
pub fn local(
    transition: &GeometryTransition,
    change: &BoxChange,
    laid: Option<&LaidOutBox>,
    progress: &Progress,
) -> LaidOutBox {
    let p = progress.value;
    let place = base(transition, change, laid, p);
    let full = transition.holds
        || transition.changes == GeometryChange::Position
        || transition.anchor.is_some()
        || transition.scaled.is_some();
    if full {
        return place;
    }
    let (width, height) = if transition.keeps_content {
        kept(transition, change, p).laid(cuts(transition, progress))
    } else {
        extent(transition, change, p)
    };
    LaidOutBox {
        width,
        height,
        ..place
    }
}

/// The point of the laid-out screen that transforms of a node with the box `place` turn around.
pub fn origin(
    place: &LaidOutBox,
    own: impl Fn(P) -> Option<V>,
) -> Result<(f64, f64), &'static str> {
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
        place.x + along(P::TransformOriginX, place.width)?,
        place.y + along(P::TransformOriginY, place.height)?,
    ))
}

pub fn px(value: f64) -> V {
    V::Length {
        value,
        unit: LengthUnit::Px,
    }
}

pub fn keyword(value: &str) -> V {
    V::Keyword {
        value: value.into(),
    }
}
