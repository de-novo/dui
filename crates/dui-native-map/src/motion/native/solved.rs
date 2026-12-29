//! Values and tracks that a solver gives as a whole.
use super::table::{Known, gap, gap_at, plan, prep, scrolling};
use super::value::{coerced, given, rec, spelled, truth, with};
use super::{Cx, F, Read, assembly, prepare, scroll};
use crate::motion::solvers::{Solver, sample};
use std::fmt::Write;

/// Explicit coordinate pairs are already resolved values of the SDK.
pub(super) fn point_of(value: Option<&F>, rtl: bool) -> Read<[f64; 2]> {
    let point = if let Some(F::List(sides)) = value {
        // No other value stands for a side.
        if sides.len() < 2 || sides.iter().any(|side| side.number().is_none()) {
            return gap("The point is not known");
        }
        value.cloned()
    } else {
        let value = match value {
            Some(record @ F::Record(_)) => record.clone(),
            other => F::Text(spelled(other)),
        };
        Some(prep(
            prepare::Action::Point,
            rec! {"value" => value, "rtl" => rtl},
        )?)
    };
    let at = |i: usize| {
        let items = point.as_ref().map(F::items).unwrap_or_default();
        items.get(i).map_or(f64::NAN, |n| coerced(Some(n)))
    };
    Ok([at(0), at(1)])
}
pub(super) fn stretch_filter(c: &Cx, axis: &str, strength: f64) -> Read<F> {
    c.math.sample(
        sample::Action::Filter,
        rec! {"axis" => axis, "strength" => strength},
    )
}

/// The frames and the clock of an effect that follows the scroll position. The plan names a
/// phase for each frame, whose value the fact has.
pub(super) fn scrolled(fact: &F) -> Read<F> {
    let mut run = scrolling(
        scroll::Action::Transition,
        rec! {
            "platform" => fact.field("platform"),
            "configuration" => fact.field("configuration"),
            "size" => fact.field("size"),
            "viewport" => fact.field("viewport"),
            "axis" => fact.field("axis"),
        },
    )?;
    let values = fact.field("values").filter(|values| values.is_object());
    let values = values.or_gap_at("A motion value is not known", "values")?;
    let frames = run
        .at("frames")
        .items()
        .iter()
        .map(|frame| {
            let value = values.field(frame.string("phase").unwrap_or_default());
            let mut row = rec! {"offset" => frame.field("offset"), "value" => value};
            for (key, item) in frame.pairs() {
                if !matches!(key.as_str(), "phase" | "offset") {
                    row.put(key, item.clone());
                }
            }
            row
        })
        .collect();
    run.put("frames", F::List(frames));
    Ok(run)
}

/// Only the durations of an animation and its children count.
fn durations(node: &F) -> F {
    rec! {
        "type" => node.field("type"),
        "arguments" => rec!{"duration" => node.at("arguments").field("duration")},
        "children" => node.field("children").map(|list| {
            list.items().iter().map(durations).collect::<Vec<_>>()
        }),
    }
}
/// The start offset of a child of a group with a layout animation.
pub(super) fn layout_start(platform: &str, controller: &F, place: &F, fact: &F) -> Read<F> {
    let zero = F::numeric(0.);
    let offset = given(fact.at("arguments"), "startOffset").unwrap_or(&zero);
    let start = plan(
        assembly::Action::LayoutStart,
        rec! {
            "platform" => platform,
            "controller" => controller,
            "place" => place,
            "animation" => durations(fact),
            "offset" => super::value::finite(Some(offset)),
        },
    )?;
    if let Some(start) = given(&start, "start") {
        return Ok(start.clone());
    }
    Ok(summed(start.at("wait"), offset))
}
/// The sum of two times. One that is written as a text joins the other.
pub(super) fn summed(base: &F, more: &F) -> F {
    if base.text().is_some() || more.text().is_some() {
        return F::Text(spelled(Some(base)) + &spelled(Some(more)));
    }
    F::numeric(coerced(Some(base)) + coerced(Some(more)))
}

