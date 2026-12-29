//! Elements whose laid-out box moves or resizes: shared elements of two screens, items that
//! take another place, and containers that take the size of their new content.
use super::geometry::{overlay_cut, raised};
use super::outlines::path_of;
use super::solved::point_of;
use super::table::{Known, arguments_from, gap, gap_of, prep, rule_of};
use super::timing::{change_timing, listed};
use super::value::{given, is, is_node, last, named, rec, spelled, truth, with, without};
use super::{Cx, F, Read, filled, prepare};

/// The timing and the box change along the way that the spec or the change itself names. A
/// box that only changes its size stays where it is.
pub(super) fn bent(
    c: &Cx,
    platform: &str,
    geometry: F,
    run: (&F, Option<&F>),
    way: Option<&F>,
) -> Read<F> {
    let (timing, along) = run;
    let way = way.filter(|v| *v != &F::Null).or(along);
    let path = if geometry.string("changes") == Some("size") {
        None
    } else {
        path_of(c, platform, way)?
    };
    Ok(rec! {"timing" => timing, "geometry" => with(&geometry, rec!{"path" => path})})
}

/// What changes of a box, and what of its layout has the final state at once: on Android a view
/// and those around it are laid out once, and then only the edges of the view move.
pub(super) fn changed_box(platform: &str, changes: Option<&F>) -> Read<F> {
    let kind = rec! {"changes" => changes};
    if changes.and_then(F::text) == Some("position") {
        return Ok(kind);
    }
    Ok(with(
        &kind,
        crate::motion::table(platform)?.at("boxes").clone(),
    ))
}

/// The way of the first argument that names one.
fn way_of<'a>(rule: &F, values: &'a F) -> Option<&'a F> {
    listed(rule.field("path"))
        .into_iter()
        .flatten()
        .filter_map(|name| named(values, name))
        .find(|way| *way != &F::Null)
}

/// Who else takes part in the change of a box.
#[derive(Clone, Copy, Default)]
pub(super) struct Around<'a> {
    pub matched: Option<&'a F>,
    /// The node whose own moves take the box along.
    pub carrier: Option<&'a F>,
    pub backwards: Option<&'a F>,
}

/// The box change of a rule with a `timing`, `changes` and maybe an `anchor`.
pub(super) fn box_change(
    c: &Cx,
    platform: &str,
    rule: &F,
    values: &F,
    spec: Option<&F>,
    around: Around,
) -> Read<F> {
    let on = |key: &str| is(rule.field(key), true) || is(named(values, rule.at(key)), true);
    let name = last(super::tracks::chosen(values, rule, "changes"));
    let name = F::Text(name);
    let changes = if truth(rule.field("names")) {
        given(rule.at("names"), name.text().unwrap_or_default()).or_gap_at(
            "The part of the box that moves is not known",
            spelled(Some(&name)),
        )?
    } else {
        &name
    };
    let matched = around.matched.filter(|v| truth(Some(v)));
    let mut geometry = with(
        &changed_box(platform, Some(changes))?,
        rec! {"matched" => matched},
    );
    // A shared element of both kinds moves as one box, whatever point of it is the anchor.
    if truth(rule.field("anchor")) && matched.is_none() {
        let [x, y] = point_of(super::tracks::chosen(values, rule, "anchor"), c.rtl)?;
        geometry.put("anchor", rec! {"x" => x, "y" => y});
    }
    // A parent that takes the box along at once, as a scroller does, is not animated.
    if let Some(carrier) = around.carrier.filter(|v| truth(Some(v)))
        && truth(rule.field("carried"))
        && !is(named(values, rule.at("carried")), true)
    {
        geometry.put("movesWith", carrier.clone());
    }
    if on("clip") {
        geometry.put("clip", F::Bool(true));
    }
    let backwards = Some(truth(around.backwards));
    let run = change_timing(c, platform, spec, backwards)?;
    let moved = bent(
        c,
        platform,
        geometry,
        (run.at("timing"), run.field("path")),
        way_of(rule, values),
    )?;
    Ok(with(&rec! {"trigger" => rec!{"kind" => "change"}}, moved))
}

/// How the content of a shared element takes the size of its box, and whether the place it
/// leaves keeps its final size.
fn fitting(c: &Cx, platform: &str, rule: &F, values: &F, changes: Option<&F>) -> Read<F> {
    let keeps = match given(rule, "keepsPlace")
        .or_else(|| given(rule.at("keeps"), &last(named(values, rule.at("place")))))
    {
        Some(keeps) => Some(keeps),
        None if truth(rule.field("place")) => {
            return gap("The size of the place of a shared element is not known");
        }
        None => None,
    };
    // A box that only moves has its final size in any case.
    let kept = keeps.filter(|v| truth(Some(v)) && changes.and_then(F::text) != Some("position"));
    let kept = rec! {"keepsPlace" => kept};
    if !truth(rule.field("resize")) {
        return Ok(kept);
    }
    let mode = named(values, rule.at("resize"));
    let name = if is_node(mode) {
        mode.and_then(|mode| mode.field("type"))
    } else {
        mode
    };
    let resize = rule_of(platform, "resizes", &last(name))?
        .or_gap("How the content takes the size of its box is not known")?;
    if !truth(resize.field("fit")) {
        return Ok(kept);
    }
    let written = arguments_from(&resize, mode.unwrap_or(&F::Null))?;
    let point = match named(&written, resize.at("at")) {
        Some(point @ (F::Record(_) | F::List(_) | F::Null)) => point.clone(),
        other => F::Text(spelled(other)),
    };
    let fit = rec! {
        "rule" => &resize,
        "name" => last(named(&written, resize.at("fit"))),
        "point" => point,
        "rtl" => c.rtl,
    };
    prep(prepare::Action::SharedFit, with(&fit, kept))
}

