//! Movements that go on when a finger lets go: simulations of the source, scroll views that run into
//! their edges, and pinches. The solvers choose the leg and sample the path; the spring of a leg is
//! read only where the movement comes to it.
use super::solved::{glow, opt_number, stretch};
use super::table::{Known, arguments_from, gap, gap_of, number_of, rule_of, scrolling};
use super::timing::timing_of;
use super::tracks::part_track;
use super::value::{coerced, given, is_node, named, rec, spelled, truth, way, with, without};
use super::{Cx, F, Read, scroll};
use crate::motion::solvers::sample;

pub(super) fn gesture(fact: &F) -> F {
    fact.field("trigger")
        .cloned()
        .unwrap_or_else(|| rec! {"kind" => "gesture"})
}
/// A number as the solvers read it, which have a word for one without end.
pub(super) fn observed(value: f64) -> F {
    if value == f64::INFINITY {
        F::Text("infinite".into())
    } else {
        F::numeric(value)
    }
}
pub(super) fn is_simulation(platform: &str, call: Option<&F>) -> Read<bool> {
    match call.and_then(|call| call.string("type")) {
        Some(name) => Ok(rule_of(platform, "simulations", name)?.is_some()),
        None => Ok(false),
    }
}

fn tolerance_of(platform: &str, tolerance: Option<&F>) -> Read<Option<F>> {
    let Some(tolerance) = tolerance.filter(|v| v.is_object()) else {
        return Ok(None);
    };
    let read = |name: &str| number_of(platform, tolerance.field(name), name);
    let frame = tolerance.has("frame").then(|| read("frame")).transpose()?;
    Ok(Some(rec! {
        "distance" => read("distance")?,
        "velocity" => read("velocity")?,
        "frame" => frame,
    }))
}
/// A bounce that stops before an edge does not need a spring. What is wrong with one is told only
/// if the movement comes to the way back.
fn spring_or_reason(c: &Cx, platform: &str, spec: Option<&F>) -> F {
    match timing_of(c, platform, spec) {
        Ok(run) => rec! {"spring" => run.at("timing").field("easing")},
        Err(reason) => rec! {"springError" => reason},
    }
}
fn movement_of(c: &Cx, platform: &str, call: Option<&F>) -> Read<F> {
    let name = call
        .filter(|call| is_node(Some(call)))
        .and_then(|call| call.field("type"));
    let rule = match name.and_then(F::text) {
        Some(name) => rule_of(platform, "simulations", name)?,
        None => None,
    };
    let Some(rule) = rule else {
        return gap_of("The simulation is not known", name);
    };
    let values = arguments_from(&rule, call.unwrap_or(&F::Null))?;
    let kind = rule.field("movement");
    let tolerance = tolerance_of(platform, values.field("tolerance"))?;
    let read = |field: &str| -> Read<F> {
        let value = values.field(field);
        if value.and_then(F::text) == Some("-infinite") {
            return Ok(F::Text("-infinite".into()));
        }
        number_of(platform, value, field).map(observed)
    };
    let kind_name = kind.and_then(F::text).unwrap_or_default();
    if kind_name == "clamped" {
        return Ok(rec! {
            "kind" => kind,
            "inner" => movement_of(c, platform, values.field("simulation"))?,
            "xMin" => read("xMin")?,
            "xMax" => read("xMax")?,
        });
    }
    if kind_name == "spring" {
        let path = rec! {
            "kind" => kind,
            "tolerance" => tolerance,
            "start" => read("start")?,
            "end" => read("end")?,
            "velocity" => read("velocity")?,
        };
        let spring = spring_or_reason(c, platform, values.field("spring"));
        return Ok(with(&path, spring));
    }
    let mut path = rec! {
        "kind" => kind,
        "tolerance" => tolerance,
        "position" => read("position")?,
        "velocity" => read("velocity")?,
    };
    if kind_name == "bouncing" {
        path.put("leadingExtent", read("leadingExtent")?);
        path.put("trailingExtent", read("trailingExtent")?);
        let spring = spring_or_reason(c, platform, values.field("spring"));
        path = with(&path, spring);
    }
    // Drag is irrelevant to a release that already starts past an edge.
    let drag = rec! {
        "platform" => platform,
        "drag" => values.field("drag"),
        "constantDeceleration" => values.field("constantDeceleration"),
    };
    Ok(with(&path, drag))
}
pub(super) fn simulated(c: &Cx, platform: &str, call: Option<&F>) -> Read<F> {
    let path = movement_of(c, platform, call)?;
    c.math.sample(sample::Action::Simulate, path)
}

