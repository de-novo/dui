//! Pieces of glass that come and go in one container (SwiftUI's `glassEffectTransition`), as
//! measured with scripts/platforms/motion-host-shared/Glass.swift. A new piece starts from one that
//! was there before: from the one it covers by half, else out of the nearest within the spacing of
//! the container, else from its own place. One that goes takes the same way back to what is there
//! after it.
use super::outlines::box_of;
use super::table::{gap, gap_of, number_of};
use super::value::{
    count, given, is_known, keyword, length, moved, px, rec, scaled, transform, truth, way,
};
use super::{Cx, F, Read};
use crate::motion::solvers::Solver;

const UNKNOWN: &str = "The pieces of glass in the container are not known";
const NO_BOX: &str = "The box of a piece of glass is not known";
const DOWN: [&str; 4] = [
    "borderTopLeftRadiusY",
    "borderTopRightRadiusY",
    "borderBottomRightRadiusY",
    "borderBottomLeftRadiusY",
];

/// A piece with its node, its name and its box.
struct Piece<'a> {
    source: &'a F,
    sides: [f64; 4],
}
impl Piece<'_> {
    fn node(&self) -> Option<&F> {
        self.source.field("node")
    }
    fn rect(&self) -> F {
        let [x, y, width, height] = self.sides;
        rec! {"x" => x, "y" => y, "width" => width, "height" => height}
    }
    fn size(&self) -> [f64; 2] {
        [self.sides[2], self.sides[3]]
    }
}
fn known(source: &F) -> Read<Piece<'_>> {
    Ok(Piece {
        source,
        sides: box_of(Some(source), NO_BOX)?,
    })
}
fn has(pieces: &[Piece], node: Option<&F>) -> bool {
    pieces.iter().any(|piece| piece.node() == node)
}

/// The old piece that each new one starts from: in the order of the views the first that it covers
/// by half, or that covers it, and that no other has taken.
fn pairs<'a>(c: &Cx, before: &'a [Piece], after: &'a [Piece]) -> Read<Vec<[&'a Piece<'a>; 2]>> {
    let left = before.iter().filter(|p| !has(after, p.node()));
    let left = left.collect::<Vec<_>>();
    let fresh = after.iter().filter(|p| !has(before, p.node()));
    let fresh = fresh.collect::<Vec<_>>();
    let rects = |all: &[&Piece]| all.iter().map(|p| p.rect()).collect::<Vec<_>>();
    let indices = c.math.solve(
        Solver::GlassPairs,
        rec! {"before" => rects(&left), "after" => rects(&fresh)},
    )?;
    let taken = indices.items().iter().zip(&fresh).filter_map(|(at, one)| {
        let old = left.get(at.number()? as usize)?;
        Some([*one, *old])
    });
    Ok(taken.collect())
}

/// The keyframes of a value that is `away` and then as laid out.
fn framed(enters: bool, away: F, there: F) -> Vec<F> {
    if enters {
        way(away, there)
    } else {
        way(there, away)
    }
}
fn moves(keyframes: Vec<F>) -> F {
    rec! {"property" => "transform", "part" => "translate", "keyframes" => keyframes}
}
fn scales(enters: bool, scale: &F) -> F {
    let away = transform(vec![rec! {"scale" => scale}]);
    rec! {
        "property" => "transform",
        "part" => "scale",
        "keyframes" => framed(enters, away, scaled(1., 1.)),
    }
}
fn constant(property: &str, value: &str) -> F {
    rec! {"property" => property, "keyframes" => way(keyword(value), keyword(value))}
}

