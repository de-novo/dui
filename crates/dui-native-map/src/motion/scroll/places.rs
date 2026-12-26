//! ScrollView target and resize behavior measured by
//! scripts/platforms/uikit-motion-host/ScrollPlaces.swift.
use super::{F, Read, axis, number, prepare, text, timing};

const PLACE: &str = "The place and size of what scrolls are not known";
const POINT: &str = "The point is not known";

fn share(anchor: &F, along: &str) -> Read<f64> {
    if let Some(n) = anchor.number() {
        return Ok(n);
    }
    if anchor.is_object() {
        let value = anchor
            .field(along)
            .unwrap_or_else(|| anchor.at("arguments").at(along));
        return value.number().ok_or_else(|| POINT.into());
    }
    let name = anchor.text().ok_or(POINT)?.to_lowercase();
    let (first, last) = if along == "x" {
        ("leading", "trailing")
    } else {
        ("top", "bottom")
    };
    Ok(if name.contains(first) {
        0.
    } else if name.contains(last) {
        1.
    } else {
        0.5
    })
}

fn displacement(v: &F, along: &str) -> Read<f64> {
    let offset = v.at("offset").number().ok_or(PLACE)?;
    let viewport = v.at("viewport").number().ok_or(PLACE)?;
    let content = v.at("content").number().ok_or(PLACE)?;
    let room = |length: f64| (length - viewport).max(0.);
    let end = if let Some(target) = v.field("target") {
        let start = target.at("start").number().ok_or(PLACE)?;
        let last = start + target.at("size").number().ok_or(PLACE)? - viewport;
        // An oversized target without an anchor reveals its far end.
        let place = match v.field("anchor") {
            Some(anchor) => start + share(anchor, along)? * (last - start),
            None => offset.min(start).max(last),
        };
        place.max(0.).min(room(content))
    } else if let Some(holds) = v.field("holds")
        && !v
            .string("behavior")
            .is_some_and(|s| s.ends_with("disabled"))
    {
        let anchor = share(holds, along)?;
        // Only a view already at the anchor follows it through a resize.
        if (anchor * room(content) - offset).abs() < 0.5 {
            anchor * room(v.at("becomes").number().ok_or(PLACE)?)
        } else {
            offset
        }
    } else {
        offset
    };
    let moved = offset - end;
    moved
        .is_finite()
        .then_some(moved)
        .ok_or_else(|| PLACE.into())
}

pub(super) fn movement(v: &F) -> Read<F> {
    let along = axis(v).ok_or("A motion value is not known: axis")?;
    let moved = displacement(v, along)?;
    let frame = |offset, value| -> Read<F> {
        let part = prepare::Action::Part.read(&F::object([
            ("platform", v.at("platform").clone()),
            (
                "rule",
                F::object([("part", text("translate")), ("axis", text(along))]),
            ),
            ("unit", text("px")),
            ("value", number(value)),
        ]))?;
        Ok(F::object([
            ("offset", number(offset)),
            ("value", part),
            ("composition", text("accumulate")),
        ]))
    };
    let track = F::object([
        ("property", text("transform")),
        ("part", text("translate")),
        (
            "keyframes",
            F::List(vec![frame(0., 0.)?, frame(1., moved)?]),
        ),
    ]);
    Ok(F::object([
        ("trigger", F::object([("kind", text("change"))])),
        ("timing", timing(0.)),
        ("tracks", F::List(vec![track])),
    ]))
}
