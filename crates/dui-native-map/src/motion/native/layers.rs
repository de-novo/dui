//! What Core Animation does with the values of an animation besides running through them: adds
//! them to those of the layer, builds one repetition on the one before, follows a path, and runs
//! several animations by the clock of a group (measured with scripts/platforms/uikit-motion-host).
use super::outlines::paced_frames;
use super::table::{gap, gap_at, prep};
use super::timing::{curve_of, curved, flipped};
use super::value::{given, is_known, last, named, rec, tail, truth, with, without};
use super::{F, Read, prepare};

const CURVES: &str =
    "A curve over keyframes that have curves of their own has no form in the model";
pub(super) fn hold() -> F {
    rec! {"kind" => "steps", "count" => 1., "position" => "jumpEnd"}
}

fn amounts(frames: &[F]) -> Vec<F> {
    frames
        .iter()
        .map(|frame| rec! {"value" => frame.field("value")})
        .collect()
}
fn moved(frames: &[F], values: &F) -> Vec<F> {
    let values = values.items();
    frames
        .iter()
        .enumerate()
        .map(|(i, frame)| {
            let mut frame = frame.clone();
            match values.get(i) {
                Some(F::Null) => {}
                value => frame.assign("value", value),
            }
            frame
        })
        .collect()
}

/// The input whose values are the numbers of an animation. A value function (`makes`) turns numbers
/// into a transform: those of `CAValueFunctionName.scaleX` are the values of `transform.scaleX`.
pub(super) fn made_input(input: Option<&F>, makes: Option<&F>) -> Read<Option<F>> {
    let Some(makes) = makes else {
        return Ok(input.cloned());
    };
    if input.and_then(F::text) != Some("transform") {
        return super::table::gap_of("A value function makes values of a transform only", input);
    }
    Ok(Some(F::Text(format!("transform.{}", last(Some(makes))))))
}

/// Places in the parent as distances from `place`, where layout puts the node by itself. An
/// additive value is a distance already.
pub(super) fn placed(
    frames: Vec<F>,
    place: Option<&F>,
    axis: Option<&F>,
    additive: bool,
) -> Read<Vec<F>> {
    if additive {
        return Ok(frames);
    }
    let values = prep(
        prepare::Action::Placed,
        rec! {"frames" => amounts(&frames), "place" => place, "axis" => axis},
    )?;
    Ok(moved(&frames, &values))
}
pub(super) fn added(frames: Vec<F>, rule: Option<&F>) -> Read<Vec<F>> {
    let scale = rule.and_then(|r| r.string("part")) == Some("scale");
    let inputs = if scale {
        amounts(&frames)
    } else {
        frames
            .iter()
            .map(|frame| rec! {"value" => frame.has("value").then_some(true)})
            .collect()
    };
    let values = prep(
        prepare::Action::Added,
        rec! {"frames" => inputs, "scale" => scale},
    )?;
    Ok(if truth(Some(&values)) {
        moved(&frames, &values)
    } else {
        frames
    })
}

/// The curve of a whole iteration on its keyframes.
fn eased(frames: &[F], easing: Option<&F>) -> Read<Vec<F>> {
    let Some(easing) = easing else {
        return Ok(frames.to_vec());
    };
    if easing.string("kind") == Some("spring") {
        return gap("A spring inside other repetitions has no length of its own");
    }
    match frames {
        [first, second] if !truth(first.field("easing")) => {
            Ok(vec![with(first, rec! {"easing" => easing}), second.clone()])
        }
        _ => gap(CURVES),
    }
}