/// The parts of a bar that a scroller pulled past its edge takes along.
pub(super) fn pulled_bar_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<Vec<F>> {
    let values = arguments_from(rule, fact)?;
    let role = fact.field("role");
    let effects = named(rule.at("pulled"), role.unwrap_or(&F::Null));
    let Some(effects) = effects.filter(|v| *v != &F::Null) else {
        return gap_of("The part of the bar is not known", role);
    };
    let modes = named(&values, rule.at("modes"));
    if super::value::is(modes, false) {
        return Ok(vec![]);
    }
    let spec = fact.field("spec").filter(|v| v.is_object());
    let spec = spec.or_gap("How the scroller comes back is known only in playback")?;
    let path = movement_of(c, platform, Some(spec))?;
    let sizes = fact.at("sizes");
    let runs = c.math.sample(
        sample::Action::Bar,
        rec! {
            "path" => path,
            "modes" => modes,
            "effects" => effects,
            "extent" => fact.field("extent"),
            "container" => sizes.at("container").field("width"),
            "content" => sizes.at("content").field("width"),
        },
    )?;
    let trigger = given(fact, "trigger").cloned();
    let trigger = rec! {"trigger" => trigger.unwrap_or_else(|| rec!{"kind" => "gesture"})};
    Ok(runs
        .items()
        .iter()
        .map(|run| with(&trigger, run.clone()))
        .collect())
}

/// The names of the effects that an effect wraps, down to one that the source does not tell.
fn chain_of(key: &str, value: Option<&F>) -> Vec<F> {
    let mut chain = Vec::new();
    let mut next = value;
    while let Some(value) = next.filter(|_| !key.is_empty()) {
        match value.field("type").filter(|name| name.text().is_some()) {
            Some(name) => chain.push(name.clone()),
            None if value == &F::Null => {
                chain.push(F::Null);
                break;
            }
            None => {
                chain.push(F::Bool(false));
                break;
            }
        }
        next = value.at("arguments").field(key);
    }
    chain
}
/// The effect of a scroll view that runs into its edge: the content stretches, or the edge glows.
pub(super) fn overscroll_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<Option<F>> {
    let values = arguments_from(rule, fact)?;
    let key = rule.at("effect");
    let shown = rule
        .at("shown")
        .pairs()
        .iter()
        .filter_map(|(side, key)| Some((side.clone(), named(&values, key)?.clone())));
    let impact = fact.field("impact").filter(|v| truth(Some(v)));
    let mut run = scrolling(
        scroll::Action::Overscroll,
        rec! {
            "rule" => rule,
            "apiLevel" => fact.field("apiLevel"),
            "chain" => chain_of(key.text().unwrap_or_default(), named(&values, key)),
            "direction" => named(&values, rule.at("direction")),
            "shown" => F::Record(shown.collect()),
            "impact" => impact.map(|impact| rec!{
                "side" => impact.field("side"),
                "velocity" => impact.field("velocity"),
                "length" => impact.field("length"),
                "pulled" => impact.field("pulled"),
            }),
        },
    )?;
    if !truth(Some(&run)) {
        return Ok(None);
    }
    if let Some(trigger) = fact.field("trigger") {
        run.put("trigger", trigger.clone());
    }
    match run.field("stretch").filter(|v| truth(Some(v))) {
        Some(moves) => stretch(c, moves, &run),
        None => glow(c, platform, rule, &values, &run),
    }
    .map(Some)
}

