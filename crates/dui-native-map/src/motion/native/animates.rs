//! The kinds of motion facts that run one value, a group of values, a view animation resource
//! or a transition of the platform.
use super::geometry::taken_over;
use super::layers::{grouped, made_input, piled_up, removed_after};
use super::outlines::{along_path, frames_along, smooth_frames};
use super::release::{is_simulation, simulated};
use super::shared::{Shared, bent, changed_box, is_shared, shared_element};
use super::solved::layout_start;
use super::table::{Known, gap, gap_at, gap_of, list_in, plan, prep, rule_of};
use super::timing::{change_timing, timing_of};
use super::tracks::{changed_properties, part_track, tracks_of};
use super::transitions::{rotate_tracks, scale_tracks, transition_effects};
use super::value::{coerced, given, rec, spelled, truth, with, without};
use super::{Cx, F, Read, builders, filled, prepare, scene};
use crate::motion::{arguments::by_name, assembly::Action, table};

pub(super) fn platform_of(fact: &F) -> &str {
    fact.string("platform").unwrap_or_default()
}
/// The timing of an effect that is not inside a repetition holds its ends, unless the spec says
/// otherwise.
pub(super) fn held(platform: &str, timing: &F) -> Read<F> {
    let fill = match timing.field("fill") {
        Some(fill) => Some(fill.clone()),
        None => table(platform)?.field("fill").cloned(),
    };
    let rest = without(timing, &["fill"]);
    let fill = fill.filter(|fill| truth(Some(fill)) && fill.text() != Some("none"));
    Ok(with(&rest, rec! {"fill" => fill}))
}
pub(super) fn holding(platform: &str, animation: &F) -> Read<F> {
    let timing = held(platform, animation.at("timing"))?;
    Ok(with(animation, rec! {"timing" => timing}))
}
pub(super) fn all_holding(platform: &str, animations: &[F]) -> Read<Vec<F>> {
    animations
        .iter()
        .map(|animation| holding(platform, animation))
        .collect()
}
pub(super) fn presence(phase: Option<&F>) -> F {
    rec! {"kind" => "presence", "phase" => phase}
}

/// The keyframes of a value with the two ends that they leave out.
fn endpoints(values: &F, frames: &[F]) -> Read<Vec<F>> {
    let rows = frames
        .iter()
        .map(|frame| rec! {"offset" => frame.field("offset"), "defined" => frame.has("value")})
        .collect();
    let plan = plan(Action::Endpoints, F::List(rows))?;
    let place = |index: &F| index.number().and_then(|index| frames.get(index as usize));
    let mut all = Vec::new();
    if truth(plan.field("start")) {
        let easing = plan
            .field("easing")
            .and_then(place)
            .and_then(|frame| frame.field("easing"))
            .filter(|easing| truth(Some(easing)));
        all.push(rec! {"offset" => 0., "value" => values.field("from"), "easing" => easing});
    }
    all.extend(plan.at("indices").items().iter().filter_map(place).cloned());
    if truth(plan.field("end")) {
        all.push(rec! {"offset" => 1., "value" => values.field("to")});
    }
    Ok(all)
}

/// Values of `inputs`, or the `box`, move by `spec` when the application changes them.
pub(super) fn change(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    let inputs = match fact.field("inputs") {
        None | Some(F::Null) => &[],
        Some(F::List(inputs)) => &inputs[..],
        Some(one) => std::slice::from_ref(one),
    };
    let backwards = fact.field("backwards").map(|back| truth(Some(back)));
    let run = change_timing(c, platform, fact.field("spec"), backwards)?;
    let along = run.field("path");
    if truth(along) && !inputs.is_empty() {
        return gap("curvedPath");
    }
    if truth(run.field("frames")) {
        return gap("Keyframes with values of their own need the input they are for");
    }
    let tracks: Vec<F> = changed_properties(c, platform, inputs)?
        .into_iter()
        .map(|property| rec! {"property" => property})
        .collect();
    let timing = held(platform, run.at("timing"))?;
    let moved = rec! {"trigger" => rec!{"kind" => "change"}, "timing" => &timing};
    let mut animations = Vec::new();
    if !tracks.is_empty() {
        animations.push(with(&moved, rec! {"tracks" => tracks}));
    }
    if let Some(kind) = fact.field("box").filter(|kind| truth(Some(kind))) {
        let geometry = changed_box(platform, Some(kind))?;
        let bent = bent(c, platform, geometry, (&timing, along), fact.field("path"))?;
        animations.push(with(&moved, bent));
    }
    Ok(animations)
}

