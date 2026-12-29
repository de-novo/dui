//! The effects of Apple's symbols, such as `bounce`, `wiggle` and `replace`, as animations of
//! the node of the symbol or of the nodes of its layers. The rules hold frames of 1/60 second,
//! as measured with scripts/platforms/uikit-motion-host.
use super::table::{FINAL, Known, Math, gap, gap_at, gap_of, rule_of};
use super::tracks::part_track;
use super::value::{coerced, count as amount, given, is_node, rec, truth, with};
use super::waves::{Round, Wave};
use super::{Cx, F, Read};
use crate::motion::table;

const FRAME: f64 = 1000. / 60.;
/// Layers follow each other by up to 3 frames, and by 9 from the first to the last.
const STEP: [f64; 2] = [3., 9.];

fn time_of(frames: f64, speed: f64) -> f64 {
    frames * FRAME / speed
}

/// A layer that moves by itself. A symbol that moves as a whole is one.
struct Layer {
    node: Option<F>,
    index: usize,
    count: usize,
    step: f64,
}
const ALONE: Layer = Layer {
    node: None,
    index: 0,
    count: 1,
    step: 0.,
};

/// Where a value at a frame of an animation lies in it, as layers follow each other in `order`.
fn offset(order: Option<&str>, at: f64, end: f64, last: f64, is_last: bool, layer: &Layer) -> f64 {
    let (index, count, step) = (layer.index as f64, layer.count as f64, layer.step);
    let earlier = (count - 1. - index) * step;
    let frame = match order {
        Some("late") if !is_last => at + index * step,
        Some("lateReversed") if !is_last => at + earlier,
        Some("early") if is_last => at - earlier,
        Some("slower") => at * (1. - ((count - 1.) * step) / last) + index * step,
        _ => at,
    };
    let offset = frame / end;
    if offset > 1. { 1. } else { offset }
}

/// The keyframes of values at `frames` of an animation that ends at `end`.
fn framed(track: &F, order: Option<&str>, layer: &Layer, end: f64) -> Read<Vec<F>> {
    let (values, curves, frames) = (
        track.at("values").items(),
        track.at("curves").items(),
        track.at("frames").items(),
    );
    let last = coerced(frames.last());
    let mut inner: Vec<(f64, F)> = Vec::new();
    for (index, value) in values.iter().enumerate() {
        let is_last = index + 1 == frames.len();
        let at = offset(order, coerced(frames.get(index)), end, last, is_last, layer);
        let easing = curves
            .get(index)
            .filter(|curve| truth(Some(curve)))
            .map(|curve| rec! {"kind" => "cubicBezier", "points" => curve});
        inner.push((
            at,
            rec! {"offset" => at, "value" => value, "easing" => easing},
        ));
    }
    let (Some((first, _)), Some((final_at, _))) = (inner.first(), inner.last()) else {
        return gap(FINAL);
    };
    let hold = |offset: f64, value: Option<&F>| rec! {"offset" => offset, "value" => value};
    let first = (*first > 0.).then(|| hold(0., values.first()));
    let last = (*final_at < 1.).then(|| hold(1., values.last()));
    Ok(first
        .into_iter()
        .chain(inner.into_iter().map(|(_, frame)| frame))
        .chain(last)
        .collect())
}

