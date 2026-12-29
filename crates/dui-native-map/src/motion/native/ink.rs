//! The ink of a press. The platform paints it under the content of the control, so it is a
//! node of its own. A free circle is a round node around the middle of the control. One that the
//! control cuts off covers the control and is cut to the circle. The sparkling ink is a soft
//! circle of light that grows from the finger to the middle of the control, with glitter in its
//! rim (the `ripple` paint of the model). The place of the press counts in pixels from the middle.
use super::solved::covering;
use super::table::{FINAL, Known, Math, arguments_from, gap};
use super::timing::{change_timing, curve_of, timing_of};
use super::value::{
    coerced, count as number, given, is, joins, keyword, length, named, px, rec, transform, truth,
    with, without,
};
use super::visual::missing;
use super::{Cx, F, Read, filled};

const PLACE: &str = "The place of the press is known only in playback";
const RADIUS: &str = "The radius of the splash follows from the size of the control";

/// Numbers of the source have few digits; more are left over from the arithmetic.
fn plain(value: f64) -> f64 {
    let scaled = value * 1e12;
    let low = scaled.floor();
    let rounded = if scaled - low >= 0.5 {
        (low + 1.).copysign(scaled)
    } else {
        low
    };
    rounded / 1e12
}

fn trigger_of(fact: &F) -> F {
    fact.field("trigger")
        .cloned()
        .unwrap_or_else(|| rec! {"kind" => "gesture"})
}
/// The place of the finger, where the fact knows it.
fn press_of(fact: &F) -> Option<[f64; 2]> {
    let at = fact.at("press").field("at").filter(|at| truth(Some(at)))?;
    let side = |axis| at.items().get(axis).and_then(F::number);
    let at = [0, 1].map(|axis| side(axis).unwrap_or(f64::NAN));
    at.iter().all(|side| side.is_finite()).then_some(at)
}

/// The two parts of a curve that meet where it is half way.
struct Parted {
    at: f64,
    before: F,
    after: F,
}
fn parted(math: Math, [x1, y1, x2, y2]: [f64; 4]) -> Parted {
    let (mut low, mut high) = (0_f64, 1_f64);
    for _ in 0..50 {
        let t = (low + high) / 2.;
        let y = 3. * (1. - t).powi(2) * t * y1 + 3. * (1. - t) * t * t * y2 + (math.pow)(t, 3.);
        if y < 0.5 {
            low = t;
        } else {
            high = t;
        }
    }
    let axis = |a: f64, b: f64| {
        let mix = |x: f64, y: f64| x + (y - x) * low;
        let (start, inner, end) = (mix(0., a), mix(a, b), mix(b, 1.));
        let (left, right) = (mix(start, inner), mix(inner, end));
        let point = mix(left, right);
        let shares = [
            start / point,
            left / point,
            (right - point) / (1. - point),
            (end - point) / (1. - point),
        ];
        (point, shares.map(plain))
    };
    let (at, x) = axis(x1, x2);
    let (_, y) = axis(y1, y2);
    let curve =
        |a: usize, b: usize| rec! {"kind" => "cubicBezier", "points" => [x[a], y[a], x[b], y[b]]};
    Parted {
        at,
        before: curve(0, 1),
        after: curve(2, 3),
    }
}

/// Comes, stays and goes in times that count by their weights.
fn comes_and_goes(weights: &F) -> F {
    let weights: Vec<f64> = weights.items().iter().map(|w| coerced(Some(w))).collect();
    let all = weights.iter().fold(0., |sum, weight| sum + weight);
    let weight = |index: usize| weights.get(index).copied().unwrap_or(f64::NAN);
    let keyframes: Vec<F> = [
        (0., 0.),
        (weight(0), 1.),
        (weight(0) + weight(1), 1.),
        (all, 0.),
    ]
    .into_iter()
    .map(|(at, value)| rec! {"offset" => plain(at / all), "value" => number(value)})
    .collect();
    rec! {"property" => "opacity", "keyframes" => keyframes}
}