/// The properties that take the first and the second coordinate of a path as it is followed.
fn follow(c: &Cx, fact: &F, data: &F) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    let run = timing_of(c, platform, fact.field("spec"))?;
    if truth(run.field("frames")) {
        return gap("A path of values has no keyframes of its own");
    }
    let along = frames_along(c, data)?;
    let mut tracks = Vec::new();
    for (axis, input) in fact.at("inputs").items().iter().enumerate() {
        if !truth(Some(input)) {
            continue;
        }
        let frames = along
            .items()
            .iter()
            .map(|frame| {
                let value = frame.at("value").items().get(axis);
                rec! {"offset" => frame.field("offset"), "value" => value}
            })
            .collect();
        tracks.extend(tracks_of(
            c,
            &with(fact, rec! {"input" => input}),
            frames,
            false,
        )?);
    }
    if tracks.is_empty() {
        return gap("The properties that follow the path are not known");
    }
    Ok(vec![rec! {
        "trigger" => fact.field("trigger"),
        "timing" => held(platform, run.at("timing"))?,
        "tracks" => tracks,
    }])
}

/// `input` runs through `values` or the keyframes of `spec`.
pub(super) fn animate(c: &Cx, fact: &F) -> Read<Vec<F>> {
    if let Some(data) = fact.field("pathData") {
        return follow(c, fact, data);
    }
    let (timing, tracks) = animated(c, fact, None)?;
    let animation = rec! {
        "trigger" => fact.field("trigger"),
        "timing" => held(platform_of(fact), &timing)?,
        "tracks" => tracks,
    };
    match fact.field("removedAfter") {
        None => Ok(vec![animation]),
        Some(end) => removed_after(animation, coerced(Some(end))),
    }
}

/// The layer goes along the path of its spec.
fn followed(c: &Cx, fact: &F, along: &F, additive: bool) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    let rule = rule_of(platform, "properties", &spelled(fact.field("input")))?;
    if !rule.is_some_and(|rule| truth(rule.field("placed"))) {
        return gap("curvedPath");
    }
    let ways = along_path(c, along)?;
    let mut tracks = Vec::new();
    for (axis, frames) in ways.pairs().iter().filter(|(axis, _)| axis != "degrees") {
        let input = rec! {"input" => format!("position.{axis}")};
        let frames = frames.items().to_vec();
        tracks.extend(tracks_of(c, &with(fact, input), frames, additive)?);
    }
    if let Some(F::List(degrees)) = ways.field("degrees") {
        let rotate = rec! {"part" => "rotate"};
        tracks.push(part_track(platform, &rotate, degrees, None)?);
    }
    Ok(tracks)
}