/// What the values of 0 to 1 of an effect that turns or moves the symbol stand for.
#[derive(Clone, Copy)]
enum Mover {
    Turns { turn: f64, degrees: f64 },
    Moves { x: f64, y: f64, distance: f64 },
}
impl Mover {
    fn new(math: Math, effect: &Effect, point_size: Option<&F>, rtl: bool) -> Read<Self> {
        let Effect { rule, given, .. } = effect;
        let way = effect.way.as_deref().unwrap_or("undefined");
        let turn = super::value::given(rule.at("directions"), way);
        let known = |value: Option<&F>, what: &str| {
            value
                .filter(|value| *value != &F::Null)
                .map(|value| coerced(Some(value)))
                .or_gap_at(FINAL, what)
        };
        if let Some(turn) = turn.and_then(F::number) {
            let degrees = coerced(rule.field("degrees"));
            return Ok(Self::Turns { turn, degrees });
        }
        let [x, y] = match turn {
            Some(turn) => [0, 1].map(|axis| coerced(turn.items().get(axis))),
            None => {
                let angle = known(given.field("angle"), "angle")? * std::f64::consts::PI / 180.;
                [math.cos(angle), math.sin(angle)]
            }
        };
        let mirrored = rtl && matches!(way, "forward" | "backward");
        let size = known(given.field("pointSize").or(point_size), "pointSize")?;
        Ok(Self::Moves {
            x: if mirrored { -x } else { x },
            y,
            distance: coerced(rule.field("distance")) * size,
        })
    }
    fn rule(self) -> F {
        let part = match self {
            Self::Turns { .. } => "rotate",
            Self::Moves { .. } => "translate",
        };
        rec! {"part" => part}
    }
    fn at(self, value: Option<&F>) -> F {
        let value = coerced(value);
        match self {
            Self::Turns { turn, degrees } => F::numeric(value * turn * degrees),
            Self::Moves { x, y, distance } => {
                rec! {"x" => value * x * distance, "y" => value * y * distance}
            }
        }
    }
}

/// What a group of tracks shows on one layer, `rest` frames longer than it moves.
fn shown(
    platform: &str,
    form: &F,
    layer: &Layer,
    rest: f64,
    mover: Option<Mover>,
) -> Read<(f64, Vec<F>)> {
    let given = form.at("tracks").items();
    let length = given.iter().fold(f64::NEG_INFINITY, |most, track| {
        most.max(coerced(track.at("frames").items().last()))
    });
    let end = length + rest;
    let order = form.string("layers");
    let mut tracks = Vec::new();
    for track in given {
        let frames = framed(track, order, layer, end)?;
        if let Some(property) = track.field("property").filter(|v| truth(Some(v))) {
            let frames: Vec<F> = frames
                .iter()
                .map(|frame| {
                    let value = rec! {"kind" => "number", "value" => frame.field("value")};
                    with(frame, rec! {"value" => value})
                })
                .collect();
            tracks.push(rec! {"property" => property, "keyframes" => frames});
            continue;
        }
        let pt = F::Text("pt".into());
        tracks.push(match mover {
            Some(mover) => {
                let frames: Vec<F> = frames
                    .iter()
                    .map(|frame| with(frame, rec! {"value" => mover.at(frame.field("value"))}))
                    .collect();
                part_track(platform, &mover.rule(), &frames, Some(&pt))?
            }
            None => part_track(platform, track, &frames, Some(&pt))?,
        });
    }
    Ok((end, tracks))
}

/// The name of an effect, `bounce.up.byLayer`, as its parts.
struct Effect {
    rule: F,
    name: String,
    way: Option<String>,
    words: Vec<String>,
    given: F,
}
impl Effect {
    fn new(platform: &str, effect: &F, phase: Option<&F>) -> Read<Self> {
        let spelling = if is_node(Some(effect)) {
            effect.string("type")
        } else {
            effect.text()
        };
        let Some(spelling) = spelling else {
            return gap("The effect is not known");
        };
        let mut words = spelling.split('.');
        let kind = words.next().unwrap_or_default();
        let words: Vec<String> = words.map(str::to_owned).collect();
        let name = match (kind, phase.filter(|v| truth(Some(v)))) {
            ("automatic", Some(phase)) => match phase.text() {
                Some("enter") => "appear",
                Some("exit") => "disappear",
                _ => "undefined",
            },
            _ => kind,
        }
        .to_owned();
        let Some(rule) = rule_of(platform, "symbols", &name)? else {
            return gap_at("The effect is not known", kind);
        };
        if let Some(open) = rule.string("open") {
            return gap_at(open, name);
        }
        let all: Vec<&str> = rule.at("ways").items().iter().filter_map(F::text).collect();
        let ways: Vec<&String> = words
            .iter()
            .filter(|word| all.contains(&word.as_str()))
            .collect();
        let known = |word: &str| {
            all.contains(&word)
                || matches!(word, "byLayer" | "wholeSymbol")
                || rule.field("wave").is_some_and(|wave| {
                    matches!(word, "reversing" | "nonReversing") || wave.field(word).is_some()
                })
        };
        if let Some(other) = words.iter().find(|word| !known(word)) {
            let reason = if other == "magic" {
                "symbolMagic"
            } else {
                "The effect is not known"
            };
            return gap_at(reason, other);
        }
        if truth(rule.field("chosen")) && ways.is_empty() {
            return gap_at("symbolWay", name);
        }
        let way = ways
            .last()
            .map(|way| way.to_string())
            .or_else(|| all.first().map(|way| (*way).to_owned()));
        Ok(Self {
            given: effect.at("arguments").clone(),
            name,
            way,
            words,
            rule,
        })
    }
    fn has(&self, word: &str) -> bool {
        self.words.iter().any(|one| one == word)
    }
    /// What the rule says about the way of the effect.
    fn way(&self) -> Option<&F> {
        given(&self.rule, self.way.as_deref()?)
    }
}

