//! The values an animation writes: one track per style property (source model §9).
use super::layers::{added, placed};
use super::solved::{axis_of, stretch_filter};
use super::table::{gap_of, number_of, prep, rule_of};
use super::value::{count, given, named, rec, spelled, truth, with, without};
use super::{Cx, F, Read, prepare};

/// What a rule says of a part of the transform.
fn fields(rule: &F) -> F {
    F::Record(
        rule.pairs()
            .iter()
            .filter(|(key, _)| {
                matches!(
                    key.as_str(),
                    "part" | "axis" | "radians" | "turns" | "about" | "fraction"
                )
            })
            .cloned()
            .collect(),
    )
}
fn frame(entry: &F, value: Option<F>) -> F {
    rec! {
        "offset" => entry.field("offset"),
        "value" => value,
        "easing" => entry.field("easing").filter(|v| truth(Some(v))),
    }
}

/// UIKit's keyframes start from whatever value was there before.
fn with_previous(frames: &[F]) -> Read<Vec<F>> {
    let flags = frames
        .iter()
        .map(|frame| truth(frame.field("previous")))
        .collect::<Vec<_>>();
    let mut rows = frames
        .iter()
        .map(|frame| without(frame, &["previous"]))
        .collect::<Vec<_>>();
    if !flags.contains(&true) {
        return Ok(rows);
    }
    let sources = prep(prepare::Action::Previous, rec_list(&flags))?;
    for (i, at) in sources.items().iter().enumerate() {
        if flags.get(i) == Some(&true) {
            let value = at
                .number()
                .and_then(|at| rows.get(at as usize))
                .and_then(|row| row.field("value"))
                .cloned();
            if let Some(row) = rows.get_mut(i) {
                row.assign("value", value.as_ref());
            }
        }
    }
    Ok(rows)
}
fn rec_list(flags: &[bool]) -> F {
    F::List(flags.iter().map(|flag| F::Bool(*flag)).collect())
}

/// A transform part changes only its own amounts, so parts and axes with other timing add
/// up. A frame without a value has the amount the node has without the animation.
pub(super) fn part_track(platform: &str, rule: &F, frames: &[F], unit: Option<&F>) -> Read<F> {
    let rows = frames
        .iter()
        .map(|f| rec! {"value" => f.field("value"), "previous" => f.field("previous")})
        .collect::<Vec<_>>();
    let values = prep(
        prepare::Action::Track,
        rec! {"platform" => platform, "rule" => fields(rule), "unit" => unit, "frames" => rows},
    )?;
    let keyframes = frames
        .iter()
        .enumerate()
        .map(|(i, entry)| match values.items().get(i) {
            None | Some(F::Null) => frame(entry, None),
            Some(value) => with(
                &frame(entry, Some(value.clone())),
                rec! {"composition" => "accumulate"},
            ),
        })
        .collect::<Vec<_>>();
    Ok(rec! {"property" => "transform", "part" => rule.field("part"), "keyframes" => keyframes})
}

/// Any other input has its conversion in the registry of style inputs.
fn converted(c: &Cx, fact: &F, frames: &[F]) -> Read<Vec<F>> {
    let platform = fact.at("platform");
    let input = fact.field("input");
    let mut tracks: Vec<(String, Vec<F>)> = Vec::new();
    for entry in with_previous(frames)? {
        let Some(value) = entry.field("value") else {
            continue;
        };
        let written = c.host.convert(&rec! {
            "platform" => platform,
            "path" => input,
            "value" => value,
            "unit" => fact.field("unit").filter(|v| truth(Some(v))),
            "from" => fact.field("from"),
        })?;
        if let Some(first) = written.at("unresolvedStyle").items().first() {
            return gap_of(first.string("reason").unwrap_or_default(), input);
        }
        for style in written.at("style").items() {
            let property = style.string("property").unwrap_or_default();
            let row = frame(&entry, style.field("value").cloned());
            match tracks.iter_mut().find(|(name, _)| name == property) {
                Some((_, rows)) => rows.push(row),
                None => tracks.push((property.to_owned(), vec![row])),
            }
        }
    }
    if tracks.is_empty() {
        return gap_of("The input writes no style value", input);
    }
    Ok(tracks
        .into_iter()
        .map(|(property, keyframes)| rec! {"property" => property, "keyframes" => keyframes})
        .collect())
}

