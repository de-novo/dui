//! Pictures that follow a level from nothing to full, which an endless progress bar runs through
//! again and again: turned, or cut so that only a part of them shows (source model §9). Content
//! too long for its box, and transitions that begin or end partway.
use super::geometry::extent_of;
use super::table::{Known, arguments_from, gap, gap_at, gap_of, number_of, prep, rule_of};
use super::timing::timing_of;
use super::tracks::{chosen, composed};
use super::transitions::rotate_tracks;
use super::value::{
    count, finite, given, held, is_node, length, moved, named, rec, spelled, transform, truth, way,
    with,
};
use super::{Cx, F, Read, filled, prepare};

fn cut_tracks(c: &Cx, rule: &F, values: &F) -> Read<Vec<F>> {
    let orientation = values.field("clipOrientation");
    let sides = rule.at("sides");
    if !truth(orientation.and_then(|name| named(sides, name))) {
        return gap_of(
            "How the picture follows its level is not known",
            orientation,
        );
    }
    let tracks = prep(
        prepare::Action::ProgressClip,
        rec! {
            "sides" => sides,
            "orientation" => orientation,
            "gravity" => spelled(values.field("gravity")),
            "rtl" => c.rtl,
        },
    )?;
    Ok(tracks.items().to_vec())
}
fn turn_tracks(c: &Cx, platform: &str, values: &F) -> Read<Vec<F>> {
    let read = |name: &str| number_of(platform, values.field(name), name);
    let (from, to) = (read("fromDegrees")?, read("toDegrees")?);
    let pivot = F::List(vec![
        F::numeric(read("pivotX")?),
        F::numeric(read("pivotY")?),
    ]);
    rotate_tracks(platform, &way(from, to), Some(&pivot), Some(&c.origin))
}

/// The endless animation of the node that draws `picture`, a drawable that follows its level.
pub(super) fn level_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<F> {
    let values = arguments_from(rule, fact)?;
    let picture = fact.field("picture");
    let Some(picture) = picture.filter(|v| is_node(Some(v))) else {
        return gap("The picture that shows the progress is not known");
    };
    let name = picture.string("type").unwrap_or_default();
    let follows = rule_of(platform, "levels", name)?;
    let Some(follows) = follows else {
        return gap_of(
            "How the picture follows its level is not known",
            picture.field("type"),
        );
    };
    let drawn = arguments_from(&follows, picture)?;
    let behavior = spelled(named(&values, rule.at("behavior")));
    let Some(mode) = given(rule.at("repeats"), &behavior) else {
        return gap_of("A motion value is not known", rule.field("behavior"));
    };
    let values = with(&values, rec! {"repeatMode" => mode});
    let run = timing_of(c, platform, Some(&filled(rule.at("level"), &values)))?;
    let tracks = if truth(follows.field("sides")) {
        cut_tracks(c, &follows, &drawn)?
    } else {
        turn_tracks(c, platform, &drawn)?
    };
    Ok(rec! {"timing" => run.field("timing"), "tracks" => tracks})
}

fn constant(property: &str, value: &F) -> F {
    rec! {"property" => property, "discrete" => true, "keyframes" => held(value)}
}
fn space_of(platform: &str, spacing: Option<&F>, room: f64) -> Read<f64> {
    let spacing = match spacing {
        Some(record @ F::Record(_)) => {
            let args = record.at("arguments");
            if let Some(fraction) = finite(args.field("fraction")) {
                return Ok(fraction * room);
            }
            args.field("spacing")
        }
        other => other,
    };
    number_of(platform, spacing, "spacing")
}

