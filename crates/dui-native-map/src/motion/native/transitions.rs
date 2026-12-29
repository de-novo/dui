//! Transitions of content that appears or goes away: where each one starts or ends. The result is
//! a list of effects with a `phase`, `tracks` or a `geometry`, and a `timing`; one of a node that
//! the platform adds has that node as `part`.
use super::geometry::{flip_effects, through_container, to_container_edge};
use super::glass::glass_effects;
use super::glyphs::glyph_effects;
use super::outlines::{rounds_effect, zoom_effects};
use super::solved::{point_of, veil};
use super::table::{Known, arguments_from, gap, gap_at, list_of, number_of, prep, rule_of};
use super::timing::listed;
use super::tracks::{chosen, part_track};
use super::value::{
    coerced, count, finite, given, is, last, named, rec, spelled, truth, with, without,
};
use super::visual::partway;
use super::{Cx, F, Read, prepare};

pub(super) const CENTER: [f64; 2] = [0.5, 0.5];
fn side_of(value: &F) -> String {
    let edge = if value.is_object() {
        value.field("edge")
    } else {
        Some(value)
    };
    let name = last(edge);
    name.strip_prefix("from").unwrap_or(&name).to_lowercase()
}
fn both(enters: bool, value: Option<&F>) -> Vec<F> {
    let (from, to) = if enters { (value, None) } else { (None, value) };
    vec![
        rec! {"offset" => 0., "value" => from},
        rec! {"offset" => 1., "value" => to},
    ]
}

/// Only the pivoted amounts of the frames change.
fn pivoted(frames: &[F], pivot: &F, origin: &F, rotate: bool) -> Read<Option<Vec<F>>> {
    let rows = frames
        .iter()
        .map(|frame| rec! {"value" => frame.field("value")})
        .collect::<Vec<_>>();
    let moved = prep(
        prepare::Action::Pivot,
        rec! {"frames" => rows, "pivot" => pivot, "origin" => origin, "rotate" => rotate},
    )?;
    let F::List(moved) = moved else {
        return Ok(None);
    };
    let frames = moved.iter().zip(frames).map(|(value, frame)| {
        let rest = without(frame, &["value"]);
        if rotate {
            with(&rest, rec! {"value" => value, "composition" => "add"})
        } else {
            with(
                &rest,
                rec! {"value" => (value != &F::Null).then_some(value)},
            )
        }
    });
    Ok(Some(frames.collect()))
}
fn center(place: Option<&F>) -> F {
    place
        .cloned()
        .unwrap_or_else(|| F::List(CENTER.map(F::numeric).to_vec()))
}
pub(super) fn scale_tracks(
    platform: &str,
    frames: &[F],
    pivot: Option<&F>,
    origin: Option<&F>,
) -> Read<Vec<F>> {
    let mut tracks = vec![part_track(
        platform,
        &rec! {"part" => "scale"},
        frames,
        None,
    )?];
    if let Some(moved) = pivoted(frames, &center(pivot), &center(origin), false)? {
        tracks.push(part_track(
            platform,
            &rec! {"part" => "translate"},
            &moved,
            None,
        )?);
    }
    Ok(tracks)
}
pub(super) fn rotate_tracks(
    platform: &str,
    frames: &[F],
    pivot: Option<&F>,
    origin: Option<&F>,
) -> Read<Vec<F>> {
    let turned = pivoted(frames, &center(pivot), &center(origin), true)?;
    Ok(vec![match turned {
        Some(keyframes) => {
            rec! {"property" => "transform", "part" => "functions", "keyframes" => keyframes}
        }
        None => part_track(platform, &rec! {"part" => "rotate"}, frames, None)?,
    }])
}

fn share(value: Option<&F>) -> Read<f64> {
    let fraction = value.and_then(|value| finite(value.field("fraction")));
    if let Some(fraction) = fraction {
        return Ok(fraction);
    }
    if value.and_then(F::number) == Some(0.) {
        Ok(0.)
    } else {
        gap("pixelSize")
    }
}

