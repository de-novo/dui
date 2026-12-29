//! A sequence of pictures, as `animationImages` of an image view: each has the same part of the
//! duration and gives way to the next at once, or as the drawable `<animation-list>` of Android
//! (rules/input/motion.v1.json names `AnimationDrawable` under `sources`).
use super::layers::hold;
use super::solved::covering;
use super::table::{Known, gap, gap_of, rule_of};
use super::timing::timing_of;
use super::value::{coerced, given, is, joins, length, named, rec, truth, with};
use super::{Cx, F, Read};

const NO_TIMES: &str = "The time of each picture is not known";

/// The pictures as the background, each for its share of the whole.
fn picture_track(pictures: &[F], starts: &[f64]) -> F {
    let mut frames = pictures
        .iter()
        .zip(starts)
        .map(|(value, start)| rec! {"offset" => *start, "value" => value, "easing" => hold()})
        .collect::<Vec<_>>();
    frames.push(rec! {"offset" => 1., "value" => pictures.last()});
    rec! {"property" => "background", "keyframes" => frames}
}
/// The whole of some lengths, and the share of it before each of them.
fn starts(lengths: &[f64]) -> (f64, Vec<f64>) {
    let whole = lengths.iter().fold(0., |sum, length| sum + length);
    let mut before = 0.;
    let starts = lengths.iter().map(|length| {
        let start = before / whole;
        before += length;
        start
    });
    (whole, starts.collect())
}

/// An `<animation-list>`: each picture has a time of its own, and the list starts again at once
/// or, with `oneshot`, stays at its last picture.
fn listed(pictures: &[F], durations: Option<&[F]>, rounds: F) -> Read<F> {
    let durations = durations.filter(|all| all.len() == pictures.len());
    let durations = durations.filter(|all| !all.iter().any(joins));
    let lengths = durations.or_gap(NO_TIMES)?.iter();
    let lengths = lengths.map(|n| coerced(Some(n))).collect::<Vec<_>>();
    let (whole, starts) = starts(&lengths);
    if !lengths.iter().all(|length| *length >= 0.) || whole == 0. {
        return gap(NO_TIMES);
    }
    let iterations = (rounds.number() != Some(1.)).then_some(rounds);
    Ok(rec! {
        "timing" => rec!{
            "durationMs" => whole,
            "iterations" => iterations,
            "fill" => "forwards",
        },
        "tracks" => [picture_track(pictures, &starts)],
    })
}
fn times(args: &F) -> Option<&[F]> {
    match args.at("durations") {
        F::List(items) => Some(items),
        F::Null | F::Bool(_) | F::Number(_) | F::Text(_) | F::Record(_) => None,
    }
}
fn endless() -> F {
    F::Text("infinite".into())
}

/// An animated image in a view of AppKit: `durations` are the seconds of its pictures, of which the
/// view shows none for less than `shortest`, and `loopCount` its rounds, 0 for no end.
fn played(pictures: &[F], args: &F, shortest: f64) -> Read<F> {
    let durations = times(args).or_gap(NO_TIMES)?;
    let rounds = args.field("loopCount");
    let count = coerced(rounds);
    if rounds.is_none() || count.is_nan() || count < 0. {
        return super::visual::missing("loopCount");
    }
    let durations = durations.iter().map(|seconds| {
        let seconds = coerced(Some(seconds));
        let seconds = if seconds.is_nan() {
            seconds
        } else {
            seconds.max(shortest)
        };
        F::numeric(seconds * 1000.)
    });
    let rounds = rounds.filter(|v| truth(Some(v))).cloned();
    listed(
        pictures,
        Some(&durations.collect::<Vec<_>>()),
        rounds.unwrap_or_else(endless),
    )
}

/// The sequence of pictures of an element. `pictures` are the fills of the element with each of
/// them. They take the place of its background, or lie in a node over the element.
pub(super) fn picture_motion(c: &Cx, platform: &str, fact: &F) -> Read<F> {
    let F::List(pictures) = fact.at("pictures") else {
        return gap("The pictures of the sequence are not known");
    };
    if pictures.is_empty() {
        return gap("The pictures of the sequence are not known");
    }
    // UIKit shows the sequence in place of the element's own picture.
    if truth(fact.field("hasPicture")) {
        return gap("ownPicture");
    }
    let spec = fact.at("spec");
    let args = spec.at("arguments");
    let over = rec! {"id" => "pictures", "place" => "inside", "style" => covering()};
    let place = rec! {
        "trigger" => fact.field("trigger").filter(|v| truth(Some(v))),
        "part" => (!truth(fact.field("asBackground"))).then_some(over),
    };
    if spec.string("type") == Some("animation-list") {
        let once = truth(args.field("oneshot"));
        let usual = if once { F::numeric(1.) } else { endless() };
        let rounds = args.field("rounds").cloned().unwrap_or(usual);
        return Ok(with(&place, listed(pictures, times(args), rounds)?));
    }
    let name = spec.string("type").unwrap_or_default();
    let rule = rule_of(platform, "widgets", name)?;
    let shortest = rule.and_then(|rule| rule.at("shortest").number());
    if let Some(shortest) = shortest.filter(|n| *n != 0.) {
        return Ok(with(&place, played(pictures, args, shortest)?));
    }
    // Both a duration and a count of 0 stand for the default: 30 pictures a second, without end.
    // An animated `UIImage` has a `duration` of its own and no count.
    let seconds = args
        .field("animationDuration")
        .or_else(|| args.field("duration"))
        .filter(|v| truth(Some(v)))
        .cloned();
    let seconds = seconds.unwrap_or_else(|| F::numeric(pictures.len() as f64 / 30.));
    let count = args
        .field("animationRepeatCount")
        .filter(|v| truth(Some(v)));
    let spec = rec! {
        "type" => spec.field("type"),
        "arguments" => rec!{"animationDuration" => seconds, "animationRepeatCount" => count},
    };
    let run = timing_of(c, platform, Some(&spec))?;
    let (_, starts) = starts(&vec![1.; pictures.len()]);
    let run = rec! {
        "timing" => run.field("timing"),
        "tracks" => [picture_track(pictures, &starts)],
    };
    Ok(with(&place, run))
}

/// The part of a control that grows with its progress, by the time or where it stands.
pub(super) fn progress_motion(rule: &F, values: &F) -> Read<F> {
    let progress = rule.at("progress");
    let keyframes = [("from", 0.), ("to", 1.)].map(|(key, offset)| {
        rec! {"offset" => offset, "value" => length(progress.field(key), "pt")}
    });
    let read = |key: &str| named(values, progress.at(key));
    let share = read("at").filter(|v| *v != &F::Null);
    let share = share.map_or(0., |v| coerced(Some(v)));
    if !(0. ..=1.).contains(&share) {
        return gap_of("A motion value is not known", progress.field("at"));
    }
    let own = read("duration");
    let seconds = own.filter(|v| *v != &F::Null);
    let duration = seconds.map_or(1., |v| coerced(Some(v))) * 1000.;
    let still = own.is_none() || is(given(values, "isRunning"), false);
    let timing = rec! {
        "durationMs" => duration,
        "delayMs" => (share != 0.).then_some(-share * duration),
        "paused" => still.then_some(true),
        "fill" => "both",
    };
    let track = rec! {"property" => progress.field("property"), "keyframes" => keyframes};
    Ok(rec! {"timing" => timing, "tracks" => [track]})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_starts_after_those_before_it() {
        assert_eq!(starts(&[100., 300.]), (400., vec![0., 0.25]));
        assert!(listed(&[F::Null], None, endless()).is_err());
    }
}
