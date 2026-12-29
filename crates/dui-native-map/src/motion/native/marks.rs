//! Marks that a control paints itself and that come and go: the indicator of a scroller, as
//! `scrollbarColor`, and the cursor of a field, as `caretColor` (source model §9).
use super::solved::faded;
use super::table::{Known, arguments_from, gap_of, prep};
use super::timing::timing_of;
use super::value::{coerced, given, named, rec, spelled, truth};
use super::{Cx, F, Read, filled, prepare};

/// The style a mark has at a share of its opacity, from the arguments that color it.
fn value_of(rule: &F, values: &F, share: f64) -> Read<F> {
    let color = |key: &str| {
        let name = rule.string(key).unwrap_or_default();
        faded(values.field(name), share, name)
    };
    if rule.string("mark") == Some("cursor") {
        return Ok(rec! {"kind" => "color", "value" => color("color")?});
    }
    Ok(rec! {"kind" => "scrollbarColor", "thumb" => color("thumb")?, "track" => color("track")?})
}

/// The way a mark comes and goes: one fade by a spec, `shares` with their curves, or steps that
/// repeat.
fn course_of(c: &Cx, platform: &str, rule: &F, values: &F) -> Read<F> {
    if let Some(shares) = rule.field("shares").filter(|v| truth(Some(v))) {
        return prep(
            prepare::Action::Mark,
            rec! {"duration" => rule.field("durationMs"), "steps" => shares},
        );
    }
    if let Some(fade) = rule.field("fade").filter(|v| truth(Some(v))) {
        let run = timing_of(c, platform, Some(&filled(fade, values)))?;
        let shares = [
            rec! {"offset" => 0., "share" => 1.},
            rec! {"offset" => 1., "share" => 0.},
        ];
        return Ok(rec! {"timing" => run.field("timing"), "shares" => shares});
    }
    let mode = spelled(named(values, rule.at("mode")));
    let Some(steps) = given(rule.at("blink"), &mode) else {
        return gap_of(
            "The platform decides whether the cursor fades",
            rule.field("mode"),
        );
    };
    prep(
        prepare::Action::Mark,
        rec! {"duration" => rule.field("periodMs"), "steps" => steps, "blink" => true},
    )
}

/// The animation of a mark by its rule. The trigger of the fact starts it: for an indicator, the end
/// of the gesture that scrolls. `isShown` says that it was still there when the scroll began.
pub(super) fn mark_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<F> {
    let mut values = arguments_from(rule, fact)?;
    // An indicator that the scroll had to show first stays longer than one that was still there.
    if let Some(first) = rule.field("firstShown").filter(|v| truth(Some(v)))
        && !truth(fact.field("isShown"))
    {
        let name = first.string("wait").unwrap_or_default();
        let wait = coerced(values.field(name));
        let least = coerced(first.field("atLeast"));
        let wait = if wait.is_nan() { wait } else { wait.max(least) };
        values.put(name, F::numeric(wait));
    }
    let property = match rule.string("mark") {
        Some("scrollIndicator") => Some("scrollbarColor"),
        Some("cursor") => Some("caretColor"),
        _ => None,
    }
    .or_gap("A motion value is not known")?;
    let course = course_of(c, platform, rule, &values)?;
    let keyframes = course
        .at("shares")
        .items()
        .iter()
        .map(|row| {
            Ok(rec! {
                "offset" => row.field("offset"),
                "value" => value_of(rule, &values, coerced(row.field("share")))?,
                "easing" => row.field("easing").filter(|v| truth(Some(v))),
            })
        })
        .collect::<Read<Vec<_>>>()?;
    let trigger = given(fact, "trigger").cloned().or_else(|| {
        let kind = rule.field("trigger").filter(|v| truth(Some(v)))?;
        Some(rec! {"kind" => kind})
    });
    Ok(rec! {
        "trigger" => trigger,
        "timing" => course.field("timing"),
        "tracks" => [rec! {"property" => property, "keyframes" => keyframes}],
    })
}