/// The box that grows from or shrinks to a share of the node's size.
fn size_effect(c: &Cx, rule: &F, values: &F, enters: bool, end: Option<&F>) -> Read<F> {
    let extent = match end.filter(|end| end.has("width")) {
        Some(end) => [share(end.field("width"))?, share(end.field("height"))?],
        None => [share(end)?; 2],
    };
    let only = rule.string("size");
    let size = rec! {
        "width" => if only == Some("height") { 1. } else { extent[0] },
        "height" => if only == Some("width") { 1. } else { extent[1] },
    };
    let [x, y] = point_of(chosen(values, rule, "anchor"), c.rtl)?;
    let clip = is(rule.field("clip"), true) || is(named(values, rule.at("clip")), true);
    Ok(rec! {"geometry" => rec!{
        "changes" => "size",
        if enters { "from" } else { "to" } => size,
        "anchor" => rec!{"x" => x, "y" => y},
        "clip" => clip.then_some(true),
    }})
}

fn end_of(rule: &F, values: &F, phase: &str) -> Read<Option<F>> {
    // `offset(x:y:)` gives the axes that `offset(_:)` gives together.
    if let Some(axes) = given(rule, "axes") {
        let axes = axes.items().iter().map(|name| named(values, name));
        let axes = axes.collect::<Vec<_>>();
        if axes.iter().any(Option::is_some) {
            let zero = F::numeric(0.);
            let axes = axes
                .into_iter()
                .map(|value| value.filter(|v| *v != &F::Null).unwrap_or(&zero).clone());
            return Ok(Some(F::List(axes.collect())));
        }
    }
    let field = given(rule, "end").or_else(|| rule.field(phase));
    let value = field.map(|field| named(values, field).unwrap_or(field));
    if let Some(name) = value.and_then(F::text)
        && rule.string("end") == Some(name)
    {
        return gap_at("A motion value is not known", name);
    }
    Ok(value.cloned())
}

/// What one phase of a transition does to the node.
fn effect_of(c: &Cx, rule: &F, values: &F, phase: &str, context: &F) -> Read<F> {
    let enters = phase == "enter";
    let platform = context.string("platform").unwrap_or_default();
    let set = |key: &str| truth(rule.field(key));
    if set("veil") {
        return veil(rule, values, enters);
    }
    let scene = |more: F| {
        let whole = rec! {"platform" => platform, "rule" => rule, "phase" => phase};
        prep(prepare::Action::Scene, with(&whole, more))
    };
    if set("pages") {
        let pages = rule.at("pages");
        let read = |key: &str| named(values, pages.at(key));
        let space = read("space").map(|space| {
            if space.number() == Some(f64::INFINITY) {
                F::Text("infinite".into())
            } else {
                space.clone()
            }
        });
        return scene(rec! {
            "axis" => spelled(read("axis")),
            "way" => spelled(read("way")),
            "space" => space,
        });
    }
    if rule.has("dims") || set("covers") || set("opens") || rule.string("still") == Some(phase) {
        return scene(rec! {"scheme" => context.field("colorScheme")});
    }
    if set("rounds") {
        return rounds_effect(c, rule, values, phase, context);
    }
    let moves = if set("through") {
        Some(through_container(c, rule, values, enters, context)?)
    } else if set("toEdge") {
        Some(to_container_edge(c, rule.at("toEdge"), values)?)
    } else {
        None
    };
    if let Some(moves) = moves {
        let track = part_track(platform, rule, &both(enters, Some(&moves)), None)?;
        return Ok(rec! {"tracks" => [track]});
    }
    let end = end_of(rule, values, phase)?;
    let end = end.as_ref();
    if rule.has("holds") {
        return prep(
            prepare::Action::Scene,
            rec! {"rule" => rule, "phase" => phase},
        );
    }
    if set("size") {
        return size_effect(c, rule, values, enters, end);
    }
    if set("property") {
        let value = count(number_of(platform, end, "end")?);
        return Ok(rec! {"tracks" => [rec! {
            "property" => rule.field("property"),
            "keyframes" => both(enters, Some(&value)),
        }]});
    }
    if set("blur") {
        return prep(
            prepare::Action::Scene,
            rec! {
                "rule" => rule,
                "phase" => phase,
                "unit" => crate::motion::table(platform)?.field("unit"),
            },
        );
    }
    if rule.string("part") == Some("scale") {
        let pivot = named(values, rule.at("pivot")).filter(|v| *v != &F::Null);
        let pivot = match pivot {
            Some(pivot) => point_of(Some(pivot), c.rtl)?,
            None => CENTER,
        };
        let pivot = F::List(pivot.map(F::numeric).to_vec());
        let origin = context.field("origin");
        let tracks = scale_tracks(platform, &both(enters, end), Some(&pivot), origin)?;
        return Ok(rec! {"tracks" => tracks});
    }
    if set("mirrors") && c.rtl {
        let end = end.map(F::items).unwrap_or_default();
        let across = F::numeric(-coerced(end.first()));
        let mut turned = without(rule, &["mirrors", "end"]);
        turned.put(
            phase,
            F::List(vec![across, end.get(1).cloned().unwrap_or(F::Null)]),
        );
        return effect_of(c, &turned, values, phase, context);
    }
    let side = end.filter(|end| end.text().is_some() || end.has("edge"));
    let Some(side) = side else {
        let track = part_track(platform, rule, &both(enters, end), context.field("unit"))?;
        return Ok(rec! {"tracks" => [track]});
    };
    scene(rec! {
        "side" => side_of(side),
        "axis" => context.field("yAxis"),
        "rtl" => c.rtl,
        "transform" => rule,
    })
}

