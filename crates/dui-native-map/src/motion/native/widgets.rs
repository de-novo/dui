//! A widget of the platform that animates its content by itself.
use super::animates::{all_holding, change, holding, phases, platform_of};
use super::release::{bounce_motion, overscroll_motion, pulled_bar_motion};
use super::shared::{Around, box_change, held_motion, raised_motion};
use super::table::{gap_of, plan};
use super::value::{coerced, given, is, named, rec, spelled, truth, with};
use super::{Cx, F, Read, bars, filled, ink, marks, pictures, visual};
use crate::motion::arguments::by_name;
use crate::motion::assembly::Action;

/// A null timing says that the box takes its new size at once. So do an argument that is off, and
/// one with the name of a transition that does not run.
fn takes_size_at_once(rule: &F, values: &F) -> Read<bool> {
    let mut names = rec! {};
    for (name, _) in rule.at("unless").pairs() {
        names.put(name, F::Text(spelled(values.field(name))));
    }
    let resizes = plan(
        Action::Resize,
        rec! {
            "rule" => rule,
            "names" => names,
            "disabled" => named(values, rule.at("timing")) == Some(&F::Null),
            "enabled" => is(named(values, rule.at("when")), true),
        },
    )?;
    Ok(!truth(Some(&resizes)))
}

/// The part of the clock that a content among others has.
fn turns(rule: &F, values: &F) -> Read<F> {
    let read = |key: &str| {
        let value = given(values, rule.string(key)?)?;
        Some(F::numeric(coerced(Some(value))))
    };
    let offsets = plan(
        Action::Turns,
        rec! {"rule" => rule, "place" => read("place"), "count" => read("count")},
    )?;
    // An argument that is no number is not a missing one. Its offset must reach the checks of the
    // clock where the rule uses it.
    Ok(F::Record(
        offsets
            .pairs()
            .iter()
            .map(|(key, value)| {
                let value = value.number().unwrap_or(f64::NAN);
                (key.clone(), F::numeric(value))
            })
            .collect(),
    ))
}

/// The order of the two contents while both show. The content that comes has the z-index of its
/// transform, and the one that goes keeps the z-index it came with, which the fact gives; with
/// equal ones the content that comes is above (AnimatedContent).
fn stacked(fact: &F, rule: &F, values: &F, found: Vec<F>) -> Read<Vec<F>> {
    let shown = found
        .iter()
        .map(|animation| animation.at("trigger").at("phase").clone())
        .collect();
    let more = plan(
        Action::Stack,
        rec! {
            "platform" => fact.field("platform"),
            "type" => fact.field("type"),
            "rule" => rule,
            "target" => named(values, rule.at("target")),
            "initial" => named(fact, rule.at("initial")),
            "phases" => F::List(shown),
        },
    )?;
    Ok(found
        .into_iter()
        .enumerate()
        .map(|(index, animation)| {
            let Some(track) = more.field(&index.to_string()) else {
                return animation;
            };
            let mut tracks = animation.at("tracks").items().to_vec();
            tracks.push(track.clone());
            with(&animation, rec! {"tracks" => tracks})
        })
        .collect())
}

/// The rule of a widget with the values of its arguments, where the rule reads them.
pub(super) struct Plan {
    rule: F,
    handler: String,
    pub(super) values: F,
    among: Option<F>,
}
pub(super) fn plan_of(fact: &F) -> Read<Plan> {
    let arguments = by_name(fact.at("arguments"));
    let mut written = arguments.pairs().to_vec();
    for name in fact.at("unset").items().iter().filter_map(F::text) {
        written.push((name.to_owned(), F::Null));
    }
    let missing = arguments.pairs().len();
    // The plan only tells missing values from switches; the values stay here.
    let flags = written.iter().enumerate().map(|(index, (name, value))| {
        let flag = if index < missing {
            F::Bool(value == &F::Bool(true))
        } else {
            F::Null
        };
        (name.clone(), flag)
    });
    let plan = plan(
        Action::Widget,
        rec! {
            "platform" => fact.field("platform"),
            "type" => fact.field("type"),
            "backwards" => truth(fact.field("backwards")),
            "given" => F::Record(flags.collect()),
        },
    )?;
    let mut values = with(&rec! {}, plan.at("values").clone());
    for (name, index) in plan.at("indices").pairs() {
        let index = coerced(Some(index)) as usize;
        let value = written.get(index).map(|(_, value)| value);
        values.assign(name, value.filter(|_| index < missing));
    }
    Ok(Plan {
        rule: plan.at("rule").clone(),
        handler: spelled(plan.field("handler")),
        values,
        among: plan.field("among").filter(|v| truth(Some(v))).cloned(),
    })
}