/// One round of a marquee: a wait before or after a run at a constant speed.
#[derive(Clone, Copy)]
struct Marquee {
    content: f64,
    space: f64,
    speed: f64,
    pause: f64,
    first: f64,
    whole: bool,
    rtl: bool,
    before: bool,
}
struct Round {
    duration: f64,
    distance: f64,
    /// Where the run turns into the wait or the wait into the run.
    turn: f64,
    delay: f64,
}
impl Marquee {
    fn round(self) -> Round {
        // The SDK rounds a negative tie towards positive infinity.
        let space = if self.whole {
            super::value::nearest(self.space)
        } else {
            self.space
        };
        let way = self.content + space;
        let run = way / (self.speed.abs() / 1000.);
        let run = if self.whole { run.ceil() } else { run };
        let duration = self.pause + run;
        let turn = if self.before { self.pause } else { run } / duration;
        Round {
            duration,
            distance: if (self.speed < 0.) == self.rtl {
                -way
            } else {
                way
            },
            turn: if turn > 0. && turn < 1. { turn } else { 0. },
            delay: if self.before {
                self.first - self.pause
            } else {
                0.
            },
        }
    }
}

/// Content too long for its box that runs past it, followed by a copy of itself. The target is the
/// node around the content, inside the box that cuts it: `repeatedCopies` draws its children once
/// more, and both move together. The widths decide how far and how long it runs.
pub(super) fn marquee_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<Option<F>> {
    let values = arguments_from(rule, fact)?;
    let marquee = rule.at("marquee");
    let read = |name: &str| number_of(platform, chosen(&values, marquee, name), name);
    let sizes = fact.at("sizes");
    let content = extent_of(sizes, "content", "x")?;
    let room = extent_of(sizes, "container", "x")?;
    let rounds = read("rounds")?;
    if content <= room || rounds == 0. {
        return Ok(None);
    }
    let space = space_of(platform, chosen(&values, marquee, "spacing"), room)?;
    let (speed, pause) = (read("speed")?, read("pause")?);
    let before = marquee.string("waits") == Some("before");
    // The first wait has its own length, or that of the others unless the marquee starts at once.
    let start = marquee.string("start").unwrap_or_default();
    let first = if !before {
        0.
    } else if values.has(start) {
        number_of(platform, values.field(start), start)?
    } else {
        let at_once = marquee.string("mode").is_some_and(|mode| {
            spelled(values.field(mode)).ends_with(marquee.string("atOnce").unwrap_or("undefined"))
        });
        if at_once { 0. } else { pause }
    };
    let round = Marquee {
        content,
        space,
        speed,
        pause,
        first,
        whole: truth(marquee.field("whole")),
        rtl: c.rtl,
        before,
    }
    .round();
    let end = moved(round.distance, 0.);
    let mut frames = way(moved(0., 0.), &end);
    if round.turn != 0. {
        let value = if before { moved(0., 0.) } else { end };
        frames.insert(1, rec! {"offset" => round.turn, "value" => value});
    }
    let run = rec! {"property" => "transform", "part" => "translate", "keyframes" => frames};
    let iterations = if rounds == f64::INFINITY || rounds < 0. {
        F::Text("infinite".into())
    } else {
        F::numeric(rounds)
    };
    Ok(Some(rec! {
        "trigger" => fact.field("trigger").filter(|v| truth(Some(v))),
        "timing" => rec!{
            "durationMs" => round.duration,
            "delayMs" => (round.delay != 0.).then_some(round.delay),
            "iterations" => iterations,
            "fill" => "none",
        },
        "tracks" => [
            composed(&run, "accumulate"),
            constant("repeatedCopies", &count(2.)),
            constant("repeatedCopyOffsetX", &length(-round.distance, "px")),
        ],
    }))
}

// A transition that begins or ends partway (`CATransition.startProgress` and `endProgress`).