/// The layers that move by themselves.
fn layers_of(effect: &Effect, layers: Option<&F>) -> Read<Vec<Layer>> {
    let Effect { rule, name, .. } = effect;
    if effect.has("wholeSymbol") {
        return Ok(vec![ALONE]);
    }
    if rule.field("wave").is_some() && layers.is_none() {
        return gap_at("symbolLayers", name);
    }
    let nodes: Vec<Option<F>> = match layers {
        Some(F::List(layers)) => layers.iter().cloned().map(Some).collect(),
        Some(_) => return gap_at("symbolLayers", name),
        None => vec![None],
    };
    if truth(rule.field("grouped")) && nodes.len() > 1 {
        return gap_at("symbolGroups", name);
    }
    let [most, all] = match rule.field("step").map(F::items) {
        Some([most, all]) => [coerced(Some(most)), coerced(Some(all))],
        _ => STEP,
    };
    let count = nodes.len();
    let step = if count > 1 {
        most.min(all / (count as f64 - 1.))
    } else {
        0.
    };
    Ok(nodes
        .into_iter()
        .enumerate()
        .map(|(index, node)| Layer {
            node: node.filter(|node| truth(Some(node))),
            index,
            count,
            step,
        })
        .collect())
}

/// How often the effect runs: `count`, the `rest` in frames between two rounds, or without end.
/// In SwiftUI a new value runs one round, and a switch keeps the effect going while it is on.
struct Rounds {
    speed: f64,
    count: f64,
    rest: f64,
    is_paused: bool,
    is_continuous: bool,
}
fn rounds_of(platform: &str, effect: &Effect, options: &F, runs: Option<&F>) -> Read<Rounds> {
    let speed = options.field("speed").map_or(1., |v| coerced(Some(v)));
    if speed.is_nan() || speed <= 0. {
        return gap_at(FINAL, "speed");
    }
    let views = table(platform)?.at("symbolViews");
    let started = match runs.and_then(F::text) {
        Some("value") => Some("none"),
        Some("active") => Some("continuous"),
        _ => None,
    };
    let chosen = given(options, "repeat")
        .cloned()
        .or_else(|| started.map(|way| F::Text(way.into())))
        .or_else(|| given(views.at("repeats"), &effect.name).cloned())
        .unwrap_or_else(|| F::Text("none".into()));
    let count = match (chosen.number(), chosen.text()) {
        (Some(count), _) => count,
        (None, Some("none")) => 1.,
        (None, _) => f64::INFINITY,
    };
    let delay = options.field("delay");
    // A pause keeps its length at any speed.
    let rest = match delay {
        None => given(&effect.rule, "pause").map_or(0., |v| coerced(Some(v))),
        Some(delay) => (coerced(Some(delay)) * 1000.) / FRAME,
    } * speed;
    if rest.is_nan() {
        return gap_at(FINAL, "delay");
    }
    let form = effect.way().unwrap_or(&effect.rule);
    Ok(Rounds {
        speed,
        count,
        rest,
        is_paused: delay.is_some(),
        is_continuous: chosen.text() == Some("continuous") && truth(form.field("then")),
    })
}

