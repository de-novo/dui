//! A text whose glyphs change one by one (SwiftUI's `contentTransition` with `numericText` and
//! `interpolate`), as measured with scripts/platforms/motion-host-shared/Glyphs.swift. The glyphs are
//! no nodes of the application, so each one is a part inside the new text, which is hidden until all
//! of them are at rest. The old text goes at once.
use super::outlines::box_of;
use super::solved::resting_after;
use super::table::{gap, gap_of, prep};
use super::timing::timing_of;
use super::value::{
    count, finite, held, is, keyword, length, moved, named, px, rec, scaled, truth, way, with,
};
use super::{Cx, F, Read, prepare};

/// A glyph that keeps its character but not its size, in points, has another font.
const SAME: f64 = 0.5;

struct Glyph<'a> {
    source: &'a F,
    sides: [f64; 4],
    ink: [f64; 4],
}
fn constant(property: &str, value: &str) -> F {
    rec! {"property" => property, "keyframes" => held(&keyword(value))}
}
fn blurred(radius: f64) -> F {
    let blur = rec! {"kind" => "blur", "radius" => px(radius)};
    rec! {"kind" => "filters", "operations" => [blur]}
}
fn faded(is_new: bool) -> F {
    let frames = if is_new {
        way(count(0.), count(1.))
    } else {
        way(count(1.), count(0.))
    };
    rec! {"property" => "opacity", "keyframes" => frames}
}
fn turned(part: &str, keyframes: Vec<F>) -> F {
    rec! {"property" => "transform", "part" => part, "keyframes" => keyframes}
}
fn known(source: &F) -> Read<Glyph<'_>> {
    const REASON: &str = "The box or the ink of a glyph is not known";
    let text = source.field("text");
    let both = box_of(Some(source), REASON)
        .and_then(|sides| Ok((sides, box_of(source.field("ink"), REASON)?)));
    match both {
        Ok((sides, ink)) if text.and_then(F::text).is_some() => Ok(Glyph { source, sides, ink }),
        _ => gap_of(REASON, text),
    }
}

/// How many glyphs both texts have in common at their start and at their end.
fn common(before: &[Glyph], after: &[Glyph]) -> Read<[usize; 2]> {
    let texts = |glyphs: &[Glyph]| -> Vec<F> {
        glyphs
            .iter()
            .map(|one| one.source.at("text").clone())
            .collect()
    };
    let (old, new) = (texts(before), texts(after));
    let ids = |texts: &[F]| -> Vec<f64> {
        let id = |text| old.iter().chain(&new).position(|one| one == text);
        texts
            .iter()
            .map(|text| id(text).unwrap_or_default() as f64)
            .collect()
    };
    let input = rec! {"before" => ids(&old), "after" => ids(&new)};
    let ranges = prep(prepare::Action::GlyphRanges, input)?;
    let at = |i: usize| {
        let range = ranges.items().get(i).and_then(F::number);
        range.unwrap_or_default() as usize
    };
    Ok([at(0), at(1)])
}

/// Where a glyph turns and grows: around the middle of its ink.
fn middle(ink: f64, extent: f64, origin: f64) -> f64 {
    ink + extent / 2. - origin
}
/// The node that stands for one glyph. It is seen only while the text changes.
fn part_of(id: &str, glyph: &Glyph, adds: bool) -> F {
    let [x, y, width, height] = glyph.sides;
    let [left, top, wide, high] = glyph.ink;
    let style = |property: &str, value: F| rec! {"property" => property, "value" => value};
    let mut all = vec![style("position", keyword("absolute"))];
    let sides = [
        ("left", x),
        ("top", y),
        ("width", width),
        ("height", height),
        ("transformOriginX", middle(left, wide, x)),
        ("transformOriginY", middle(top, high, y)),
    ];
    all.extend(sides.map(|(property, value)| style(property, length(value, "px"))));
    all.push(style("visibility", keyword("hidden")));
    if adds {
        all.push(style("blendMode", keyword("plus-lighter")));
    }
    rec! {
        "id" => format!("glyph-{id}"),
        "place" => "inside",
        "text" => glyph.source.field("text"),
        "style" => all,
    }
}