/// The content of a scroll view of UIKit that ran past its edge, or a pinch past its scales.
pub(super) fn bounce_motion(
    c: &Cx,
    platform: &str,
    rule: &F,
    values: &F,
    fact: &F,
) -> Read<Option<F>> {
    if let Some(pinch) = fact.field("pinch").filter(|v| truth(Some(v))) {
        return pinch_motion(c, platform, rule, values, pinch)
            .map(|run| Some(with(&rec! {"trigger" => gesture(fact)}, run)));
    }
    let impact = fact.field("impact").filter(|v| truth(Some(v)));
    let impact = impact.or_gap("The speed that the edge takes up is known only in playback")?;
    let mut input = rec! {};
    for key in ["side", "length", "pulled", "velocity", "isHeld", "fits"] {
        input.assign(key, impact.field(key));
    }
    for key in [
        "bounce",
        "bounces",
        "bouncesHorizontally",
        "bouncesVertically",
        "alwaysBounceHorizontal",
        "alwaysBounceVertical",
    ] {
        input.assign(key, values.field(key));
    }
    let run = c.math.sample(sample::Action::Bounce, input)?;
    if !truth(Some(&run)) {
        return Ok(None);
    }
    let unit = F::Text("px".into());
    let track = part_track(
        platform,
        &rec! {"part" => "translate"},
        run.at("frames").items(),
        Some(&unit),
    )?;
    Ok(Some(rec! {
        "trigger" => gesture(fact),
        "timing" => run.field("timing"),
        "tracks" => [track],
    }))
}
fn pinch_motion(c: &Cx, platform: &str, rule: &F, values: &F, pinch: &F) -> Read<F> {
    let run = c.math.sample(
        sample::Action::Pinch,
        rec! {
            "scale" => pinch.field("scale"),
            "drawn" => pinch.field("drawn"),
            "isHeld" => pinch.field("isHeld"),
            "smallest" => values.field("minimumZoomScale"),
            "largest" => values.field("maximumZoomScale"),
            "bounces" => values.field("bouncesZoom"),
        },
    )?;
    let (shown, goal) = (run.field("shown"), run.field("goal"));
    let timing = if goal == shown {
        rec! {"durationMs" => 0.}
    } else {
        let back = rec! {"zoomScale" => shown, "to" => goal};
        let spec = rec! {"type" => rule.field("zooms"), "arguments" => back};
        timing_of(c, platform, Some(&spec))?.at("timing").clone()
    };
    let track = part_track(
        platform,
        &rec! {"part" => "scale"},
        run.at("frames").items(),
        None,
    )?;
    Ok(rec! {
        "timing" => with(&timing, rec!{"fill" => "both"}),
        "tracks" => [track],
    })
}

/// The physics of the scroll view: the parent of the call, or the one of the platform.
fn physics_of(c: &Cx, fact: &F, rule: &F) -> Read<F> {
    let args = fact.at("arguments");
    let own = rec! {
        "type" => fact.field("call"),
        "arguments" => fact.field("arguments"),
        "unset" => fact.field("unset"),
    };
    let written = if rule.string("ballistic") == Some("parent") {
        named(args, rule.at("reads")).cloned()
    } else {
        Some(own)
    };
    if let Some(node) = written.filter(|node| is_node(Some(node))) {
        return Ok(node);
    }
    let platform = given(fact, "targetPlatform")
        .or_gap("The platform the application runs on chooses the physics of its scroll views")?;
    let name = F::Text(spelled(Some(platform)));
    let name = c.math.sample(sample::Action::PlatformPhysics, name)?;
    Ok(rec! {"type" => name})
}