/// The keyframes of a paint: the circle grows for a share of the time and is in the middle of
/// the control when it is half grown.
fn growth(c: &Cx, platform: &str, grows: &F, paint: impl Fn(f64) -> F) -> Read<F> {
    let curve = curve_of(platform, grows.field("curve"))?;
    let points = curve.at("points").items();
    let points = [0, 1, 2, 3].map(|index| coerced(points.get(index)));
    let Parted { at, before, after } = parted(c.math, points);
    let share = coerced(grows.field("share"));
    let frame = |offset: f64, grown: f64, easing: Option<F>| {
        let layers = [rec! {"paint" => paint(grown)}];
        rec! {
            "offset" => plain(offset),
            "value" => rec!{"kind" => "fillLayers", "layers" => layers},
            "easing" => easing,
        }
    };
    let keyframes = [
        frame(0., 0., Some(before)),
        frame(share * at, 0.5, Some(after)),
        frame(share, 1., None),
        frame(1., 1., None),
    ];
    Ok(rec! {"property" => "fillLayers", "keyframes" => keyframes})
}

/// The animations of the sparkling ink of a rule. `press.at` is where the finger is. A finger
/// that stays changes nothing.
pub(super) fn sparkle_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<Vec<F>> {
    let values = arguments_from(rule, fact)?;
    let sparkle = rule.at("sparkle");
    let known = |key: &str| {
        given(&values, sparkle.string(key).unwrap_or_default())
            .or_gap_at(FINAL, sparkle.string(key).unwrap_or_default())
    };
    let color = known("color")?;
    if !is(named(&values, sparkle.at("cut")), true) {
        return gap(
            "Sparkling ink that its control does not cut off goes past the box its noise counts from",
        );
    }
    let press = press_of(fact).or_gap(PLACE)?;
    let part = |key: &str| coerced(sparkle.field(key));
    let radius = radius_of(sparkle, &values)?;
    let reach = |count: f64| match radius {
        // Half of the diagonal of a box: a circle in percent counts from the diagonal by √2.
        None => {
            let half = 100. * std::f64::consts::FRAC_1_SQRT_2 * (part("reach") * count);
            rec! {"value" => half, "unit" => "percent"}
        }
        Some(radius) => px(radius * part("reach") * count),
    };
    let ripple = |grown: f64| {
        // The circle is in the middle once it is half grown.
        let [x, y] = press.map(|offset| {
            let offset = if grown < 0.5 {
                offset * (1. - 2. * grown)
            } else {
                0.
            };
            rec! {"alignment" => 0.5, "offset" => px(offset)}
        });
        rec! {
            "kind" => "ripple",
            "center" => rec!{"x" => x, "y" => y},
            "radius" => reach(grown),
            "softness" => sparkle.field("softness"),
        }
    };
    let glitter = sparkle.at("glitter");
    let light = without(glitter, &["shows", "thickness", "grain"]);
    let seed = known("seed")?;
    if joins(seed) {
        return missing(sparkle.string("seed").unwrap_or_default());
    }
    let seed = coerced(Some(seed));
    let grains = |grown: f64| {
        let more = rec! {
            "thickness" => reach(coerced(glitter.field("thickness"))),
            "grain" => px(coerced(glitter.field("grain"))),
            "phase" => seed + grown,
        };
        with(&light, more)
    };
    let mut style = covering().items().to_vec();
    if let Some(corner) = named(&values, sparkle.at("corner")).filter(|v| truth(Some(v))) {
        style.push(rec! {"property" => "borderRadius", "value" => length(corner, "px")});
    }
    style.push(rec! {"property" => "opacity", "value" => number(0.)});
    let layer = |id: &str, weights: &F, growing: F| {
        rec! {
            "trigger" => trigger_of(fact),
            "part" => rec!{"id" => id, "place" => "under", "style" => &F::List(style.clone())},
            "timing" => rec!{"durationMs" => sparkle.field("ms")},
            "tracks" => [growing, comes_and_goes(weights)],
        }
    };
    let grows = sparkle.at("grows");
    let ink = growth(c, platform, grows, |grown| {
        with(&ripple(grown), rec! {"color" => color})
    })?;
    let light = growth(c, platform, grows, |grown| {
        with(&ripple(grown), rec! {"glitter" => grains(grown)})
    })?;
    Ok(vec![
        layer("splash", sparkle.at("shows"), ink),
        layer("splash-glitter", glitter.at("shows"), light),
    ])
}