/// Content that the application scrolls or that grows. Of targets and anchors only the
/// coordinates count.
pub(super) fn scroll_to(fact: &F, timing: Option<F>) -> Read<F> {
    let point = |value: Option<&F>| match value {
        Some(node @ F::Record(_)) => {
            let either = |key: &str| {
                given(node, key)
                    .or_else(|| node.at("arguments").field(key))
                    .cloned()
            };
            Some(rec! {"x" => either("x"), "y" => either("y")})
        }
        other => other.cloned(),
    };
    let args = fact.at("arguments");
    let target = fact
        .field("target")
        .filter(|v| truth(Some(v)))
        .map(|v| rec! {"start" => v.field("start"), "size" => v.field("size")});
    let mut moves = scrolling(
        scroll::Action::Move,
        rec! {
            "platform" => fact.field("platform"),
            "axis" => fact.field("axis"),
            "offset" => fact.field("offset"),
            "viewport" => fact.field("viewport"),
            "content" => fact.field("content"),
            "becomes" => fact.field("becomes"),
            "holds" => point(fact.field("holds")),
            "target" => target,
            "anchor" => point(given(args, "scrollTargetAnchor")),
            "behavior" => args.field("scrollContentOffsetAdjustmentBehavior"),
        },
    )?;
    if let Some(trigger) = fact.field("trigger") {
        moves.put("trigger", trigger.clone());
    }
    if let Some(timing) = timing {
        moves.put("timing", timing);
    }
    Ok(moves)
}

pub(super) fn spring_at(
    c: &Cx,
    spring: &F,
    place: f64,
    speed: f64,
    seconds: f64,
) -> Read<[f64; 2]> {
    let end = c.math.solve(
        Solver::At,
        rec! {"spring" => spring, "place" => place, "speed" => speed, "seconds" => seconds},
    )?;
    Ok(["place", "speed"].map(|key| end.at(key).number().unwrap_or(f64::NAN)))
}
pub(super) fn creeps(c: &Cx, spring: &F) -> Read<bool> {
    Ok(truth(Some(&c.math.solve(Solver::Creeps, spring.clone())?)))
}
pub(super) fn resting_after(c: &Cx, spring: &F, way: f64, speed: f64) -> Read<f64> {
    let seconds = c.math.solve(
        Solver::Resting,
        rec! {"spring" => spring, "way" => way, "speed" => speed},
    )?;
    Ok(seconds.number().unwrap_or(f64::NAN))
}
pub(super) fn thinned(c: &Cx, rows: &[Vec<f64>], seen: f64) -> Read<Vec<usize>> {
    let rows = rows.to_vec();
    let kept = c
        .math
        .solve(Solver::Thin, rec! {"rows" => rows, "seen" => seen})?;
    Ok(kept
        .items()
        .iter()
        .filter_map(F::number)
        .map(|n| n as usize)
        .collect())
}
pub(super) fn opt_number(v: &F, key: &str) -> f64 {
    v.at(key).number().unwrap_or(f64::NAN)
}

fn wire_share(share: f64) -> F {
    if share.is_finite() {
        F::numeric(share)
    } else {
        F::Text(spelled(Some(&F::numeric(share))))
    }
}
/// The host spells a double beyond the exact integers with all of its digits.
fn hexadecimal(value: f64) -> String {
    let bits = value.abs().to_bits();
    let power = (bits >> 52) as i64 - 1075;
    if power < 0 || !value.is_finite() {
        return format!("{:x}", value.abs() as u64);
    }
    let whole = u128::from(bits & ((1 << 52) - 1) | (1 << 52)) << (power % 4);
    let mut text = String::from(if value < 0. { "-" } else { "" });
    let _ = write!(text, "{whole:x}");
    text.extend(std::iter::repeat_n('0', (power / 4) as usize));
    text
}
fn faded_text(reply: &F, share: f64) -> F {
    reply.text().map_or_else(
        || {
            let prefix = reply.string("prefix").unwrap_or_default();
            F::Text(prefix.to_owned() + &hexadecimal(opt_number(reply, "alpha") * share))
        },
        |text| F::Text(text.to_owned()),
    )
}
fn rgba(color: Option<&F>, share: f64, what: &str, opaque: bool) -> Read<F> {
    let reply = prep(
        prepare::Action::Fade,
        rec! {
            "color" => spelled(color),
            "share" => wire_share(share),
            "what" => what,
            "opaque" => opaque,
        },
    )?;
    Ok(faded_text(&reply, share))
}
pub(super) fn faded(color: Option<&F>, share: f64, what: &str) -> Read<F> {
    rgba(color, share, what, false)
}
pub(super) fn opaque(color: Option<&F>, what: &str) -> Read<F> {
    rgba(color, 1., what, true)
}
pub(super) fn covering() -> F {
    prepare::effects::covering()
}