fn animated(c: &Cx, fact: &F, group: Option<&F>) -> Read<(F, Vec<F>)> {
    let platform = platform_of(fact);
    let spec = if is_simulation(platform, fact.field("spec"))? {
        simulated(c, platform, fact.field("spec"))?
    } else {
        timing_of(c, platform, fact.field("spec"))?
    };
    let (taken, adds) = taken_over(fact)?;
    let additive = spec
        .field("additive")
        .map_or(adds, |additive| truth(Some(additive)));
    let timing = spec.at("timing");
    if truth(spec.field("path")) {
        return gap("curvedPath");
    }
    if let Some(along) = spec.field("along").filter(|along| truth(Some(along))) {
        if let Some(group) = group {
            let same = timing.at("durationMs").number() == group.at("durationMs").number();
            if truth(timing.field("delayMs")) || truth(timing.field("iterations")) || !same {
                return gap("A path has no part of the clock of its group in the model");
            }
        }
        let tracks = followed(c, fact, along, additive)?;
        return Ok((group.unwrap_or(timing).clone(), tracks));
    }
    let values = with(&rec! {"by" => spec.field("distance")}, taken);
    // Core Animation can name the distance instead of one of the ends.
    let values = if values.has("by") {
        let ends = rec! {
            "from" => values.field("from"),
            "by" => values.field("by"),
            "to" => values.field("to"),
        };
        prep(prepare::Action::Ends, ends)?
    } else {
        values
    };
    let unknown = |end: &str| values.at(end).number().is_some_and(f64::is_nan);
    if unknown("from") || unknown("to") {
        return gap("Only a number has a distance");
    }
    let mut frames = endpoints(&values, spec.at("frames").items())?;
    if let Some(smooth) = spec.field("smooth").filter(|smooth| truth(Some(smooth))) {
        let weights = Some(smooth).filter(|smooth| smooth.is_object());
        frames = smooth_frames(c, &frames, weights)?;
    }
    let mut run = (timing.clone(), frames);
    if truth(spec.field("cumulative")) {
        run = piled_up(&run.0, &run.1)?;
    }
    if let Some(group) = group {
        run = grouped(&run.0, &run.1, group)?;
    }
    let (timing, frames) = run;
    let mut inner = fact.clone();
    let input = made_input(fact.field("input"), spec.field("makes"))?;
    inner.assign("input", input.as_ref());
    Ok((timing, tracks_of(c, &inner, frames, additive)?))
}

/// Animations of one element that run by the clock of a group.
pub(super) fn group(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    let run = timing_of(c, platform, fact.field("spec"))?;
    let timing = run.at("timing");
    let Some(F::List(children)) = fact.field("animations") else {
        return gap("The animations of the group are not known");
    };
    let seconds = coerced(timing.field("durationMs")) / 1000.;
    let outer = without(fact, &["animations", "spec"]);
    children
        .iter()
        .map(|child| {
            let mut inner = with(&outer, child.clone());
            let mut spec = child.at("spec").clone();
            let mut arguments = with(&rec! {}, by_name(spec.at("arguments")));
            if !arguments.has("duration") {
                arguments.put("duration", F::numeric(seconds));
            }
            spec.put("arguments", arguments);
            inner.put("spec", spec);
            let (timing, tracks) = animated(c, &inner, Some(timing))?;
            Ok(rec! {
                "trigger" => fact.field("trigger"),
                "timing" => held(platform, &timing)?,
                "tracks" => tracks,
            })
        })
        .collect()
}

fn context_of(c: &Cx, fact: &F) -> F {
    let mut context = rec! {
        // Where the container of a widget places its content.
        "alignment" => fact.at("arguments").field("contentAlignment"),
        "timing" => fact.field("spec"),
        "rtl" => c.rtl,
        "origin" => &c.origin,
    };
    for name in [
        "platform",
        "yAxis",
        "colorScheme",
        "unit",
        "size",
        "source",
        "cornerRadius",
        "background",
        "glass",
        "glyphs",
        "sizes",
    ] {
        context.assign(name, fact.field(name));
    }
    context
}

/// Effects of one phase with one timing are one animation.
fn presence_animations(c: &Cx, platform: &str, effects: &[F]) -> Read<Vec<F>> {
    effects
        .iter()
        .map(|effect| {
            let timing = effect.field("timing").or_gap(
                "The transition has no animation of its own; the change that shows the content gives it",
            )?;
            let run = timing_of(c, platform, Some(timing))?;
            let fill = effect.field("fill").filter(|fill| truth(Some(fill)));
            let timing = with(run.at("timing"), rec! {"fill" => fill});
            let head = rec! {
                "trigger" => presence(effect.field("phase")),
                "timing" => held(platform, &timing)?,
            };
            Ok(with(&head, without(effect, &["phase", "timing", "fill"])))
        })
        .collect()
}
/// `transition` says how the element appears and goes away.
pub(super) fn transition(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    let context = context_of(c, fact);
    let effects = transition_effects(c, platform, fact.field("transition"), &context)?;
    presence_animations(c, platform, &effects)
}