/// The circle of a splash: its size, the part of it that is there from the start, and where the
/// press was.
struct Circle<'a> {
    radius: Option<f64>,
    beyond: f64,
    start: f64,
    place: [f64; 2],
    corner: Option<&'a F>,
    moves: bool,
}
impl Circle<'_> {
    /// A circle of its own, which a scale brings to its size.
    fn free(&self) -> Read<(Vec<F>, F)> {
        let radius = self.radius.or_gap(RADIUS)?;
        let full = radius + self.beyond;
        let style = |property: &str, value: F| rec! {"property" => property, "value" => value};
        let half = || length(50., "percent");
        let size = || length(2. * full, "px");
        let style = vec![
            style("position", keyword("absolute")),
            style("top", half()),
            style("left", half()),
            style("width", size()),
            style("height", size()),
            style("borderRadius", half()),
        ];
        let at = |progress: f64| {
            let first = self.start * radius;
            let scale = (first + (full - first) * progress) / full;
            let mut operations = vec![rec! {"scale" => rec!{"x" => scale, "y" => scale}}];
            if self.place.iter().any(|offset| *offset != 0.) {
                let [x, y] = self.place.map(|offset| px(offset * (1. - progress)));
                operations.push(rec! {"translate" => rec!{"x" => x, "y" => y}});
            }
            // The middle of the node goes to its corner, which stands in the middle of the
            // control.
            let back = || rec! {"value" => -50., "unit" => "percent"};
            operations.push(rec! {"translate" => rec!{"x" => back(), "y" => back()}});
            transform(operations)
        };
        Ok((style, grown("transform", at)))
    }
    /// The part of the circle inside the control. Without a radius it goes to the corners.
    fn cut(&self) -> (Vec<F>, F) {
        let sized = |progress: f64| {
            let reach = self.start + (1. - self.start) * progress;
            let more = progress * self.beyond;
            let Some(radius) = self.radius else {
                let size = 100. * std::f64::consts::FRAC_1_SQRT_2 * reach;
                let corners = rec! {"value" => size, "unit" => "percent"};
                return if more != 0. {
                    rec! {"sum" => [corners, px(more)]}
                } else {
                    corners
                };
            };
            px(radius * reach + more)
        };
        let at = |progress: f64| {
            let [x, y] = self.place.map(|offset| {
                let offset = if self.moves {
                    offset * (1. - progress)
                } else {
                    offset
                };
                rec! {"alignment" => 0.5, "offset" => px(offset)}
            });
            let center = rec! {"x" => x, "y" => y};
            let circle = rec! {"radius" => sized(progress), "center" => center};
            let shape = rec! {"shape" => rec!{"circle" => circle}};
            rec! {"kind" => "clipShape", "clips" => [shape]}
        };
        let mut style = covering().items().to_vec();
        if let Some(corner) = self.corner {
            style.push(rec! {"property" => "borderRadius", "value" => length(corner, "px")});
        }
        (style, grown("clipShape", at))
    }
}
fn grown(property: &str, at: impl Fn(f64) -> F) -> F {
    let keyframes = [0., 1.].map(|offset| rec! {"offset" => offset, "value" => at(offset)});
    rec! {"property" => property, "keyframes" => keyframes}
}
fn shown(frames: &[F]) -> F {
    let keyframes: Vec<F> = frames
        .iter()
        .map(|frame| {
            let [offset, value] = [0, 1].map(|index| frame.items().get(index));
            rec! {"offset" => offset, "value" => rec!{"kind" => "number", "value" => value}}
        })
        .collect();
    rec! {"property" => "opacity", "keyframes" => keyframes}
}

/// The radius that an ink names. The host joins one that is no number with what it adds.
fn radius_of(ink: &F, values: &F) -> Read<Option<f64>> {
    let radius = named(values, ink.at("radius"));
    if radius.is_some_and(joins) {
        return missing(ink.string("radius").unwrap_or_default());
    }
    Ok(radius.map(|radius| coerced(Some(radius))))
}

