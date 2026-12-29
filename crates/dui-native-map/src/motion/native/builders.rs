//! Transitions that the application builds from the framework's own transition widgets, such as
//! a `transitionBuilder` that returns `FadeTransition(opacity: animation, child: child)`. The
//! fact gives the returned widgets as calls: `"animation"` is the animation that the builder
//! receives, `"child"` its child, and a `Tween` or `CurvedAnimation` names its `parent`.
use super::table::{Known, arguments_from, call_of, gap_of, prep, rule_of};
use super::timing::{change_timing, curve_of, curved, flipped};
use super::transitions::transition_effects;
use super::value::{coerced, is_node, last, named, rec, spelled, truth, with, without};
use super::{Cx, F, Read, filled, prepare};

/// The values that the builder's animation runs through and the curves it puts on the
/// animation it receives.
#[derive(Clone)]
struct Run {
    begin: F,
    end: F,
    curve: Option<F>,
    back: Option<F>,
}
fn rule_for(platform: &str, group: &str, node: Option<&F>) -> Read<F> {
    let name = node
        .filter(|node| is_node(Some(node)))
        .and_then(|node| node.field("type"));
    let rule = match name.and_then(F::text) {
        Some(name) => rule_of(platform, group, name)?,
        None => None,
    };
    rule.map_or_else(|| gap_of("builder", name), Ok)
}
fn run_of(platform: &str, value: Option<&F>) -> Read<Run> {
    if value.and_then(F::text) == Some("animation") {
        return Ok(Run {
            begin: F::numeric(0.),
            end: F::numeric(1.),
            curve: None,
            back: None,
        });
    }
    let rule = rule_for(platform, "drives", value)?;
    let node = value.unwrap_or(&F::Null);
    let name = node.field("type");
    let values = arguments_from(&rule, node)?;
    let read = |key: &str| named(&values, rule.at(key));
    let parent = run_of(platform, read("of"))?;
    if truth(rule.field("curve")) {
        if parent.curve.is_some() {
            return gap_of("builder", name);
        }
        let curve = read("curve");
        let back = read("reverse").filter(|v| *v != &F::Null).or(curve);
        return Ok(Run {
            curve: curve.cloned(),
            back: back.cloned(),
            ..parent
        });
    }
    let (Some(begin), Some(end)) = (read("begin"), read("end")) else {
        return gap_of("A motion value is not known", name);
    };
    if parent.begin.number() != Some(0.) || parent.end.number() != Some(1.) {
        return gap_of("builder", name);
    }
    Ok(Run {
        begin: begin.clone(),
        end: end.clone(),
        ..parent
    })
}

struct Layer {
    rule: F,
    values: F,
    run: Run,
}
/// The framework transitions of a built tree from the outside in, each with its run.
fn layers_of(platform: &str, built: Option<&F>) -> Read<Vec<Layer>> {
    let mut layers = Vec::new();
    let mut next = built;
    while let Some(built) = next.filter(|v| v.text() != Some("child")) {
        let known = rule_for(platform, "builders", Some(built))?;
        let args = built.at("arguments");
        let own = with(built, rec! {"arguments" => without(args, &["child"])});
        let values = arguments_from(&known, &own)?;
        let by = known.field("by").filter(|v| truth(Some(v)));
        let way = by.map(|by| known.at("ways").at(&last(named(&values, by))).clone());
        let run = run_of(platform, named(&values, known.at("value")))?;
        layers.push(Layer {
            rule: with(&known, way.unwrap_or_else(|| rec! {})),
            values,
            run,
        });
        next = args.field("child");
    }
    Ok(layers)
}