/// An element shared by two screens, with the transitions of its own content.
pub(super) fn shared(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    if !is_shared(platform, fact)? {
        return Ok(vec![]);
    }
    let Shared {
        rule,
        values,
        change,
        above,
    } = shared_element(c, platform, fact)?;
    let mut animations = above;
    animations.push(holding(platform, &change)?);
    animations.extend(phases(c, fact, &rule, &values)?);
    Ok(animations)
}

/// The animations of content that a rule shows and hides.
pub(super) fn phases(c: &Cx, fact: &F, rule: &F, values: &F) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    let context = context_of(c, fact);
    if let Some(built) = builders::built_effects(c, platform, rule, values, &context)? {
        return built
            .iter()
            .map(|effect| {
                let head = rec! {"trigger" => presence(effect.field("phase"))};
                holding(platform, &with(&head, without(effect, &["phase"])))
            })
            .collect();
    }
    let mut animations = Vec::new();
    for phase in ["enter", "exit"] {
        let Some(way) = rule.field(phase).filter(|way| truth(Some(way))) else {
            continue;
        };
        let value = match way.text() {
            Some(name) => values.field(name).cloned(),
            None => Some(filled(way, values)),
        };
        let mut effects = transition_effects(c, platform, value.as_ref(), &context)?;
        effects.retain(|effect| effect.string("phase") == Some(phase));
        animations.extend(presence_animations(c, platform, &effects)?);
    }
    Ok(animations)
}

/// The tracks of a view animation resource. Numbers also come as unsuffixed strings of the
/// platform, with hex literals.
fn effect_tracks(c: &Cx, platform: &str, fact: &F, rule: &F, values: &F) -> Read<Vec<F>> {
    let extends = truth(rule.field("extends"));
    let fields: Vec<&str> = if extends {
        values
            .pairs()
            .iter()
            .map(|(name, _)| name.as_str())
            .filter(|name| {
                let side = ["fromExtend", "toExtend"]
                    .into_iter()
                    .find_map(|end| name.strip_prefix(end));
                matches!(side, Some("Left" | "Right" | "Top" | "Bottom"))
            })
            .collect()
    } else {
        [rule.at("from"), rule.at("to"), rule.at("pivot")]
            .into_iter()
            .flat_map(|names| {
                if let F::List(names) = names {
                    names.as_slice()
                } else {
                    std::slice::from_ref(names)
                }
            })
            .filter_map(F::text)
            .collect()
    };
    let (mut written, mut scalars) = (rec! {}, rec! {});
    for name in fields {
        let Some(value) = values.field(name) else {
            continue;
        };
        written.put(name, value.clone());
        if value.text().is_some() || (extends && !value.is_object()) {
            scalars.put(name, F::numeric(coerced(Some(value))));
        }
    }
    let size = fact.at("size");
    let plan = plan(
        Action::Effect,
        rec! {
            "platform" => platform,
            "type" => fact.field("type"),
            "rule" => rule,
            "given" => written,
            "scalars" => scalars,
            "size" => rec!{"width" => size.field("width"), "height" => size.field("height")},
        },
    )?;
    if let Some(F::List(tracks)) = plan.field("tracks") {
        return Ok(tracks
            .iter()
            .map(|track| {
                if extends {
                    lengths(track)
                } else {
                    track.clone()
                }
            })
            .collect());
    }
    let frames = plan.at("frames").items();
    let (pivot, origin) = (plan.field("pivot"), Some(&c.origin));
    match rule.string("part") {
        Some("scale") => scale_tracks(platform, frames, pivot, origin),
        Some("rotate") => rotate_tracks(platform, frames, pivot, origin),
        _ => Ok(vec![part_track(
            platform,
            rule,
            frames,
            fact.field("unit"),
        )?]),
    }
}
/// A track of an extended edge with the lengths that a plan spelled out.
fn lengths(value: &F) -> F {
    if value.at("value").has("nonFinite") {
        return scene::read_back(value, &["value"]);
    }
    match value {
        F::List(items) => F::List(items.iter().map(lengths).collect()),
        F::Record(fields) => F::Record(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), lengths(value)))
                .collect(),
        ),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => value.clone(),
    }
}

