//! What the plans for boxes, containers and pages turn into.
use super::solved::covering;
use super::table::prep;
use super::value::{given, is, is_node, is_record, named, rec, spelled, truth, with, without};
use super::visual::missing;
use super::{Cx, F, Read, prepare};
use crate::motion::solvers::Solver;

/// Something that stays above the elements that move by `timing`.
pub(super) fn raised(timing: &F, order: Option<&F>) -> Read<F> {
    let order = order.filter(|v| truth(Some(v)));
    if order.is_some_and(|v| v.is_object() && !is_record(v)) {
        return missing("zIndexInOverlay");
    }
    let tracks = prep(prepare::Action::Raised, rec! {"order" => order})?;
    Ok(rec! {
        "trigger" => rec!{"kind" => "change"},
        "timing" => without(timing, &["fill"]),
        "tracks" => tracks,
    })
}

pub(super) fn overlay_cut(cut: Option<&F>, rtl: bool, cut_by: Option<&F>) -> Read<F> {
    let node = is_node(cut);
    let clip = if node {
        cut.and_then(|cut| cut.at("arguments").field("clipShape"))
    } else {
        cut
    };
    let shape = clip.and_then(|clip| given(clip, "shape")).or(clip);
    let plan = prep(
        prepare::Action::OverlayCut,
        rec! {
            "node" => node,
            "shape" => spelled(shape),
            "rtl" => rtl,
            "corners" => clip.and_then(|clip| clip.field("corners")),
        },
    )?;
    if plan.text() == Some("parent") {
        return Ok(rec! {"clipWithin" => cut_by.filter(|v| truth(Some(v)))});
    }
    Ok(plan)
}

/// The values of an animation that takes over from one under way, and whether they add up.
pub(super) fn taken_over(fact: &F) -> Read<(F, bool)> {
    let values = fact.at("values");
    let Some(shown) = values.field("shown") else {
        return Ok((values.clone(), false));
    };
    let (from, to) = (values.field("from"), values.field("to"));
    let spec = fact.at("spec");
    let source = prep(
        prepare::Action::Takeover,
        rec! {
            "platform" => fact.field("platform"),
            "input" => fact.field("input"),
            "type" => spec.field("type"),
        },
    )?;
    if source.text() == Some("shown") {
        return Ok((rec! {"from" => shown, "to" => to}, false));
    }
    if source.text() == Some("additive") {
        let apart = super::value::coerced(from) - super::value::coerced(to);
        return Ok((rec! {"from" => apart, "to" => 0.}, true));
    }
    let option = named(spec.at("arguments"), source.at("option"));
    let options = super::timing::listed(option)
        .into_iter()
        .map(|option| {
            if is(option, true) {
                F::Bool(true)
            } else {
                F::Text(spelled(option))
            }
        })
        .collect();
    let current = truth(Some(&prep(prepare::Action::Current, F::List(options))?));
    let from = if current { Some(shown) } else { from };
    Ok((rec! {"from" => from, "to" => to}, false))
}

pub(super) fn extent_of(sizes: &F, name: &str, axis: &str) -> Read<f64> {
    let size = sizes.at(name);
    let extent = prep(
        prepare::Action::Extent,
        rec! {
            "name" => name,
            "axis" => axis,
            "width" => size.field("width"),
            "height" => size.field("height"),
        },
    )?;
    Ok(extent.number().unwrap_or(f64::NAN))
}

pub(super) fn through_container(
    c: &Cx,
    rule: &F,
    values: &F,
    enters: bool,
    context: &F,
) -> Read<F> {
    let through = rule.at("through");
    let start = F::Text("TopStart".into());
    let point = named(values, through.at("align"))
        .filter(|v| *v != &F::Null)
        .or_else(|| given(context, "alignment"))
        .unwrap_or(&start);
    let alignment = match point {
        F::Record(_) | F::List(_) => point.clone(),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) => F::Text(spelled(Some(point))),
    };
    let sizes = context.at("sizes");
    prep(
        prepare::Action::Slide,
        rec! {
            "side" => spelled(named(values, through.at("towards"))),
            "rtl" => c.rtl,
            "key" => through.field("share"),
            "share" => named(values, through.at("share")),
            "enter" => enters,
            "alignment" => alignment,
            "sizes" => rec!{
                "containerBefore" => sizes.field("containerBefore"),
                "container" => sizes.field("container"),
            },
        },
    )
}
pub(super) fn to_container_edge(c: &Cx, edge: &F, values: &F) -> Read<F> {
    prep(
        prepare::Action::Slide,
        rec! {"side" => spelled(named(values, edge.at("edge"))), "rtl" => c.rtl},
    )
}

/// A page that turns around an axis, and its shade.
pub(super) fn flip_effects(c: &Cx, rule: &F, enters: bool, size: &F) -> Read<Vec<F>> {
    let late = given(rule, "late").cloned();
    let turn = c.math.solve(
        Solver::Flip,
        rec! {
            "flip" => rule.field("flip"),
            "distance" => rule.field("distance"),
            "late" => late.unwrap_or_else(|| F::numeric(0.)),
            "shade" => rule.field("shade"),
            "enter" => enters,
            "width" => size.field("width"),
            "height" => size.field("height"),
        },
    )?;
    let template = turn.at("template");
    let value = template.at("value");
    let operations = value.at("operations").items();
    let frame = |sample: &F| {
        let at = |i: usize| sample.items().get(i).cloned();
        let turned = |operation: &F| {
            if operation.has("rotate3d") {
                let around = with(operation.at("rotate3d"), rec! {"degrees" => at(1)});
                return rec! {"rotate3d" => around};
            }
            if operation.has("translate") {
                let way = operation.at("translate");
                let depth = with(way.at("z"), rec! {"value" => at(2)});
                return rec! {"translate" => with(way, rec!{"z" => depth})};
            }
            operation.clone()
        };
        let operations = operations.iter().map(turned).collect::<Vec<_>>();
        rec! {
            "offset" => at(0),
            "value" => with(value, rec!{"operations" => operations}),
            "composition" => template.field("composition"),
        }
    };
    let mut result = Vec::new();
    for effect in turn.at("effects").items() {
        let mut effect = effect.clone();
        if effect.has("part") {
            let part = with(effect.at("part"), rec! {"style" => covering()});
            effect.put("part", part);
        } else {
            let mut tracks = effect.at("tracks").items().to_vec();
            if let Some(track) = tracks.first_mut() {
                let frames = track.at("keyframes").items().iter().map(frame).collect();
                track.put("keyframes", F::List(frames));
            }
            effect.put("tracks", F::List(tracks));
        }
        result.push(effect);
    }
    Ok(result)
}