/// The glass has another size than the piece, whose content keeps its layout.
fn resized(enters: bool, size: [f64; 2], away: [f64; 2]) -> Option<F> {
    if size == away {
        return None;
    }
    let area = |[width, height]: [f64; 2]| {
        let cut = rec! {
            "x" => px(0.),
            "y" => px(0.),
            "width" => px(width),
            "height" => px(height),
        };
        rec! {"kind" => "clipShape", "clips" => [rec! {"shape" => rec!{"xywh" => cut}}]}
    };
    Some(rec! {
        "property" => "decorationArea",
        "keyframes" => framed(enters, area(away), area(size)),
    })
}

/// The sampler returns only the rows kept by the displacement bound.
fn scaled_piece(enters: bool, size: [f64; 2], away: &F) -> Vec<F> {
    let mut tracks = Vec::new();
    let at = |row: &F, i: usize| {
        let cell = row.items().get(i).and_then(F::number);
        cell.unwrap_or(f64::NAN)
    };
    if let Some(shift) = away.field("shift").filter(|v| truth(Some(v))) {
        let rows = shift.items().iter();
        let frames =
            rows.map(|row| rec! {"offset" => at(row, 0), "value" => moved(at(row, 1), at(row, 2))});
        tracks.push(moves(frames.collect()));
    }
    tracks.push(scales(enters, away.at("scale")));
    let other = ["width", "height"].map(|side| {
        let side = away.at("box").at(side).number();
        side.unwrap_or(f64::NAN)
    });
    tracks.extend(resized(enters, size, other));
    let track = |property: &str, rows: &F| {
        let frames = rows
            .items()
            .iter()
            .map(|row| rec! {"offset" => at(row, 0), "value" => length(at(row, 1), "px")})
            .collect::<Vec<_>>();
        rec! {"property" => property, "keyframes" => frames}
    };
    tracks.push(track("borderRadius", away.at("radius")));
    if let Some(vertical) = away.field("vertical").filter(|v| truth(Some(v))) {
        tracks.extend(DOWN.map(|property| track(property, vertical)));
    }
    tracks
}
fn faded(enters: bool) -> F {
    rec! {"property" => "opacity", "keyframes" => framed(enters, count(0.), count(1.))}
}

/// What is on the glass fades and gets sharp.
fn blurred(enters: bool, radius: Option<&F>, fades: bool) -> Vec<F> {
    let zero = F::numeric(0.);
    let blur = |value: Option<&F>| {
        let radius = rec! {"value" => value, "unit" => "px"};
        let blur = rec! {"kind" => "blur", "radius" => radius};
        rec! {"kind" => "filters", "operations" => [blur]}
    };
    let sharp = rec! {
        "property" => "filter",
        "keyframes" => framed(enters, blur(radius), blur(Some(&zero))),
    };
    let fade = fades.then(|| faded(enters));
    fade.into_iter().chain([sharp]).collect()
}

/// One piece becomes another: the glass is that of the new one, which starts from the box of the old
/// one. What lies on each keeps to the top left of the glass and is scaled around the middle of
/// its piece while one fades in and the other out.
fn becoming(rule: &F, enters: bool, one: &Piece, other: &Piece, content: &[F]) -> Read<Vec<F>> {
    let here = one.sides;
    let there = other.sides;
    let away = moved(there[0] - here[0], there[1] - here[1]);
    let place = moves(framed(enters, away, moved(0., 0.)));
    let mut tracks = vec![place];
    if enters {
        tracks.extend(resized(true, one.size(), other.size()));
    } else {
        tracks.push(constant("visibility", "hidden"));
    }
    let scale = super::value::coerced(rule.field("near"));
    let mut effects = vec![rec! {"tracks" => tracks}];
    for given in content {
        let own = known(given)?.sides;
        let toward =
            |i: usize| (here[i] + here[i + 2] / 2. - own[i] - own[i + 2] / 2.) * (1. - scale);
        let mut tracks = Vec::new();
        if !enters {
            tracks.push(constant("visibility", "visible"));
        }
        let away = moved(toward(0), toward(1));
        tracks.push(faded(enters));
        tracks.push(moves(framed(enters, away, moved(0., 0.))));
        tracks.push(scales(enters, &rec! {"x" => scale, "y" => scale}));
        effects.push(rec! {"node" => given.field("node"), "tracks" => tracks});
    }
    Ok(effects)
}