/// The plan refers to the original values and curves by index. Only a cumulative repetition
/// needs the amounts themselves.
fn repeated(timing: &F, frames: &[F], group: Option<&F>) -> Read<(F, Vec<F>)> {
    let source = eased(frames, timing.field("easing"))?;
    let action = if group.is_some() {
        prepare::Action::Group
    } else {
        prepare::Action::Pile
    };
    let rows = source
        .iter()
        .map(|frame| {
            rec! {
                "offset" => frame.field("offset"),
                "value" => frame.field("value").filter(|_| group.is_none()),
            }
        })
        .collect::<Vec<_>>();
    let clock = rec! {
        "delayMs" => timing.field("delayMs"),
        "durationMs" => timing.field("durationMs"),
        "iterations" => timing.field("iterations"),
        "fill" => timing.field("fill"),
    };
    let plan = prep(
        action,
        rec! {
            "timing" => clock,
            "alternate" => truth(timing.field("direction")),
            "total" => group.and_then(|g| g.field("durationMs")),
            "frames" => rows,
        },
    )?;
    if plan == F::Null {
        return Ok((timing.clone(), frames.to_vec()));
    }
    let expanded = plan
        .at("frames")
        .items()
        .iter()
        .map(|row| {
            let index = row.at("index").number().unwrap_or_default() as usize;
            let frame = source.get(index).unwrap_or(&F::Null);
            let offset = row.field("offset");
            if let Some(held) = row.field("held") {
                let value = frame.field("value").filter(|_| truth(Some(held)));
                return rec! {"offset" => offset, "value" => value};
            }
            let value = if group.is_some() {
                frame.field("value")
            } else {
                row.field("value")
            };
            if !truth(row.field("back")) {
                let mut frame = frame.clone();
                frame.assign("offset", offset);
                frame.assign("value", value);
                return frame;
            }
            let curve = index
                .checked_sub(1)
                .and_then(|i| source.get(i))
                .and_then(|frame| frame.field("easing"))
                .filter(|curve| truth(Some(curve)));
            rec! {
                "offset" => offset,
                "value" => value,
                "easing" => curve.map(|curve| flipped(curve.clone())),
            }
        })
        .collect();
    if let Some(group) = group {
        return Ok((group.clone(), expanded));
    }
    let rest = without(
        timing,
        &[
            "iterations",
            "durationMs",
            "easing",
            "direction",
            "reverseEasing",
        ],
    );
    Ok((with(&rest, plan.at("timing").clone()), expanded))
}
pub(super) fn piled_up(timing: &F, frames: &[F]) -> Read<(F, Vec<F>)> {
    repeated(timing, frames, None)
}

/// The timing and keyframes of a child of a group, both on the clock of the group.
pub(super) fn grouped(timing: &F, frames: &[F], group: &F) -> Read<(F, Vec<F>)> {
    let easing = timing.field("easing").filter(|v| truth(Some(v)));
    let taken = truth(group.field("easing"));
    let once = timing
        .field("iterations")
        .is_none_or(|n| n.number() == Some(1.));
    let same = timing.at("durationMs").number() == group.at("durationMs").number();
    if !truth(timing.field("delayMs")) && once && !truth(timing.field("direction")) && same {
        if easing.is_some() && taken {
            return gap(CURVES);
        }
        let mut whole = group.clone();
        if let Some(easing) = easing {
            whole.put("easing", easing.clone());
        }
        return Ok((whole, frames.to_vec()));
    }
    if taken {
        return gap(CURVES);
    }
    repeated(timing, frames, Some(group))
}

/// The keyframes of a layer animation, and `smooth`, the weights where a spline joins them.
pub(super) fn layer_frames(platform: &str, rule: &F, values: &F) -> Read<F> {
    let read = |key: &str| named(values, rule.at(key));
    let Some(F::List(list)) = read("values") else {
        return gap("The keyframes are not known");
    };
    let mode = last(read("mode"));
    let mode = tail(&mode);
    if !["linear", "discrete", "paced", "cubic", "cubicPaced"].contains(&mode) {
        return gap_at("The calculation mode has no form in the model", mode);
    }
    let times = read("times").filter(|v| truth(Some(v)));
    if times.is_some_and(|times| !matches!(times, F::List(_))) {
        return gap("The keyframes are not known");
    }
    // A paced animation that has times runs by them.
    let paced = matches!(mode, "paced" | "cubicPaced") && times.is_none();
    let curves = read("curves").filter(|_| mode != "paced");
    let discrete = mode == "discrete";
    let linear = F::Text("linear".into());
    let each = |list: Option<&F>, i: usize| {
        list.and_then(|list| list.items().get(i))
            .filter(|v| is_known(v))
            .cloned()
    };
    let count = list.len() as f64;
    let mut frames = Vec::with_capacity(list.len() + 1);
    for (i, value) in list.iter().enumerate() {
        let easing = if i + 1 >= list.len() {
            None
        } else if discrete {
            Some(hold())
        } else {
            let curve = each(curves, i);
            curved(curve_of(platform, Some(curve.as_ref().unwrap_or(&linear)))?)
        };
        let share = i as f64 / if discrete { count } else { count - 1. };
        let offset = each(times, i).unwrap_or_else(|| F::numeric(share));
        let value = Some(value).filter(|v| is_known(v)).unwrap_or(&F::Null);
        frames.push(rec! {"offset" => offset, "value" => value, "easing" => easing});
    }
    if discrete
        && let (Some(frame), Some(value)) = (frames.last(), list.last())
        && frame.at("offset").number().is_some_and(|at| at < 1.)
    {
        frames.push(rec! {"offset" => 1., "value" => value});
    }
    let smooth = mode.starts_with("cubic").then(|| {
        let names = rule.at("weights").items();
        let weight = |i: usize| names.get(i).and_then(|name| named(values, name));
        rec! {"tension" => weight(0), "continuity" => weight(1), "bias" => weight(2)}
    });
    if paced {
        frames = paced_frames(frames)?;
    }
    Ok(rec! {"frames" => frames, "smooth" => smooth})
}