/// The tracks of an input that is no part of the transform.
fn value_tracks(c: &Cx, fact: &F, rule: Option<&F>, frames: &[F]) -> Read<Vec<F>> {
    let platform = fact.string("platform").unwrap_or_default();
    let input = spelled(fact.field("input"));
    let written = |property: &str, value_of: &dyn Fn(f64) -> Read<F>| {
        let keyframes = with_previous(frames)?
            .iter()
            .map(|entry| {
                let value = entry
                    .field("value")
                    .map(|value| value_of(number_of(platform, Some(value), &input)?))
                    .transpose()?;
                Ok(frame(entry, value))
            })
            .collect::<Read<Vec<_>>>()?;
        Ok(vec![
            rec! {"property" => property, "keyframes" => keyframes},
        ])
    };
    if truth(rule.and_then(|r| r.field("stretch"))) {
        let axis = axis_of(fact.field("axis"))?;
        return written("filter", &|value| stretch_filter(c, axis, value));
    }
    if rule.and_then(|r| r.string("property")) == Some("opacity") {
        return written("opacity", &|value| Ok(count(value)));
    }
    converted(c, fact, frames)
}

/// The tracks that give `input` the values of `frames`.
pub(super) fn tracks_of(c: &Cx, fact: &F, frames: Vec<F>, additive: bool) -> Read<Vec<F>> {
    let platform = fact.string("platform").unwrap_or_default();
    let input = fact.field("input");
    let rule = rule_of(platform, "properties", &spelled(input))?;
    let rule = rule.as_ref();
    if let Some(open) = rule.and_then(|r| r.string("open")) {
        return gap_of(open, input);
    }
    let mut frames = frames;
    if let Some(rule) = rule.filter(|r| truth(r.field("placed"))) {
        frames = placed(frames, fact.field("place"), rule.field("axis"), additive)?;
    }
    if additive {
        frames = added(frames, rule)?;
    }
    if let Some(rule) = rule.filter(|r| truth(r.field("part"))) {
        if c.own_transform {
            return gap_of("mixedTransform", input);
        }
        return Ok(vec![part_track(
            platform,
            rule,
            &frames,
            fact.field("unit"),
        )?]);
    }
    let tracks = value_tracks(c, fact, rule, &frames)?;
    if !additive {
        return Ok(tracks);
    }
    Ok(tracks.iter().map(|track| composed(track, "add")).collect())
}
/// The track with every keyframe composed as `how`.
pub(super) fn composed(track: &F, how: &str) -> F {
    let keyframes = track
        .at("keyframes")
        .items()
        .iter()
        .map(|frame| with(frame, rec! {"composition" => how}))
        .collect::<Vec<_>>();
    with(track, rec! {"keyframes" => keyframes})
}

/// The properties that a change of these inputs moves, without values: the two states of
/// the change give them.
pub(super) fn changed_properties(c: &Cx, platform: &str, inputs: &[F]) -> Read<Vec<F>> {
    let mut properties: Vec<F> = Vec::new();
    for written in inputs {
        let input = spelled(Some(written));
        let rule = rule_of(platform, "properties", &input)?.unwrap_or(F::Null);
        let writes = if let Some(property) = rule.field("property").filter(|v| truth(Some(v))) {
            vec![property.clone()]
        } else if truth(rule.field("part")) {
            vec![F::Text("transform".into())]
        } else {
            c.host
                .writes(platform, &input)?
                .into_iter()
                .map(F::Text)
                .collect()
        };
        if writes.is_empty() {
            return gap_of("The input writes no style value", Some(written));
        }
        for property in writes {
            if !properties.contains(&property) {
                properties.push(property);
            }
        }
    }
    Ok(properties)
}
/// The value that the rule names, else the word of the rule itself.
pub(super) fn chosen<'a>(values: &'a F, rule: &'a F, key: &str) -> Option<&'a F> {
    named(values, rule.at(key))
        .filter(|v| *v != &F::Null)
        .or_else(|| given(rule, key))
}