pub(super) fn widget(c: &Cx, fact: &F) -> Read<Vec<F>> {
    let platform = platform_of(fact);
    let Plan {
        rule,
        handler,
        mut values,
        among,
    } = plan_of(fact)?;
    match handler.as_str() {
        "animates" => {
            let Some(inputs) = given(fact, "inputs") else {
                return gap_of(
                    "The arguments the widget animates are not known",
                    fact.field("type"),
                );
            };
            let owner = spelled(rule.field("animates"));
            let inputs: Vec<String> = inputs
                .items()
                .iter()
                .map(|name| format!("{owner}.{}", spelled(Some(name))))
                .collect();
            let spec = rec! {
                "type" => "ImplicitlyAnimatedWidget",
                "arguments" => fact.field("arguments"),
                "unset" => fact.field("unset"),
            };
            return change(
                c,
                &rec! {"platform" => platform, "inputs" => inputs, "spec" => spec},
            );
        }
        "mark" => {
            let mark = marks::mark_motion(c, platform, &rule, fact)?;
            return Ok(vec![holding(platform, &mark)?]);
        }
        "level" => return Ok(vec![visual::level_motion(c, platform, &rule, fact)?]),
        "marquee" => {
            let runs: Vec<F> = visual::marquee_motion(c, platform, &rule, fact)?
                .into_iter()
                .collect();
            return all_holding(platform, &runs);
        }
        "glow" | "stretch" => {
            let runs = overscroll_motion(c, platform, &rule, fact)?;
            return Ok(runs.into_iter().collect());
        }
        "bounce" => {
            let runs = bounce_motion(c, platform, &rule, &values, fact)?;
            return Ok(runs.into_iter().collect());
        }
        "raises" => return Ok(vec![raised_motion(c, platform, &rule, fact)?]),
        "holds" => return Ok(vec![held_motion(c, platform, &rule, fact)?]),
        "flies" => return bars::flying_bar_motion(c, platform, &rule, fact),
        "pulled" => return pulled_bar_motion(c, platform, &rule, fact),
        "splash" => {
            return all_holding(platform, &ink::splash_motion(c, platform, &rule, fact)?);
        }
        "sparkle" => {
            return all_holding(platform, &ink::sparkle_motion(c, platform, &rule, fact)?);
        }
        "progress" => return Ok(vec![pictures::progress_motion(&rule, &values)?]),
        _ => {}
    }
    if let Some(among) = among {
        values = with(&values, turns(&among, fact.at("arguments"))?);
    }
    let mut animations = phases(c, fact, &rule, &values)?;
    if let Some(stack) = rule.field("stack").filter(|v| truth(Some(v))) {
        animations = stacked(fact, stack, &values, animations)?;
    }
    let Some(resize) = rule.field("resize").filter(|v| truth(Some(v))) else {
        return Ok(animations);
    };
    if takes_size_at_once(resize, &values)? {
        return Ok(animations);
    }
    let timing = resize.field("timing");
    let spec = timing
        .and_then(|name| named(&values, name))
        .cloned()
        .or_else(|| timing.map(|timing| filled(timing, &values)));
    let around = Around {
        carrier: fact.field("carrier"),
        ..Around::default()
    };
    let moved = box_change(c, platform, resize, &values, spec.as_ref(), around)?;
    animations.push(holding(platform, &moved)?);
    Ok(animations)
}