/// The movement of the content after a fling, from one place to another or through keyframes.
pub(super) fn ballistic(c: &Cx, platform: &str, fact: &F, rule: &F) -> Read<F> {
    if !fact.has("velocity") {
        return gap("flingSpeed");
    }
    let from = fact.at("values").field("from").or_gap("startedValues")?;
    let extents = given(fact, "extents")
        .or_gap("The scroll extents of the view are a fact of its layout")?
        .items();
    let ratio = given(fact, "pixelRatio")
        .or_gap("The pixels of the screen decide how slow a fling may be and still move")?;
    let refresh = given(fact, "refreshRate")
        .or_gap("The frames of the screen decide where the content stops (Display.refreshRate)")?;
    let physics = physics_of(c, fact, rule)?;
    let name = physics.field("type");
    let Some(found) = rule_of(platform, "starts", &spelled(name))? else {
        return gap_of("The physics is not known", name);
    };
    if found.string("ballistic") == Some("parent") {
        let mut inner = with(fact, rec! {"call" => name});
        inner.assign("arguments", physics.field("arguments"));
        inner.assign("unset", physics.field("unset"));
        return ballistic(c, platform, &inner, &found);
    }
    if rule.string("ballistic") == Some("parent") && name == fact.field("call") {
        return gap_of("The physics is not known", name);
    }
    let number = |value: Option<&F>, name: &str| number_of(platform, value, name);
    let place = number(Some(from), "from")?;
    let velocity = number(fact.field("velocity"), "velocity")?;
    let leading = number(extents.first(), "minScrollExtent")?;
    let trailing = number(extents.get(1), "maxScrollExtent")?;
    let kind = found.string("ballistic").unwrap_or_default();
    let rate = given(physics.at("arguments"), "decelerationRate").map_or_else(
        || "ScrollDecelerationRate.normal".to_owned(),
        |rate| spelled(Some(rate)),
    );
    let leg = c.math.sample(
        sample::Action::Release,
        rec! {
            "kind" => kind,
            "type" => name,
            "place" => observed(place),
            "velocity" => observed(velocity),
            "low" => observed(leading),
            "high" => observed(trailing),
            "viewport" => (kind == "page").then(|| observed(coerced(fact.field("viewport")))),
            "ratio" => observed(number(Some(ratio), "devicePixelRatio")?),
            "refreshRate" => observed(number(Some(refresh), "refreshRate")?),
            "rate" => (kind == "bouncing").then_some(rate),
        },
    )?;
    let property = fact.field("input");
    match leg.string("kind") {
        Some("still") => {
            return Ok(rec! {
                "timing" => rec!{"durationMs" => 0., "fill" => "both"},
                "property" => property,
                "from" => place,
                "to" => place,
            });
        }
        Some("clamp") => return clamped(c, platform, property, (place, velocity), &leg),
        _ => {}
    }
    let spring = if truth(leg.field("rubber")) {
        given(&found, "rubberBand")
            .or_gap("The spring of the physics past its edges is not known")?
            .clone()
    } else {
        found.at("spring").clone()
    };
    let (kind, args) = if leg.string("kind") == Some("spring") {
        let args = rec! {
            "spring" => spring,
            "start" => place,
            "end" => leg.field("end"),
            "velocity" => leg.field("velocity"),
            "tolerance" => leg.field("tolerance"),
        };
        ("SpringSimulation", args)
    } else {
        let args = rec! {
            "position" => place,
            "velocity" => velocity,
            "leadingExtent" => leading,
            "trailingExtent" => trailing,
            "spring" => spring,
            "constantDeceleration" => leg.field("constantDeceleration"),
            "tolerance" => leg.field("tolerance"),
        };
        ("BouncingScrollSimulation", args)
    };
    let call = rec! {"type" => kind, "arguments" => args};
    let run = simulated(c, platform, Some(&call))?;
    Ok(rec! {
        "timing" => with(run.at("timing"), rec!{"fill" => "both"}),
        "property" => property,
        "frames" => run.field("frames"),
    })
}
/// A fling that stops where the content ends.
fn clamped(
    c: &Cx,
    platform: &str,
    property: Option<&F>,
    (place, velocity): (f64, f64),
    leg: &F,
) -> Read<F> {
    let args = rec! {"position" => place, "velocity" => velocity};
    let call = rec! {"type" => "ClampingScrollSimulation", "arguments" => args};
    let run = timing_of(c, platform, Some(&call))?;
    let timing = without(run.at("timing"), &["fill"]);
    let end = c.math.sample(
        sample::Action::ClampedEnd,
        rec! {
            "distance" => run.field("distance"),
            "place" => place,
            "bound" => leg.field("bound"),
            "easing" => timing.field("easing"),
        },
    )?;
    let iterations = (end != F::Null).then_some(end);
    let ends = way(place, place + opt_number(&run, "distance"));
    let at = |i: usize| ends.get(i).and_then(|frame| frame.field("value"));
    Ok(rec! {
        "timing" => with(&timing, rec!{"fill" => "both", "iterations" => iterations}),
        "property" => property,
        "from" => at(0),
        "to" => at(1),
    })
}