/// One layer in one phase: the transition of the table that does the same, and the curve.
fn effects_of(
    c: &Cx,
    layer: &Layer,
    phase: &str,
    forwards: bool,
    context: &F,
) -> Read<Vec<(F, Option<F>)>> {
    let Layer { rule, values, run } = layer;
    let platform = context.string("platform").unwrap_or_default();
    // On the way out the animation runs back, unless the builder has one of its own for it.
    let (far, rest) = if forwards {
        (&run.end, &run.begin)
    } else {
        (&run.begin, &run.end)
    };
    let whole = rest
        .number()
        .is_some_and(|n| n.is_finite() && n.fract() == 0.);
    let equal =
        rule.string("rest") != Some("whole") && spelled(rule.field("rest")) == spelled(Some(rest));
    let kind = prep(
        prepare::Action::BuilderEnd,
        rec! {"rule" => rule, "integer" => whole, "equal" => equal},
    )?;
    let end = match kind.text() {
        Some("turns") => F::numeric(coerced(Some(far)) - coerced(Some(rest))),
        Some("share") => rec! {"fraction" => far},
        _ => far.clone(),
    };
    let mut args = vec![(rule.string("as").unwrap_or_default().to_owned(), Some(end))];
    for name in rule.at("with").items().iter().filter_map(F::text) {
        args.push((name.to_owned(), values.field(name).cloned()));
    }
    let call = call_of(rule.field(phase), args);
    let effects = transition_effects(c, platform, Some(&call), context)?;
    let back = phase == "exit" && !forwards;
    let curve = if run.curve.is_none() {
        None
    } else {
        let curve = curve_of(platform, if back { &run.back } else { &run.curve }.as_ref())?;
        curved(if back { flipped(curve) } else { curve })
    };
    Ok(effects
        .into_iter()
        .map(|effect| (effect, curve.clone()))
        .collect())
}

/// The curve of the builder runs over the one of the animation that it receives.
fn with_curve(effect: F, curve: Option<F>, timing: &F) -> Read<F> {
    let mut effect = effect;
    let Some(curve) = curve else {
        effect.put("timing", timing.clone());
        return Ok(effect);
    };
    let linear = timing
        .field("easing")
        .is_none_or(|easing| easing.string("kind") == Some("linear"));
    if linear {
        effect.put("timing", with(timing, rec! {"easing" => curve}));
        return Ok(effect);
    }
    let tracks = effect.field("tracks").or_gap("builtCurve")?;
    let eased = tracks
        .items()
        .iter()
        .map(|track| {
            let mut frames = track.at("keyframes").items().to_vec();
            if let Some(first) = frames.first_mut() {
                first.put("easing", curve.clone());
            }
            with(track, rec! {"keyframes" => frames})
        })
        .collect::<Vec<_>>();
    effect.put("tracks", F::List(eased));
    effect.put("timing", timing.clone());
    Ok(effect)
}

/// The effects of the builders that `rule` names, or nothing where the application gives none.
/// Their timing is already the one of the model.
pub(super) fn built_effects(
    c: &Cx,
    platform: &str,
    rule: &F,
    values: &F,
    context: &F,
) -> Read<Option<Vec<F>>> {
    let written = rule
        .at("builds")
        .pairs()
        .iter()
        .filter(|(_, way)| named(values, way.at("builder")).is_some())
        .collect::<Vec<_>>();
    if written.is_empty() {
        return Ok(None);
    }
    let mut effects = Vec::new();
    for (phase, way) in written {
        let spec = named(values, way.at("timing"))
            .map(|spec| filled(spec, values))
            .filter(|v| v != &F::Null);
        let spec = spec.map_or_else(
            || gap_of("A motion value is not known", way.field("timing")),
            Ok,
        )?;
        let run = change_timing(c, platform, Some(&spec), Some(phase == "exit"))?;
        for layer in layers_of(platform, named(values, way.at("builder")))? {
            let forwards = truth(way.field("forwards"));
            for (effect, curve) in effects_of(c, &layer, phase, forwards, context)? {
                effects.push(with_curve(effect, curve, run.at("timing"))?);
            }
        }
    }
    Ok(Some(effects))
}
