//! From a time to the progress of one iteration (Web Animations 1 §4.8).

use crate::motion::easing::{EasingInput, ease};
use crate::motion::spring::Spring;
use crate::source_model::animation::{
    AnimationDirection, AnimationFill, AnimationIterations, AnimationTiming, Easing,
};

/// A spring or decay counts as settled this close to its end, as a fraction of the way.
const REST: f64 = 0.001;

/// Where an animation stands in its iteration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Progress {
    /// After the direction and the easing of the whole iteration.
    pub value: f64,
    pub iteration: u64,
    pub before: bool,
    /// The animation is over and holds its last value.
    pub ended: bool,
    pub duration_ms: f64,
}

/// The length of one iteration.
pub fn iteration_ms(timing: &AnimationTiming) -> Option<f64> {
    if let Some(duration) = timing.duration_ms {
        return Some(duration);
    }
    settling_ms(timing.easing.as_ref())
}

fn settling_ms(easing: Option<&Easing>) -> Option<f64> {
    if let Some(spring) = easing.and_then(Spring::of) {
        return Some(spring.settling_seconds(REST)? * 1000.0);
    }
    match easing {
        Some(Easing::Decay { rate }) => Some(-REST.ln() / rate * 1000.0),
        _ => Some(0.0),
    }
}

/// The progress at `time_ms` after the start, or `None` while the animation has no effect.
/// `Err` when a spring without damping gives no length for an iteration.
pub fn progress(timing: &AnimationTiming, time_ms: f64) -> Result<Option<Progress>, &'static str> {
    let duration = iteration_ms(timing).ok_or("a spring without damping never settles")?;
    let time = if timing.paused {
        0.0
    } else {
        time_ms * timing.playback_rate.unwrap_or(1.0)
    };
    let delay = timing.delay_ms.unwrap_or_default();
    let count = match timing.iterations {
        None => 1.0,
        Some(AnimationIterations::Count(count)) => count,
        Some(AnimationIterations::Endless(_)) => f64::INFINITY,
    };
    let active = if duration == 0.0 || count == 0.0 {
        0.0
    } else {
        duration * count
    };
    let end = (delay + active + timing.end_delay_ms.unwrap_or_default()).max(0.0);
    let before_boundary = delay.min(end).max(0.0);
    let after_boundary = (delay + active).min(end).max(0.0);
    let fill = timing.fill.unwrap_or_default();
    let before = time < before_boundary;
    let after = !before && time >= after_boundary;
    let active_time = if before {
        if !matches!(fill, AnimationFill::Backwards | AnimationFill::Both) {
            return Ok(None);
        }
        (time - delay).max(0.0)
    } else if after {
        if !matches!(fill, AnimationFill::Forwards | AnimationFill::Both) {
            return Ok(None);
        }
        (time - delay).clamp(0.0, active)
    } else {
        time - delay
    };
    let start = timing.iteration_start.unwrap_or_default();
    let overall = if duration == 0.0 {
        if before { 0.0 } else { count }
    } else {
        active_time / duration
    } + start;
    Ok(Some(iteration(
        timing,
        overall,
        after && count > 0.0 && active_time == active,
        before,
        duration,
    )))
}

/// Whether the animation has ended at `time_ms` after its start and holds no last value.
pub fn is_over(timing: &AnimationTiming, time_ms: f64) -> bool {
    let holds = matches!(
        timing.fill,
        Some(AnimationFill::Forwards | AnimationFill::Both)
    );
    let held = AnimationTiming {
        fill: Some(AnimationFill::Both),
        ..timing.clone()
    };
    !holds && matches!(progress(&held, time_ms), Ok(Some(progress)) if progress.ended)
}

