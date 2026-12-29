//! SwiftUI scrollTransition. Only a phase name crosses the boundary for
//! each value, so objects shared between keyframes stay shared.
use super::{F, Read, arguments, axis, curves, gap, number, rule, text, timing};

fn name(value: &F) -> &str {
    let raw = value
        .string("type")
        .or_else(|| value.text())
        .unwrap_or("undefined");
    raw.strip_prefix('.').unwrap_or(raw)
}

fn bound(entry: &F, node: &F) -> Read<F> {
    let mut values = arguments::resolve(entry, node.at("arguments"))?;
    // An explicit undefined suppresses a rule default.
    for key in node.at("unset").items().iter().filter_map(F::text) {
        values.assign(entry.at("rename").string(key).unwrap_or(key), None);
    }
    Ok(values)
}

fn way(platform: &str, mut threshold: F, size: f64, viewport: f64) -> Read<f64> {
    let mut more = 0.;
    loop {
        let key = name(&threshold);
        let entry = rule(platform, "thresholds", key)?
            .ok_or_else(|| gap("The threshold is not known", key))?;
        let values = bound(&entry, &threshold)?;
        if let Some(share) = entry.at("share").number() {
            return Ok(share);
        }
        if let Some(inset) = entry.string("inset") {
            more += values
                .at(inset)
                .number()
                .ok_or("The inset of the threshold is not known")?;
            threshold = values.at(entry.string("of").unwrap_or_default()).clone();
            continue;
        }
        let value = values.at(entry.string("visible").unwrap_or_default());
        let visible = value
            .number()
            .filter(|n| (0.0..=1.0).contains(n))
            .ok_or_else(|| {
                let detail = value
                    .text()
                    .map(str::to_owned)
                    .or_else(|| value.number().map(|n| n.to_string()));
                gap(
                    "The threshold is not known",
                    detail.as_deref().unwrap_or("undefined"),
                )
            })?;
        return Ok((visible * size + more) / (size + viewport));
    }
}

fn frame(offset: f64, phase: &str, easing: Option<F>) -> F {
    let mut frame = F::object([("offset", number(offset)), ("phase", text(phase))]);
    if let Some(curve) = easing
        && curve.string("kind") != Some("linear")
    {
        frame.put("easing", curve);
    }
    frame
}

pub(super) fn transition(v: &F) -> Read<F> {
    let platform = v.string("platform").unwrap_or_default();
    let config = v.at("configuration");
    let entry =
        rule(platform, "scrolls", name(config))?.ok_or("The scroll transition is not known")?;
    if let Some(reason) = entry.string("open") {
        return Err(gap(reason, ""));
    }
    let size = |key| {
        v.at(key)
            .number()
            .filter(|n| *n > 0.)
            .ok_or("The sizes of the element and of its scroll view are not known")
    };
    let (size, viewport) = (size("size")?, size("viewport")?);
    let values = bound(&entry, config)?;
    let threshold = values.at(entry.string("threshold").unwrap_or_default());
    let way = way(platform, threshold.clone(), size, viewport)?;
    if way > 0.5 {
        return Err(
            "An element that leaves the view before it is all there has no measured phase".into(),
        );
    }
    let along = axis(v).ok_or_else(|| {
        gap(
            "The axis is not known",
            v.string("axis").unwrap_or_default(),
        )
    })?;
    let frames = if way <= 0. {
        // With no entry phase even the easing is unused.
        vec![
            frame(0., "bottomTrailing", None),
            frame(1., "bottomTrailing", None),
        ]
    } else {
        let easing = curves::read(
            platform,
            values.at(entry.string("easing").unwrap_or_default()),
            0,
        )?;
        vec![
            frame(0., "bottomTrailing", Some(easing.clone())),
            frame(way, "identity", None),
            frame(1. - way, "identity", Some(curves::flipped(easing))),
            frame(1., "topLeading", None),
        ]
    };
    Ok(F::object([
        (
            "timeline",
            F::object([("kind", text("view")), ("axis", text(along))]),
        ),
        ("timing", timing(1000.)),
        ("frames", F::List(frames)),
    ]))
}