/// The transitions that one argument of a call names, each with one of the timings of the call.
/// A name the rule does not have is one of the rule `else`.
fn named_transitions(rule: &F, values: &F) -> Read<Vec<F>> {
    let name = spelled(named(values, rule.at("of")));
    let entry = prep(
        prepare::Action::NamedTransition,
        rec! {"table" => rule.field("named"), "name" => name.to_lowercase()},
    )?;
    if !truth(Some(&entry)) {
        if let Some(other) = rule.field("else").filter(|v| truth(Some(v))) {
            return Ok(vec![rec! {"type" => other, "arguments" => values}]);
        }
        return gap_at("The transition is not known", name);
    }
    if let Some(open) = entry.string("open") {
        return gap_at(open, name);
    }
    Ok(listed(Some(&entry))
        .into_iter()
        .flatten()
        .cloned()
        .collect())
}

fn timed(context: &F, timing: Option<&F>) -> F {
    let mut context = context.clone();
    context.assign("timing", timing);
    context
}

/// The transitions that the options of a call name, with the length and curve of the call or those
/// of the platform. Only a rule with `several` takes more than the first. Without such an option the
/// new content is there at once.
fn optional(c: &Cx, platform: &str, rule: &F, values: &F, context: &F) -> Read<Vec<F>> {
    let prefix = spelled(rule.field("prefix"));
    let options = listed(named(values, rule.at("optional")))
        .into_iter()
        .map(|option| prefix.clone() + &last(option))
        .collect::<Vec<_>>();
    let mut found = Vec::new();
    for name in &options {
        if rule_of(platform, "transitions", name)?.is_some() {
            found.push(name.clone());
        }
    }
    if !truth(rule.field("several")) {
        found.truncate(1);
    }
    let own = rec! {
        "type" => rule.field("spec"),
        "arguments" => rec!{
            "withDuration" => named(values, rule.at("duration")),
            "options" => options,
        },
    };
    let context = timed(context, Some(given(rule, "timing").unwrap_or(&own)));
    let mut effects = Vec::new();
    for name in found {
        effects.extend(transition_effects(
            c,
            platform,
            Some(&F::Text(name)),
            &context,
        )?);
    }
    Ok(effects)
}