/// Whether the element is shared now. The key of `rememberSharedContentState` pairs it with
/// `matched`; its config is on unless a config of the application turns it off, which the fact
/// gives as `enabled`.
pub(super) fn is_shared(platform: &str, fact: &F) -> Read<bool> {
    let name = spelled(fact.field("type"));
    let rule = rule_of(platform, "shared", &name)?.unwrap_or(F::Null);
    if let Some(enabled) = fact.field("enabled") {
        return Ok(is(Some(enabled), true));
    }
    let by = rule.at("enabledBy");
    let state = named(fact.at("arguments"), by.at("state"));
    let config = state
        .and_then(|state| named(state.at("arguments"), by.at("config")))
        .filter(|v| *v != &F::Null);
    let Some(config) = config else {
        return Ok(true);
    };
    let name = if config.text().is_some() {
        Some(config)
    } else {
        config.field("type")
    };
    let spelling = spelled(name);
    let fixed = by
        .at("fixed")
        .items()
        .iter()
        .filter_map(F::text)
        .any(|fixed| {
            spelling == fixed
                || spelling
                    .strip_suffix(fixed)
                    .is_some_and(|head| head.ends_with('.'))
        });
    if fixed {
        return Ok(true);
    }
    gap_of("sharedEnabled", name)
}

/// An element that comes from the box of `matched`, with what it is drawn above.
pub(super) struct Shared {
    pub rule: F,
    pub values: F,
    pub change: F,
    pub above: Vec<F>,
}
/// `matched` is the node with the key of the element on the screen before. `cutBy` is the nearest
/// shared element around it that has a cut of its own. Its anchor matters only when one side of the
/// box alone is shared.
pub(super) fn shared_element(c: &Cx, platform: &str, fact: &F) -> Read<Shared> {
    let name = fact.field("type");
    let Some(rule) = rule_of(platform, "shared", &spelled(name))? else {
        return gap_of("The shared element has no motion rule", name);
    };
    let matched = fact.field("matched").filter(|v| truth(Some(v)));
    if matched.is_none() {
        return gap("The element with the same key on the other screen is not known");
    }
    let spec = fact.field("spec");
    let mut values = arguments_from(&rule, fact)?;
    values.assign("$spec", spec);
    if truth(rule.field("anchor"))
        && spelled(named(&values, rule.at("changes"))).ends_with("position")
        && point_of(named(&values, rule.at("anchor")), c.rtl)? != [0.5, 0.5]
    {
        return gap("The model matches positions by the centre only");
    }
    let mut all = values.clone();
    all.assign("spec", spec);
    let written = rule.at("timing");
    let timing = match written.text() {
        Some(name) => filled(
            &F::Text(format!("${}", name.strip_prefix('$').unwrap_or(name))),
            &all,
        ),
        None => filled(written, &all),
    };
    let around = Around {
        matched,
        backwards: fact.field("backwards"),
        ..Around::default()
    };
    let mut change = box_change(c, platform, &rule, &values, Some(&timing), around)?;
    // Whether the element is drawn above the screen while it moves.
    let overlay = rule.field("overlay");
    let above = is(overlay, true) || is(named(&values, rule.at("overlay")), true);
    let geometry = change.at("geometry");
    let fit = fitting(c, platform, &rule, &values, geometry.field("changes"))?;
    let mut geometry = with(geometry, fit);
    if above && truth(rule.field("cut")) {
        let cut = named(&values, rule.at("cut"));
        geometry = with(&geometry, overlay_cut(cut, c.rtl, fact.field("cutBy"))?);
    }
    change.put("geometry", geometry);
    let above = if above {
        vec![raised(
            change.at("timing"),
            named(&values, rule.at("order")),
        )?]
    } else {
        vec![]
    };
    Ok(Shared {
        rule,
        values,
        change,
        above,
    })
}

/// An element that has its final place or size as long as the shared elements around it move by
/// `spec`.
pub(super) fn held_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<F> {
    arguments_from(rule, fact)?;
    let spec = given(fact, "spec").or_else(|| rule.field("during"));
    let run = change_timing(c, platform, spec, None)?;
    Ok(rec! {
        "trigger" => rec!{"kind" => "change"},
        "timing" => without(run.at("timing"), &["fill"]),
        "geometry" => rec!{"changes" => rule.field("holds"), "holds" => true},
    })
}

/// An element that stays in place, above the shared elements, as long as they move by `spec`.
pub(super) fn raised_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<F> {
    let values = arguments_from(rule, fact)?;
    let spec = given(fact, "spec").or_else(|| rule.field("raises"));
    let run = change_timing(c, platform, spec, None)?;
    raised(run.at("timing"), named(&values, rule.at("order")))
}