/// An animation that shows until it is removed after `end` seconds: the layer then has its own
/// value again. Measured with scripts/platforms/uikit-motion-host/Interrupted.swift.
pub(super) fn removed_after(animation: F, end: f64) -> Read<Vec<F>> {
    let timing = animation.at("timing");
    let delay = timing.at("delayMs").number().unwrap_or(0.);
    let duration = timing.at("durationMs").number().unwrap_or(f64::NAN);
    let fill = timing.string("fill").unwrap_or("none");
    let left = end * 1000. - delay;
    if left <= 0. {
        return Ok(vec![]);
    }
    let endless = timing.string("iterations") == Some("infinite");
    let iterations = timing.at("iterations").number().unwrap_or(1.);
    if endless || left < duration * iterations {
        let mut cut = without(timing, &["fill"]);
        if matches!(fill, "backwards" | "both") {
            cut.put("fill", F::Text("backwards".into()));
        }
        cut.put("iterations", F::numeric(left / duration));
        return Ok(vec![with(&animation, rec! {"timing" => cut})]);
    }
    if !matches!(fill, "forwards" | "both") {
        return Ok(vec![animation]);
    }
    let group = rec! {"durationMs" => delay + left};
    let tracks = animation
        .at("tracks")
        .items()
        .iter()
        .map(|track| {
            let (_, frames) = grouped(timing, track.at("keyframes").items(), &group)?;
            Ok(with(track, rec! {"keyframes" => frames}))
        })
        .collect::<Read<Vec<_>>>()?;
    Ok(vec![with(
        &animation,
        rec! {"timing" => group, "tracks" => tracks},
    )])
}

/// The fact with `given` put in for every `{ reads: name }`, a value of the platform that the
/// source reads, such as the time that a system gives its delegates.
pub(super) fn with_given(fact: &F) -> Read<F> {
    fn put(value: &F, from: &F) -> Read<F> {
        Ok(match value {
            F::List(items) => F::List(items.iter().map(|v| put(v, from)).collect::<Read<_>>()?),
            F::Record(fields) => {
                if let Some(name) = value.string("reads") {
                    return match given(from, name) {
                        Some(value) => Ok(value.clone()),
                        None => gap_at("Only the running application has the value", name),
                    };
                }
                F::Record(
                    fields
                        .iter()
                        .map(|(key, item)| Ok((key.clone(), put(item, from)?)))
                        .collect::<Read<_>>()?,
                )
            }
            F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => value.clone(),
        })
    }
    put(&without(fact, &["given"]), fact.at("given"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_removed_animation_is_cut_only_before_its_own_end() {
        let removed = |iterations: F, end: f64| {
            let timing = rec! {"delayMs" => 100., "durationMs" => 450., "iterations" => iterations};
            let animation = rec! {"timing" => timing};
            removed_after(animation.clone(), end)
                .map(|runs| (runs.first() != Some(&animation), runs))
        };
        assert!(matches!(removed(F::numeric(2.), 1.), Ok((false, _))));
        assert!(matches!(
            removed(F::Text("infinite".into()), 1.),
            Ok((true, _))
        ));
        assert_eq!(removed(F::numeric(2.), 0.1), Ok((true, vec![])));
    }
    #[test]
    fn a_child_keeps_its_frames_only_on_the_whole_clock_of_the_group() {
        let frames = super::super::value::way(1., 3.);
        let group = rec! {"durationMs" => 250.};
        let child = |timing: F| grouped(&timing, &frames, &group).map(|(_, frames)| frames);
        assert_eq!(child(group.clone()), Ok(frames.clone()));
        for other in [
            rec! {"durationMs" => 125., "iterations" => 2.},
            rec! {"durationMs" => 150., "delayMs" => 100.},
            rec! {"durationMs" => 125.},
        ] {
            assert_ne!(child(other.clone()), Ok(frames.clone()), "{other:?}");
        }
    }
}