/// Splits the overall progress into an iteration and the way through it. An animation that
/// ends exactly between two iterations stands at the end of the first.
fn iteration(
    timing: &AnimationTiming,
    overall: f64,
    at_end: bool,
    before: bool,
    duration_ms: f64,
) -> Progress {
    let mut simple = if overall.is_finite() {
        overall.fract()
    } else {
        timing.iteration_start.unwrap_or_default().fract()
    };
    let mut index = overall.floor();
    if simple == 0.0 && at_end && overall != 0.0 {
        simple = 1.0;
        index -= 1.0;
    }
    let odd = index.is_finite() && index.rem_euclid(2.0) == 1.0;
    let reversed = match timing.direction.unwrap_or_default() {
        AnimationDirection::Normal => false,
        AnimationDirection::Reverse => true,
        AnimationDirection::Alternate => odd,
        AnimationDirection::AlternateReverse => !odd,
    };
    let directed = if reversed { 1.0 - simple } else { simple };
    let input = EasingInput {
        progress: directed,
        duration_ms,
        // Running backwards, the start of the curve lies ahead.
        before: before != reversed && (before || reversed && directed == 0.0 && !at_end),
    };
    let easing = if reversed {
        timing.reverse_easing.as_ref().or(timing.easing.as_ref())
    } else {
        timing.easing.as_ref()
    };
    Progress {
        value: easing.map_or(directed, |easing| ease(easing, input)),
        iteration: if index.is_finite() {
            index.max(0.0) as u64
        } else {
            u64::MAX
        },
        before,
        ended: at_end,
        duration_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source_model::animation::EndlessIterations;

    fn at(timing: &AnimationTiming, time: f64) -> Option<f64> {
        progress(timing, time)
            .expect("timing")
            .map(|p| (p.value * 1000.0).round() / 1000.0)
    }

    fn timing() -> AnimationTiming {
        AnimationTiming {
            delay_ms: Some(100.0),
            duration_ms: Some(200.0),
            iterations: Some(AnimationIterations::Count(2.0)),
            ..AnimationTiming::default()
        }
    }

    #[test]
    fn delay_fill_and_direction_follow_web_animations() {
        let mut timing = timing();
        assert_eq!(at(&timing, 50.0), None);
        assert_eq!(at(&timing, 100.0), Some(0.0));
        assert_eq!(at(&timing, 150.0), Some(0.25));
        assert_eq!(at(&timing, 350.0), Some(0.25));
        assert_eq!(at(&timing, 500.0), None);
        timing.fill = Some(AnimationFill::Both);
        assert_eq!(at(&timing, 0.0), Some(0.0));
        assert_eq!(at(&timing, 900.0), Some(1.0));
        timing.direction = Some(AnimationDirection::Alternate);
        assert_eq!(at(&timing, 350.0), Some(0.75));
        assert_eq!(at(&timing, 900.0), Some(0.0));
        timing.iterations = Some(AnimationIterations::Count(1.5));
        assert_eq!(at(&timing, 900.0), Some(0.5));
    }

    #[test]
    fn backward_iterations_can_have_their_own_curve() {
        // SwiftUI turns the curve of a backward repetition around: 1 − f(t).
        let slow_start = Easing::Power { exponent: 2.0 };
        let timing = AnimationTiming {
            delay_ms: None,
            direction: Some(AnimationDirection::Alternate),
            reverse_easing: Some(Easing::Flipped {
                easing: Box::new(slow_start.clone()),
            }),
            easing: Some(slow_start),
            ..timing()
        };
        assert_eq!(at(&timing, 50.0), Some(0.063));
        assert_eq!(at(&timing, 250.0), Some(0.938));
        assert_eq!(at(&timing, 350.0), Some(0.438));
    }

    #[test]
    fn a_negative_delay_starts_partway_and_endless_iterations_repeat() {
        let mut timing = timing();
        timing.delay_ms = Some(-50.0);
        assert_eq!(at(&timing, 0.0), Some(0.25));
        timing.iterations = Some(AnimationIterations::Endless(EndlessIterations::Infinite));
        assert_eq!(at(&timing, 1_000_000.0), Some(0.25));
        timing.paused = true;
        assert_eq!(at(&timing, 77.0), Some(0.25));
        timing.paused = false;
        timing.playback_rate = Some(0.5);
        assert_eq!(at(&timing, 100.0), Some(0.5));
    }

    #[test]
    fn a_zero_duration_jumps_to_its_end() {
        let timing = AnimationTiming {
            fill: Some(AnimationFill::Forwards),
            ..AnimationTiming::default()
        };
        assert_eq!(at(&timing, 0.0), Some(1.0));
    }

    #[test]
    fn a_spring_without_a_duration_runs_until_it_rests() {
        let spring = |damping| AnimationTiming {
            easing: Some(Easing::Spring {
                mass: 1.0,
                stiffness: 100.0,
                damping,
                velocity: None,
                step_ms: None,
            }),
            ..AnimationTiming::default()
        };
        let length = iteration_ms(&spring(20.0)).expect("damped");
        // Critically damped: (1 + 10t)·e^(-10t) falls to 0.001 at t = 0.92334.
        assert!((length - 923.34).abs() < 1.0, "{length}");
        assert!(progress(&spring(0.0), 10.0).is_err());
    }
}