/// The glow of the edge that a scroll ran into.
pub(super) fn glow(c: &Cx, platform: &str, rule: &F, values: &F, fact: &F) -> Read<F> {
    let glow = rule.at("glow");
    let name = |key: &str| glow.string(key).unwrap_or_default();
    let color = opaque(values.field(name("color")), name("color"))?;
    let side = fact.field("side");
    let inset = side
        .and_then(F::text)
        .and_then(|side| given(values.at(name("inset")), side));
    let run = c.math.sample(
        sample::Action::Glow,
        rec! {
            "platform" => platform,
            "glow" => glow,
            "color" => color,
            "inset" => inset,
            "side" => side,
            "velocity" => fact.field("velocity"),
        },
    )?;
    Ok(with(&rec! {"trigger" => fact.field("trigger")}, run))
}
pub(super) fn stretch(c: &Cx, moves: &F, fact: &F) -> Read<F> {
    let run = c.math.sample(
        sample::Action::Stretch,
        rec! {
            "moves" => moves,
            "side" => fact.field("side"),
            "velocity" => fact.field("velocity"),
            "length" => fact.field("length"),
            "pulled" => fact.field("pulled"),
        },
    )?;
    Ok(with(&rec! {"trigger" => fact.field("trigger")}, run))
}

/// A veil over, under or beside the content that comes and goes with it.
pub(super) fn veil(rule: &F, values: &F, enters: bool) -> Read<F> {
    let places = rule.field("places").filter(|v| truth(Some(v)));
    let veil = rule.at("veil");
    let named = veil.text().is_none();
    let key = if named { veil.at("of") } else { veil };
    let shares = given(rule, "shares").map(F::items);
    let mut effect = prep(
        prepare::Action::Veil,
        rec! {
            "place" => rule.field("place"),
            "places" => places,
            "placeKey" => places.map(|p| spelled(super::value::named(values, p.at("of")))),
            "veil" => named.then_some(veil),
            "color" => spelled(super::value::named(values, key)),
            "shares" => shares.map(|list| {
                list.iter().map(|n| wire_share(coerced(Some(n)))).collect::<Vec<_>>()
            }),
            "enter" => enters,
            "fill" => rule.field("fill").filter(|v| truth(Some(v))),
        },
    )?;
    let part = with(effect.at("part"), rec! {"style" => covering()});
    effect.put("part", part);
    if let Some(shares) = shares {
        let track = effect.at("tracks").items().first().cloned();
        let mut track = track.or_gap("A motion value is not known")?;
        let frames = track
            .at("keyframes")
            .items()
            .iter()
            .enumerate()
            .map(|(i, frame)| {
                let share = coerced(shares.get(i));
                let value = faded_text(frame.at("value").at("value"), share);
                with(
                    frame,
                    rec! {"value" => with(frame.at("value"), rec!{"value" => value})},
                )
            })
            .collect();
        track.put("keyframes", F::List(frames));
        effect.put("tracks", F::List(vec![track]));
    }
    Ok(effect)
}

/// The momentum of a shared value, for the property that shows it.
pub(super) fn momentum(c: &Cx, fact: &F, rule: &F) -> Read<F> {
    let scalar = |key: &str| {
        fact.field(key).map(|value| {
            if value.number() == Some(f64::INFINITY) {
                F::Text("infinite".into())
            } else {
                value.clone()
            }
        })
    };
    let run = c.math.sample(
        sample::Action::SharedMomentum,
        rec! {
            "platform" => fact.field("platform"),
            "velocity" => scalar("velocity"),
            "frameMs" => scalar("frameMs"),
            "stiffness" => rule.field("stiffness"),
            "dampingRatio" => rule.field("dampingRatio"),
            "threshold" => rule.field("threshold"),
        },
    )?;
    Ok(rec! {
        "timing" => run.field("timing"),
        "property" => fact.field("input"),
        "frames" => run.field("frames"),
    })
}
/// The last axis or side of a dotted name in a table of the source.
pub(super) fn axis_of(value: Option<&F>) -> Read<&'static str> {
    match super::value::last(value).as_str() {
        "horizontal" => Ok("x"),
        "vertical" => Ok("y"),
        _ => gap_at("A motion value is not known", "axis"),
    }
}