fn wave_of(effect: &Effect, layer: &Layer, rounds: &Rounds) -> Read<Vec<Round>> {
    let Effect {
        rule, words, way, ..
    } = effect;
    let wave = rule.at("wave");
    let low = words
        .iter()
        .rev()
        .find_map(|word| wave.field(word))
        .or(wave.field("dimInactiveLayers"));
    let reversing = words
        .iter()
        .rfind(|word| matches!(word.as_str(), "reversing" | "nonReversing"))
        .is_some_and(|word| word == "reversing");
    let cumulative = way.as_deref() == Some("cumulative");
    let form = rule.at(if reversing { "reversing" } else { "iterative" });
    let by_count = |key: &str| {
        given(form.at(key), &layer.count.to_string())
            .map(|value| coerced(Some(value)))
            .or_gap("symbolCount")
    };
    let trail = if cumulative { 0. } else { by_count("trails")? };
    let span = match (cumulative, reversing) {
        (true, _) => 0.,
        (false, true) => by_count("halves")?,
        (false, false) => coerced(form.field("share")),
    };
    Ok(Wave {
        index: layer.index,
        count: layer.count,
        fade: coerced(rule.field("fade")),
        spread: coerced(rule.field("spread")),
        cumulative,
        reversing,
        trail,
        span,
        low: coerced(low),
        paused: rounds.is_paused,
        rest: rounds.rest,
        rounds: rounds.count,
        ending: coerced(rule.field("ending")),
    }
    .play())
}

/// The rounds of one layer, one after the other: how it begins and what repeats. Each has the
/// frames by which it is late.
fn rounds_for(
    platform: &str,
    effect: &Effect,
    mover: Option<Mover>,
    layer: &Layer,
    rounds: &Rounds,
) -> Read<Vec<(Round, f64)>> {
    let rule = &effect.rule;
    if rule.field("wave").is_some() {
        return Ok(wave_of(effect, layer, rounds)?
            .into_iter()
            .map(|round| (round, 0.))
            .collect());
    }
    let turns = matches!(mover, Some(Mover::Turns { .. }));
    let ways = if turns {
        rule.field("turned")
    } else {
        effect.way()
    };
    let form = |name: &str| {
        ways.and_then(|ways| ways.field(name))
            .or(rule.field(name))
            .or_gap("The effect is not known")
    };
    let played = |form: &F, layer: &Layer, rest: f64, count: f64| {
        let (frames, tracks) = shown(platform, form, layer, rest, mover)?;
        Read::Ok(Round {
            frames,
            count,
            tracks,
        })
    };
    if !rounds.is_continuous {
        let rest = if rounds.count == 1. { 0. } else { rounds.rest };
        return Ok(vec![(
            played(form("once")?, layer, rest, rounds.count)?,
            0.,
        )]);
    }
    // Here a layer that is late stays so: it runs the whole effect by a clock of its own.
    Ok(vec![
        (
            played(form("first")?, &ALONE, 0., 1.)?,
            layer.index as f64 * layer.step,
        ),
        (played(form("then")?, &ALONE, 0., f64::INFINITY)?, 0.),
    ])
}

fn both(frames: f64, speed: f64) -> F {
    rec! {"durationMs" => time_of(frames, speed), "fill" => "both"}
}