fn phases_of(rule: &F) -> &'static [&'static str] {
    match rule.string("phase") {
        Some("enter") => &["enter"],
        Some("exit") => &["exit"],
        _ => &["enter", "exit"],
    }
}

/// Every effect of a transition, with the timing its call or `context.timing` names.
pub(super) fn transition_effects(
    c: &Cx,
    platform: &str,
    value: Option<&F>,
    context: &F,
) -> Read<Vec<F>> {
    const UNKNOWN: &str = "The transition is not known";
    let node = value.unwrap_or(&F::Null);
    let name = node
        .string("type")
        .or_else(|| node.text())
        .or_gap(UNKNOWN)?;
    let rule = rule_of(
        platform,
        "transitions",
        name.strip_prefix('.').unwrap_or(name),
    )?;
    let Some(rule) = rule else {
        return super::table::gap_of(UNKNOWN, Some(&F::Text(name.to_owned())));
    };
    if let Some(open) = rule.string("open") {
        return gap_at(open, name);
    }
    let values = arguments_from(&rule, node)?;
    let read = |key: &str| named(&values, rule.at(key));
    let set = |key: &str| truth(rule.field(key));
    let inner = |value: Option<&F>, context: &F| transition_effects(c, platform, value, context);
    let mut effects = Vec::new();
    if set("all") {
        let all = if let F::List(items) = rule.at("all") {
            items
        } else {
            list_of(&values, rule.string("all").unwrap_or_default())?
        };
        for transition in all {
            effects.extend(inner(Some(transition), context)?);
        }
        return Ok(effects);
    }
    if set("named") {
        for chosen in named_transitions(&rule, &values)? {
            let timing = chosen.field("timing").filter(|v| truth(Some(v)));
            let context = match timing {
                Some(name) => timed(context, named(&values, name)),
                None => context.clone(),
            };
            effects.extend(inner(Some(&without(&chosen, &["timing"])), &context)?);
        }
        return Ok(effects);
    }
    if set("timed") {
        return inner(read("of"), &timed(context, read("timed")));
    }
    if set("optional") {
        return optional(c, platform, &rule, &values, context);
    }
    if !set("phase") {
        for phase in ["enter", "exit"] {
            let found = inner(read(phase), context)?;
            effects.extend(
                found
                    .into_iter()
                    .filter(|effect| effect.string("phase") == Some(phase)),
            );
        }
        return Ok(effects);
    }
    let timing = read("timing")
        .filter(|v| *v != &F::Null)
        .or_else(|| context.field("timing"));
    let context = with(context, rec! {"platform" => platform});
    if set("glyphs") {
        return glyph_effects(c, &rule, &values, &context);
    }
    for phase in phases_of(&rule) {
        let head = rec! {"phase" => *phase, "timing" => timing};
        let found = if set("flip") {
            flip_effects(c, &rule, *phase == "enter", context.at("size"))?
        } else if set("zooms") {
            effects.extend(zoom_effects(c, &rule, &values, phase, &context)?);
            continue;
        } else if set("glass") {
            glass_effects(c, rule.at("glass"), phase, &context)?
        } else {
            vec![effect_of(c, &rule, &values, phase, &context)?]
        };
        effects.extend(found.into_iter().map(|effect| with(&head, effect)));
    }
    let Some(progress) = rule
        .field("progress")
        .filter(|_| !["flip", "zooms", "glass"].iter().any(|key| set(key)))
    else {
        return Ok(effects);
    };
    let at = |i: usize| {
        let name = progress.items().get(i).unwrap_or(&F::Null);
        let share = named(&values, name).map(|share| coerced(Some(share)));
        let share = share.filter(|share| share.is_finite());
        share.or_gap_at("A motion value is not known", spelled(Some(name)))
    };
    let (start, end) = (at(0)?, at(1)?);
    if start == 0. && end == 1. {
        return Ok(effects);
    }
    effects
        .iter()
        .map(|effect| partway(effect, start, end))
        .collect()
}