fn delayed(spec: Option<&F>, seconds: f64) -> Option<F> {
    if seconds == 0. || seconds.is_nan() {
        return spec.cloned();
    }
    let args = rec! {"animation" => spec, "delay" => seconds};
    Some(rec! {"type" => "delay", "arguments" => args})
}
/// How long an animation of the text takes, in seconds.
fn length_of(c: &Cx, platform: &str, spec: &F) -> Read<f64> {
    let run = timing_of(c, platform, Some(spec))?;
    let timing = run.at("timing");
    if timing.string("iterations") == Some("infinite") {
        return gap("A text that changes again and again has no end at which it is seen itself");
    }
    let read = |key: &str| timing.at(key).number();
    let whole = match read("durationMs") {
        Some(duration) => duration * read("iterations").unwrap_or(1.),
        None => resting_after(c, timing.at("easing"), 1., 0.)? * 1000.,
    };
    Ok((read("delayMs").unwrap_or(0.) + whole) / 1000.)
}
/// Whether new glyphs come from above: the source says that it counts down, or gives the number.
fn is_down(rule: &F, values: &F, previous: Option<&F>) -> Read<bool> {
    let Some(value) = named(values, rule.at("number")) else {
        return Ok(is(named(values, rule.at("down")), true));
    };
    match (finite(Some(value)), finite(previous)) {
        (Some(value), Some(previous)) => Ok(value < previous),
        _ => gap("The number before or after the change is not known"),
    }
}

/// The wait of a glyph. The next one begins a little later, and the last one no later than `most`.
fn wait(index: usize, count: usize, apart: f64, most: f64) -> f64 {
    if count > 1 {
        index as f64 * apart.min(most / (count as f64 - 1.))
    } else {
        0.
    }
}
/// The effects of a glyph that comes or goes on springs of the system, whatever animation the
/// application gives.
fn rolling(rule: &F, side: f64, part: F, glyph: &Glyph, is_new: bool, delay: f64) -> [F; 2] {
    let read = |key: &str| super::value::coerced(rule.field(key));
    let course = |gone: F, there: F| {
        if is_new {
            way(gone, there)
        } else {
            way(there, gone)
        }
    };
    let high = glyph.ink[3];
    let far = if is_new { side } else { -side } * read("away") * high;
    let sharp = course(blurred(read("blur") * high), blurred(0.));
    let scale = read("scale");
    let tracks = [
        faded(is_new),
        turned("scale", course(scaled(scale, scale), scaled(1., 1.))),
        rec! {"property" => "filter", "keyframes" => sharp},
    ];
    let moves = turned("translate", course(moved(0., far), moved(0., 0.)));
    [
        rec! {
            "part" => &part,
            "timing" => delayed(rule.field("fade"), delay),
            "tracks" => tracks,
        },
        rec! {
            "part" => &part,
            "timing" => delayed(rule.field("move"), delay),
            "tracks" => [moves],
        },
    ]
}

/// A glyph that is there before and after the change goes to its new place as the application says.
fn keeping(part: F, glyph: &Glyph, was: &Glyph, spec: &F) -> Read<F> {
    if [2, 3]
        .iter()
        .any(|i: &usize| (glyph.ink[*i] - was.ink[*i]).abs() > SAME)
    {
        return gap_of(
            "A glyph changes its font while the text changes",
            glyph.source.field("text"),
        );
    }
    let [x, y] = [0, 1].map(|i: usize| was.sides[i] - glyph.sides[i]);
    if x == 0. && y == 0. {
        return Ok(rec! {"part" => part});
    }
    let moves = turned("translate", way(moved(x, y), moved(0., 0.)));
    Ok(rec! {"part" => part, "timing" => spec, "tracks" => [moves]})
}