/// Pieces with the same identifiers (`glassEffectID`) in the same order are the same pieces, wherever
/// they are: none comes and none goes.
fn are_same(before: &[Piece], after: &[Piece]) -> bool {
    before.len() == after.len()
        && before.iter().zip(after).all(|(old, new)| {
            let id = old.source.field("id");
            id.is_some() && id == new.source.field("id")
        })
}

/// The effects of one phase. `glass` has the `node` of the piece, the boxes of all pieces of the
/// container `before` and `after` the change in the order of the views, each with its `node` and
/// where the source gives one its `id`, the `spacing` of the container, and `content`: the nodes that
/// lie on the piece, each with its box. Without a `cornerRadius` the piece is a capsule, the shape
/// of `glassEffect`.
pub(super) fn glass_effects(c: &Cx, rule: &F, phase: &str, context: &F) -> Read<Vec<F>> {
    let glass = context.at("glass");
    let (F::List(old), F::List(new)) = (glass.at("before"), glass.at("after")) else {
        return gap(UNKNOWN);
    };
    let node = glass.field("node");
    if !old
        .iter()
        .chain(new)
        .any(|piece| piece.field("node") == node)
    {
        return gap_of(NO_BOX, node);
    }
    let F::List(content) = glass.at("content") else {
        return gap("The nodes on the glass are not known");
    };
    if !content.iter().all(is_known) {
        return gap("The nodes on the glass are not known");
    }
    let enters = phase == "enter";
    // The pieces of the side that has this one are read first.
    let read = |list: &'_ [F]| -> Read<()> { list.iter().try_for_each(|p| known(p).map(|_| ())) };
    read(if enters { new } else { old })?;
    read(if enters { old } else { new })?;
    let before = old.iter().map(known).collect::<Read<Vec<_>>>()?;
    let after = new.iter().map(known).collect::<Read<Vec<_>>>()?;
    let (own, others) = if enters {
        (&after, &before)
    } else {
        (&before, &after)
    };
    let one = own.iter().find(|piece| piece.node() == node);
    let Some(one) = one.filter(|_| !has(others, node) && !are_same(&before, &after)) else {
        return Ok(vec![]);
    };
    let near = truth(rule.field("near"));
    let taken = if near {
        pairs(c, &before, &after)?
    } else {
        vec![]
    };
    let side = usize::from(!enters);
    let other = taken
        .iter()
        .find(|pair| pair[side].node() == node)
        .map(|pair| pair[1 - side]);
    if let Some(other) = other {
        return becoming(rule, enters, one, other, content);
    }
    let spacing = if near {
        let platform = context.string("platform").unwrap_or_default();
        let spacing = given(glass, "spacing").or_else(|| rule.field("spacing"));
        number_of(platform, spacing, "spacing")?
    } else {
        0.
    };
    let around = others.iter().filter(|_| near).map(Piece::rect);
    let away = c.math.solve(
        Solver::GlassSamples,
        rec! {
            "rule" => rule,
            "box" => one.rect(),
            "others" => around.collect::<Vec<_>>(),
            "spacing" => spacing,
            "phase" => phase,
            "radius" => context.field("cornerRadius").cloned().unwrap_or(F::Null),
        },
    )?;
    let is_near = truth(away.field("isNear"));
    let mut tracks = scaled_piece(enters, one.size(), &away);
    if !is_near {
        tracks.push(faded(enters));
    }
    let mut effects = vec![rec! {"tracks" => tracks}];
    effects.extend(content.iter().map(|given| {
        let tracks = blurred(enters, rule.field("blur"), is_near);
        rec! {"node" => given.field("node"), "tracks" => tracks}
    }));
    Ok(effects)
}