fn mix(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}
/// The value of plain numbers and shares of two ends at a share of the way between them.
fn between(from: &F, to: &F, share: f64) -> F {
    if let Some(start) = from.number() {
        return F::numeric(mix(start, super::value::coerced(Some(to)), share));
    }
    let F::Record(fields) = from else {
        return from.clone();
    };
    F::Record(
        fields
            .iter()
            .map(|(key, value)| (key.clone(), between(value, to.at(key), share)))
            .collect(),
    )
}
fn mixed(from: &F, to: &F, share: f64) -> F {
    let F::List(operations) = from.at("operations") else {
        return between(from, to, share);
    };
    let others = to.at("operations").items();
    let operations = operations
        .iter()
        .enumerate()
        .map(|(i, one)| between(one, others.get(i).unwrap_or(&F::Null), share))
        .collect::<Vec<_>>();
    with(from, rec! {"operations" => operations})
}
fn part_of(start: f64, end: f64, at: f64) -> f64 {
    (at - start) / (end - start)
}
fn none() -> F {
    rec! {"value" => 0., "unit" => "percent"}
}
/// A length of nothing as a percentage, so that it mixes with others.
fn percent(value: &F) -> F {
    let F::List(operations) = value.at("operations") else {
        return value.clone();
    };
    let side = |one: &F| {
        if one.at("value").number() == Some(0.) {
            none()
        } else {
            one.clone()
        }
    };
    let operations = operations
        .iter()
        .map(|operation| {
            let way = operation.at("translate");
            rec! {"translate" => rec!{"x" => side(way.at("x")), "y" => side(way.at("y"))}}
        })
        .collect::<Vec<_>>();
    with(value, rec! {"operations" => operations})
}

/// The part of a transition between two shares of its way.
pub(super) fn partway(effect: &F, start: f64, end: f64) -> Read<F> {
    let tracks = effect
        .field("tracks")
        .or_gap("A motion value is not known")?;
    let cut = |track: &F| {
        let rest = if track.string("property") == Some("opacity") {
            count(1.)
        } else {
            transform(vec![
                rec! {"translate" => rec!{"x" => none(), "y" => none()}},
            ])
        };
        let all = track
            .at("keyframes")
            .items()
            .iter()
            .map(|frame| {
                let value = frame.field("value").unwrap_or(&rest);
                let offset = frame.at("offset").number().unwrap_or(f64::NAN);
                (offset, percent(value))
            })
            .collect::<Vec<_>>();
        let at = |share: f64| {
            let next = all.iter().position(|(offset, _)| *offset >= share);
            let next = next.unwrap_or(0).max(1);
            let (from, value) = all.get(next - 1)?;
            let (to, other) = all.get(next)?;
            Some(mixed(value, other, part_of(*from, *to, share)))
        };
        let mut frames = vec![rec! {"offset" => 0., "value" => at(start)}];
        for (offset, value) in &all {
            if *offset > start && *offset < end {
                frames.push(rec! {"offset" => part_of(start, end, *offset), "value" => value});
            }
        }
        frames.push(rec! {"offset" => 1., "value" => at(end)});
        let track = with(track, rec! {"keyframes" => frames});
        if truth(track.field("part")) {
            composed(&track, "accumulate")
        } else {
            track
        }
    };
    let tracks = tracks.items().iter().map(cut).collect::<Vec<_>>();
    Ok(with(effect, rec! {"tracks" => tracks}))
}
/// The gap of a value that a rule names.
pub(super) fn missing<T>(name: &str) -> Read<T> {
    gap_at("A motion value is not known", name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_spacing_and_rtl_share_the_same_clock() {
        let one = Marquee {
            content: 100.,
            space: -1.5,
            speed: 100.,
            pause: 10.,
            first: 0.,
            whole: true,
            rtl: true,
            before: true,
        };
        let round = one.round();
        assert_eq!(
            [round.duration, round.distance, round.turn, round.delay],
            [1000., 99., 0.01, -10.]
        );
        let other = Marquee {
            space: 0.,
            speed: -100.,
            pause: 0.,
            whole: false,
            before: false,
            ..one
        };
        let round = other.round();
        assert_eq!(
            [round.duration, round.distance, round.turn, round.delay],
            [1000., -100., 0., 0.]
        );
    }
    #[test]
    fn a_part_of_a_transition_starts_between_its_frames() {
        assert_eq!(part_of(0.25, 0.75, 0.5), 0.5);
        assert!(part_of(1., 1., 1.).is_nan());
        let fade = rec! {"tracks" => [
            rec!{"property" => "opacity", "keyframes" => way(count(0.), count(1.))},
        ]};
        let cut = partway(&fade, 0.25, 0.75).expect("part");
        let frames = cut.at("tracks").items()[0].at("keyframes").items();
        assert_eq!(frames, way(count(0.25), count(0.75)));
    }
}