/// The effects of a new text. `glyphs` has those of the text `before` and `after` the change, each
/// with its `text`, the box of a text that has only this glyph, and the box of its `ink`, all in the
/// new text; and the `previousValue` where the source gives the number that is shown.
pub(super) fn glyph_effects(c: &Cx, rule: &F, values: &F, context: &F) -> Read<Vec<F>> {
    let platform = context.string("platform").unwrap_or_default();
    let rule = rule.at("glyphs");
    let Some(spec) = context.field("timing") else {
        return gap(
            "The transition has no animation of its own; the change that shows the content gives it",
        );
    };
    let glyphs = context.at("glyphs");
    let (F::List(old), F::List(new)) = (glyphs.at("before"), glyphs.at("after")) else {
        return gap("The glyphs of the text are not known");
    };
    let before = old.iter().map(known).collect::<Read<Vec<_>>>()?;
    let after = new.iter().map(known).collect::<Read<Vec<_>>>()?;
    // Texts that add up fade over each other as a whole: what they have in common does not move.
    let adds = truth(rule.field("adds"));
    let [start, end] = if adds {
        [0, 0]
    } else {
        common(&before, &after)?
    };
    let side = if !adds && is_down(rule, values, glyphs.field("previousValue"))? {
        -1.
    } else {
        1.
    };
    let read = |key: &str| super::value::coerced(rule.field(key));
    let changing = |all: &[Glyph], is_new: bool| {
        let mut effects = Vec::new();
        for (i, glyph) in all.iter().enumerate() {
            let id = format!("{}-{}", if is_new { "new" } else { "old" }, i + 1);
            let part = part_of(&id, glyph, adds);
            if adds {
                let tracks = [faded(is_new)];
                effects.push(rec! {"part" => part, "timing" => spec, "tracks" => tracks});
            } else {
                let delay = wait(i, all.len(), read("apart"), read("most"));
                effects.extend(rolling(rule, side, part, glyph, is_new, delay));
            }
        }
        effects
    };
    let staying = |name: &str, all: &[Glyph], old: &[Glyph]| {
        let pairs = all.iter().zip(old).enumerate();
        pairs
            .map(|(i, (glyph, was))| {
                let part = part_of(&format!("{name}-{}", i + 1), glyph, false);
                keeping(part, glyph, was, spec)
            })
            .collect::<Read<Vec<_>>>()
    };
    fn rest<'a, 'b>(all: &'a [Glyph<'b>], start: usize, end: usize) -> &'a [Glyph<'b>] {
        all.get(start..all.len().saturating_sub(end)).unwrap_or(&[])
    }
    fn tail<'a, 'b>(all: &'a [Glyph<'b>], end: usize) -> &'a [Glyph<'b>] {
        all.get(all.len().saturating_sub(end)..).unwrap_or(&[])
    }
    // A glyph lies over those before it in the new text, and they lie over the old ones.
    let mut effects = changing(rest(&before, start, end), false);
    effects.extend(staying(
        "first",
        after.get(..start).unwrap_or(&[]),
        before.get(..start).unwrap_or(&[]),
    )?);
    effects.extend(changing(rest(&after, start, end), true));
    effects.extend(staying("last", tail(&after, end), tail(&before, end))?);
    let mut seconds = 0_f64;
    for spec in effects.iter().filter_map(|effect| effect.field("timing")) {
        seconds = seconds.max(length_of(c, platform, spec)?);
    }
    if seconds == 0. {
        return Ok(vec![]);
    }
    let all = rec! {"type" => "linear", "arguments" => rec!{"duration" => seconds}};
    // What adds up does so among the glyphs, and not with what is behind the text.
    let mut tracks = vec![constant("visibility", "hidden")];
    if adds {
        tracks.push(constant("isolation", "isolate"));
    }
    let mut whole = vec![rec! {"timing" => &all, "tracks" => tracks}];
    let mut parts: Vec<&F> = Vec::new();
    for part in effects.iter().filter_map(|effect| effect.field("part")) {
        if !parts.iter().any(|one| one.field("id") == part.field("id")) {
            parts.push(part);
        }
    }
    whole.extend(parts.iter().map(|part| {
        let seen = [constant("visibility", "visible")];
        rec! {"part" => *part, "timing" => &all, "tracks" => seen}
    }));
    whole.extend(effects.iter().filter(|e| e.has("tracks")).cloned());
    let phase = rec! {"phase" => "enter"};
    Ok(whole.into_iter().map(|e| with(&phase, e)).collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_last_glyph_waits_no_longer_than_the_most() {
        assert_eq!(wait(4, 5, 0.1, 0.2), 0.2);
        assert_eq!(wait(0, 1, 0.1, 0.2), 0.);
        assert_eq!(middle(3., 4., 1.), 4.);
    }
}