fn replaced(
    platform: &str,
    effect: &Effect,
    layer: &Layer,
    phase: Option<&F>,
    speed: f64,
) -> Read<Option<F>> {
    let phase = phase
        .filter(|phase| *phase != &F::Null)
        .or_gap("The fact does not say whether the symbol comes or goes")?;
    let form = effect.way().and_then(|way| way.field(phase.text()?));
    // The old symbol of `offUp` goes at once.
    let Some(form) = form.filter(|form| truth(Some(form))) else {
        return Ok(None);
    };
    let (frames, mut tracks) = shown(platform, form, layer, 0., None)?;
    if let Some(begin) = form.field("begin").filter(|v| truth(Some(v))) {
        let hidden = rec! {"kind" => "steps", "count" => 1., "position" => "jumpEnd"};
        tracks.push(rec! {
            "property" => "opacity",
            "keyframes" => [
                rec! {"offset" => 0., "value" => amount(0.), "easing" => hidden},
                rec! {"offset" => coerced(Some(begin)) / frames, "value" => amount(1.)},
                rec! {"offset" => 1., "value" => amount(1.)},
            ],
        });
    }
    Ok(Some(
        rec! {"timing" => both(frames, speed), "tracks" => tracks},
    ))
}

/// The animations of the `effect` of a fact. `options` are those of the effect (`speed`,
/// `repeat`: a number, `none`, `periodic` or `continuous`, and `delay`), `layers` the nodes of the
/// symbol's layers from the first to the last, each with the box of the symbol, and `removed` that
/// the effect ends. `runs` is how a view of SwiftUI starts it: by a new `value`, or `active` while
/// a switch is on.
pub(super) fn symbol_motion(c: &Cx, platform: &str, fact: &F) -> Read<Vec<F>> {
    let phase = fact.field("phase");
    let runs = fact.field("runs");
    let Some(name) = fact.field("effect") else {
        return gap_of("The effect is not known", None);
    };
    let effect = Effect::new(platform, name, phase)?;
    let rounds = rounds_of(platform, &effect, fact.at("options"), runs)?;
    let mover = effect
        .rule
        .field("directions")
        .map(|_| Mover::new(c.math, &effect, fact.field("pointSize"), c.rtl))
        .transpose()?;
    // An effect that is removed goes back only where it stays; another ends its round.
    let removes = truth(fact.field("removed"));
    let removed = effect
        .way()
        .and_then(|way| way.field("removed"))
        .filter(|removed| truth(Some(removed)));
    if removes {
        let goes_back = table(platform)?.at("symbolViews").field("goesBack");
        if removed.is_none() || !(truth(runs) || truth(goes_back)) {
            return Ok(vec![]);
        }
    }
    let mut out = Vec::new();
    for layer in layers_of(&effect, given(fact, "layers"))? {
        let node = rec! {"node" => layer.node.clone()};
        let mut add = |animation: F| out.push(with(&animation, node.clone()));
        if effect.name == "replace" {
            replaced(platform, &effect, &layer, phase, rounds.speed)?
                .into_iter()
                .for_each(add);
            continue;
        }
        if let (true, Some(removed)) = (removes, removed) {
            let (frames, tracks) = shown(platform, removed, &layer, 0., None)?;
            add(rec! {"timing" => both(frames, rounds.speed), "tracks" => tracks});
            continue;
        }
        let mut begin = 0.;
        for (round, late) in rounds_for(platform, &effect, mover, &layer, &rounds)? {
            begin += late;
            let delay = time_of(begin, rounds.speed);
            let repeats = match round.count {
                1. => None,
                f64::INFINITY => Some(F::Text("infinite".into())),
                count => Some(F::numeric(count)),
            };
            if round.count != f64::INFINITY {
                begin += round.frames * round.count;
            }
            let timing = rec! {
                "durationMs" => time_of(round.frames, rounds.speed),
                "delayMs" => (delay != 0.).then_some(delay),
                "iterations" => repeats,
                "fill" => truth(effect.rule.field("stays")).then_some("both"),
            };
            add(rec! {"timing" => timing, "tracks" => round.tracks});
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_delayed_layer_holds_the_last_point() {
        let layer = Layer {
            node: None,
            index: 2,
            count: 3,
            step: 3.,
        };
        assert_eq!(offset(Some("late"), 0., 20., 20., false, &layer), 0.3);
        assert_eq!(offset(Some("late"), 20., 20., 20., true, &layer), 1.);
        assert_eq!(time_of(3., 2.), 25.);
    }
}