/// How the circle grows and how much of it shows, for a control that is held or let go at once.
fn courses(c: &Cx, platform: &str, splash: &F, values: &F, fact: &F) -> Read<(F, Option<F>)> {
    let mut values = values.clone();
    // Ink that grows by so many pixels per millisecond takes as long as its radius says.
    if let Some(speed) = splash.field("perMs").filter(|v| truth(Some(v))) {
        let radius = super::value::given(&values, splash.string("radius").unwrap_or_default());
        let radius = coerced(Some(radius.or_gap(RADIUS)?));
        values.put("$ms", F::numeric((radius / coerced(Some(speed))).floor()));
    }
    let held = is(fact.at("press").field("held"), true);
    let spec = splash
        .field(if held { "held" } else { "timing" })
        .map(|spec| filled(spec, &values));
    let shows = splash.field("shows").filter(|v| truth(Some(v)));
    if shows.is_none() {
        let backwards = fact.field("backwards").map(|back| truth(Some(back)));
        let run = change_timing(c, platform, spec.as_ref(), backwards)?;
        return Ok((run.at("timing").clone(), None));
    }
    let run = timing_of(c, platform, spec.as_ref())?;
    let shows = if held { splash.field("appears") } else { shows };
    Ok((run.at("timing").clone(), shows.cloned()))
}

/// The animations of the splash of a rule. `press.at` is where the finger is, `press.held`
/// says that it stays, and `backwards` that the circle shrinks again.
pub(super) fn splash_motion(c: &Cx, platform: &str, rule: &F, fact: &F) -> Read<Vec<F>> {
    let values = arguments_from(rule, fact)?;
    let splash = rule.at("splash");
    let name = splash.string("color").unwrap_or_default();
    let color = given(&values, name).or_gap_at(FINAL, name)?;
    let moves = splash.field("moves");
    let place = if moves.is_some() {
        press_of(fact).or_gap(PLACE)?
    } else {
        [0., 0.]
    };
    let circle = Circle {
        radius: radius_of(splash, &values)?,
        beyond: given(splash, "beyond").map_or(0., |beyond| coerced(Some(beyond))),
        start: coerced(splash.at("grows").items().first()),
        place,
        corner: named(&values, splash.at("corner")).filter(|v| truth(Some(v))),
        moves: moves.and_then(F::text) != Some("free"),
    };
    let (mut style, mut track) = if is(named(&values, splash.at("cut")), true) {
        circle.cut()
    } else {
        circle.free()?
    };
    let (grows, shows) = courses(c, platform, splash, &values, fact)?;
    // The circle shows only while an animation runs.
    let color = rec! {"kind" => "color", "value" => color};
    style.push(rec! {"property" => "background", "value" => color});
    style.push(rec! {"property" => "opacity", "value" => number(0.)});
    let part = rec! {"id" => "splash", "place" => "under", "style" => style};
    if truth(fact.field("backwards")) {
        let frames = track.at("keyframes").items().to_vec();
        let back: Vec<F> = frames
            .iter()
            .rev()
            .zip([0., 1.])
            .map(|(frame, offset)| rec! {"offset" => offset, "value" => frame.field("value")})
            .collect();
        track = with(&track, rec! {"keyframes" => back});
    }
    let run = |timing: &F, tracks: Vec<F>| {
        rec! {"trigger" => trigger_of(fact), "part" => &part, "timing" => timing, "tracks" => tracks}
    };
    let Some(shows) = shows else {
        let all = grown("opacity", |_| number(1.));
        return Ok(vec![run(&grows, vec![track, all])]);
    };
    let timing = rec! {"durationMs" => shows.field("ms")};
    let frames = shown(shows.at("frames").items());
    Ok(vec![run(&grows, vec![track]), run(&timing, vec![frames])])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_curve_parts_where_it_is_half_way() {
        let Parted { at, before, after } = parted(Math::default(), [0.25, 0.25, 0.75, 0.75]);
        assert!((at - 0.5).abs() < 1e-12);
        for part in [before, after] {
            let points = part.at("points").items();
            assert_eq!(points[0], points[1]);
        }
        assert_eq!(plain(-0.5e-12).to_bits(), (-0_f64).to_bits());
    }
}