const TIMES: [&str; 7] = [
    "duration",
    "startOffset",
    "interpolator",
    "repeatCount",
    "repeatMode",
    "fillAfter",
    "fillBefore",
];

/// A set gives its children the duration, the repeat mode and the fill it names, adds its start
/// offset, and shares its interpolator unless told otherwise.
fn inherited(set: &F) -> Read<impl Fn(&F) -> F> {
    let mut flags = rec! {};
    for name in TIMES {
        flags.put(name, F::Bool(set.has(name)));
    }
    flags.put("startOffset", F::Bool(truth(set.field("startOffset"))));
    let share = !super::value::is(set.field("shareInterpolator"), false);
    flags.put("share", F::Bool(share));
    let plan = plan(Action::Child, flags)?;
    Ok(move |child: &F| {
        let mut merged = with(&rec! {}, child.clone());
        for name in plan.at("names").items().iter().filter_map(F::text) {
            merged.assign(name, set.field(name));
        }
        if truth(plan.field("offset")) {
            let zero = F::numeric(0.);
            let base = set.field("startOffset");
            let offset = given(child, "startOffset").unwrap_or(&zero);
            // The host joins a text with what is added to it.
            let is_text = base.is_some_and(|base| base.text().is_some());
            merged.put(
                "startOffset",
                if is_text || offset.text().is_some() {
                    F::Text(spelled(base) + &spelled(Some(offset)))
                } else {
                    F::numeric(coerced(base) + coerced(Some(offset)))
                },
            );
        }
        merged
    })
}

/// A view animation resource, such as `<alpha>` in a `<set>`.
pub(super) fn effect(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    // A child of a group with a layout animation starts its animation later by its `place`: the
    // controller sets the start offset of the whole animation.
    if let Some(controller) = fact.field("layoutAnimation").filter(|v| truth(Some(v))) {
        let mut inner = without(fact, &["layoutAnimation", "place"]);
        let start = layout_start(platform, controller, fact.at("place"), &inner)?;
        let more = rec! {"startOffset" => start};
        inner.put("arguments", with(fact.at("arguments"), more));
        return effect(c, &inner);
    }
    let name = fact.field("type");
    let Some(rule) = rule_of(platform, "effects", &spelled(name))? else {
        return gap_of("The effect is not known", name);
    };
    if let Some(open) = rule.string("open") {
        return gap_at(open, spelled(name));
    }
    let values = fact.at("arguments");
    if truth(rule.field("group")) {
        let inherit = inherited(values)?;
        let outer = without(fact, &["type", "children", "unset"]);
        let mut animations = Vec::new();
        for child in list_in(fact, "children")? {
            let mut inner = with(&outer, child.clone());
            inner.put("arguments", inherit(child.at("arguments")));
            animations.extend(effect(c, &inner)?);
        }
        return Ok(animations);
    }
    let mut times = rec! {};
    for name in TIMES {
        times.assign(name, values.field(name));
    }
    let spec = rec! {"type" => "animation", "arguments" => times};
    let run = timing_of(c, platform, Some(&spec))?;
    Ok(vec![rec! {
        "trigger" => fact.field("trigger"),
        "timing" => run.field("timing"),
        "tracks" => effect_tracks(c, platform, fact, &rule, values)?,
    }])
}
