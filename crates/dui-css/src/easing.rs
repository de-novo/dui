//! `<easing-function>` values as model curves (CSS Easing 2).

use crate::evaluation::split_top_level;
use dui_core::source_model::animation::{Easing, EasingPoint, StepPosition};

/// The curve of one easing function, or `None` for an invalid value.
pub fn easing(raw: &str) -> Option<Easing> {
    let text = raw.trim().to_ascii_lowercase();
    let bezier = |points| Some(Easing::CubicBezier { points });
    match text.as_str() {
        "linear" => return Some(Easing::Linear),
        "ease" => return bezier([0.25, 0.1, 0.25, 1.0]),
        "ease-in" => return bezier([0.42, 0.0, 1.0, 1.0]),
        "ease-out" => return bezier([0.0, 0.0, 0.58, 1.0]),
        "ease-in-out" => return bezier([0.42, 0.0, 0.58, 1.0]),
        "step-start" => return steps(&["1", "jump-start"]),
        "step-end" => return steps(&["1", "jump-end"]),
        _ => {}
    }
    let (name, inner) = text.strip_suffix(')')?.split_once('(')?;
    let arguments = split_top_level(inner, ',')?;
    match name {
        "cubic-bezier" => cubic_bezier(&arguments),
        "steps" => steps(&arguments),
        "linear" => points(&arguments),
        _ => None,
    }
}

fn finite(raw: &str) -> Option<f64> {
    raw.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

fn cubic_bezier(arguments: &[&str]) -> Option<Easing> {
    let numbers: Option<Vec<f64>> = arguments.iter().map(|raw| finite(raw)).collect();
    let points: [f64; 4] = numbers?.try_into().ok()?;
    let input = 0.0..=1.0;
    (input.contains(&points[0]) && input.contains(&points[2]))
        .then_some(Easing::CubicBezier { points })
}

fn steps(arguments: &[&str]) -> Option<Easing> {
    let count = arguments.first()?.trim().parse::<u32>().ok()?;
    let position = match arguments.get(1).map(|word| word.trim()) {
        None | Some("end" | "jump-end") => StepPosition::JumpEnd,
        Some("start" | "jump-start") => StepPosition::JumpStart,
        Some("jump-none") => StepPosition::JumpNone,
        Some("jump-both") => StepPosition::JumpBoth,
        Some(_) => return None,
    };
    let least = if position == StepPosition::JumpNone {
        2
    } else {
        1
    };
    (arguments.len() <= 2 && count >= least).then_some(Easing::Steps { count, position })
}

/// CSS Easing 2 §2.2.1: a stop with two percentages is two points, inputs never decrease,
/// and a point without an input lies evenly between its neighbours.
fn points(arguments: &[&str]) -> Option<Easing> {
    let mut stops: Vec<(Option<f64>, f64)> = Vec::new();
    for argument in arguments {
        let mut output = None;
        let mut inputs = Vec::new();
        for word in argument.split_ascii_whitespace() {
            if let Some(percent) = word.strip_suffix('%') {
                inputs.push(finite(percent)? / 100.0);
            } else if output.replace(finite(word)?).is_some() {
                return None;
            }
        }
        let output = output?;
        match inputs.as_slice() {
            [] => stops.push((None, output)),
            [one] => stops.push((Some(*one), output)),
            [one, two] => stops.extend([(Some(*one), output), (Some(*two), output)]),
            _ => return None,
        }
    }
    if arguments.len() < 2 {
        return None;
    }
    let last = stops.len() - 1;
    stops[0].0.get_or_insert(0.0);
    stops[last].0.get_or_insert(1.0);
    let mut largest = f64::MIN;
    for input in stops.iter_mut().filter_map(|stop| stop.0.as_mut()) {
        largest = largest.max(*input);
        *input = largest;
    }
    Some(Easing::Points {
        points: evenly_spread(&stops),
    })
}

fn evenly_spread(stops: &[(Option<f64>, f64)]) -> Vec<EasingPoint> {
    let mut points: Vec<EasingPoint> = Vec::new();
    for (index, (input, output)) in stops.iter().enumerate() {
        let before = points.last().map_or(0.0, |point| point.input);
        let input = input.unwrap_or_else(|| {
            let rest = stops[index..].iter().enumerate();
            let known = rest.filter_map(|(step, stop)| Some((step, stop.0?))).next();
            known.map_or(before, |(steps, end)| {
                before + (end - before) / (steps as f64 + 1.0)
            })
        });
        points.push(EasingPoint {
            input,
            output: *output,
        });
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(raw: &str) -> Vec<(f64, f64)> {
        let Some(Easing::Points { points }) = easing(raw) else {
            panic!("points: {raw}");
        };
        points.iter().map(|p| (p.input, p.output)).collect()
    }

    #[test]
    fn keywords_and_functions_have_their_specified_curves() {
        let ease = Easing::CubicBezier {
            points: [0.25, 0.1, 0.25, 1.0],
        };
        assert_eq!(easing("ease"), Some(ease));
        assert_eq!(easing("step-start"), easing("steps(1, start)"));
        assert_eq!(easing(" Steps(3) "), easing("steps(3, jump-end)"));
        for invalid in [
            "cubic-bezier(1.2, 0, 0, 1)",
            "cubic-bezier(0, 0, 1)",
            "steps(0)",
            "steps(1, jump-none)",
            "linear(0)",
            "bounce",
        ] {
            assert_eq!(easing(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn linear_stops_get_their_inputs() {
        assert_eq!(
            inputs("linear(0, 0.5, 1)"),
            [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0)]
        );
        assert_eq!(
            inputs("linear(0, 0.2 20% 40%, 0.1 10%, 1)"),
            [(0.0, 0.0), (0.2, 0.2), (0.4, 0.2), (0.4, 0.1), (1.0, 1.0)]
        );
        assert_eq!(
            inputs("linear(0, 1 30%, 0, 1, 1 90%)"),
            [(0.0, 0.0), (0.3, 1.0), (0.5, 0.0), (0.7, 1.0), (0.9, 1.0)]
        );
    }
}
