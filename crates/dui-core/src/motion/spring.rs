//! The damped harmonic oscillator `m·x'' + c·x' + k·x = 0` behind every spring curve.

use crate::source_model::animation::Easing;

/// A spring that pulls from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub mass: f64,
    pub stiffness: f64,
    pub damping: f64,
    /// Distances per second at the start.
    pub velocity: f64,
    /// The length of one step in seconds, for an engine that moves in steps.
    pub step: Option<f64>,
}

impl Spring {
    /// The spring of a curve, or `None` for another curve.
    pub fn of(easing: &Easing) -> Option<Self> {
        let Easing::Spring {
            mass,
            stiffness,
            damping,
            velocity,
            step_ms,
        } = easing
        else {
            return None;
        };
        Some(Self {
            mass: *mass,
            stiffness: *stiffness,
            damping: *damping,
            velocity: velocity.unwrap_or_default(),
            step: step_ms.map(|step| step / 1000.0),
        })
    }

    /// The spring with the given time of one undamped swing and damping ratio: the stiffness
    /// is `(2π / response)²` for a mass of 1, and the damping `4π · ratio / response`.
    pub fn from_response(response_s: f64, damping_ratio: f64) -> Self {
        let angular = std::f64::consts::TAU / response_s;
        Self {
            mass: 1.0,
            stiffness: angular * angular,
            damping: 2.0 * damping_ratio * angular,
            velocity: 0.0,
            step: None,
        }
    }

    fn angular(&self) -> f64 {
        (self.stiffness / self.mass).sqrt()
    }

    pub fn damping_ratio(&self) -> f64 {
        self.damping / (2.0 * (self.stiffness * self.mass).sqrt())
    }

    /// The closed solution for the distance left, which starts at 1 and moves towards 0.
    fn distance(&self, t: f64) -> f64 {
        let (angular, ratio) = (self.angular(), self.damping_ratio());
        // The distance shrinks as the position grows.
        let speed = -self.velocity;
        if (ratio - 1.0).abs() < 1e-9 {
            return (1.0 + (speed + angular) * t) * (-angular * t).exp();
        }
        let decay = ratio * angular;
        if ratio < 1.0 {
            let swing = angular * (1.0 - ratio * ratio).sqrt();
            let (sin, cos) = (swing * t).sin_cos();
            return (-decay * t).exp() * (cos + (speed + decay) / swing * sin);
        }
        let spread = angular * (ratio * ratio - 1.0).sqrt();
        let (slow, fast) = (-decay + spread, -decay - spread);
        let share = (speed - fast) / (slow - fast);
        share * (slow * t).exp() + (1.0 - share) * (fast * t).exp()
    }

    pub fn position(&self, seconds: f64) -> f64 {
        if seconds <= 0.0 {
            return 0.0;
        }
        match self.step {
            Some(step) => self.stepped(seconds, step),
            None => 1.0 - self.distance(seconds),
        }
    }

    /// The place after the last whole step.
    fn stepped(&self, seconds: f64, step: f64) -> f64 {
        let (mut place, mut speed) = (0.0, self.velocity);
        let mut left = seconds + step * 1e-6;
        while left >= step {
            let force = self.stiffness * (1.0 - place) - self.damping * speed;
            speed += force / self.mass * step;
            place += speed * step;
            left -= step;
        }
        place
    }

    /// The time after which the spring stays within `rest` of its end, or `None` for a
    /// spring that never comes to rest.
    pub fn settling_seconds(&self, rest: f64) -> Option<f64> {
        if self.damping <= 0.0 {
            return None;
        }
        let slowest = {
            let (angular, ratio) = (self.angular(), self.damping_ratio());
            if ratio <= 1.0 {
                ratio * angular
            } else {
                angular * (ratio - (ratio * ratio - 1.0).sqrt())
            }
        };
        // Whatever the phase, the distance stays below this bound, which only falls once
        // `slowest · t` has passed 1.
        let push = (self.damping / (2.0 * self.mass) - self.velocity).abs();
        let bound = |t: f64| (1.0 + push * t) * (-slowest * t).exp();
        let mut limit = 1.0 / slowest;
        while limit.is_finite() && bound(limit) > rest {
            limit *= 2.0;
        }
        const SAMPLES: u32 = 4096;
        let step = limit / f64::from(SAMPLES);
        let away = |t: f64| self.distance(t).abs() > rest;
        let last = (0..=SAMPLES)
            .rev()
            .find(|index| away(f64::from(*index) * step))?;
        let (mut low, mut high) = (f64::from(last) * step, f64::from(last + 1) * step);
        for _ in 0..40 {
            let middle = (low + high) / 2.0;
            if away(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        Some(high)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Integrates the equation of motion in small steps, as an independent reference.
    fn simulated(spring: &Spring, seconds: f64) -> f64 {
        let (mut x, mut v) = (-1.0, spring.velocity);
        let steps = 200_000;
        let dt = seconds / f64::from(steps);
        let force = |x: f64, v: f64| (-spring.stiffness * x - spring.damping * v) / spring.mass;
        for _ in 0..steps {
            let middle = v + force(x, v) * dt / 2.0;
            let position = x + v * dt / 2.0;
            x += middle * dt;
            v += force(position, middle) * dt;
        }
        1.0 + x
    }

    #[test]
    fn the_closed_solution_follows_the_equation_of_motion() {
        for (damping, velocity) in [
            (4.0, 0.0),
            (20.0, 0.0),
            (60.0, 0.0),
            (10.0, 3.0),
            (20.0, -5.0),
        ] {
            let spring = Spring {
                mass: 1.0,
                stiffness: 100.0,
                damping,
                velocity,
                step: None,
            };
            for time in [0.05, 0.2, 0.7] {
                let (closed, reference) = (spring.position(time), simulated(&spring, time));
                assert!(
                    (closed - reference).abs() < 1e-4,
                    "damping {damping}, velocity {velocity}, {time}s: {closed}, {reference}"
                );
            }
        }
    }

    /// Values of `Animation.spring(duration:bounce:)` read from SwiftUI on macOS 26, which
    /// moves these springs in steps of 1/300 s.
    #[test]
    fn a_stepped_spring_has_the_values_of_swiftui() {
        for (ratio, time, measured) in [
            (1.0, 0.1, 0.37076),
            (1.0, 0.25, 0.82334),
            (0.825, 0.1, 0.40797),
            (0.825, 0.25, 0.90987),
            (0.7, 0.25, 0.98524),
            (1.0 / 0.7, 0.1, 0.30117),
        ] {
            let spring = Spring {
                step: Some(1.0 / 300.0),
                ..Spring::from_response(0.5, ratio)
            };
            let position = spring.position(time);
            assert!(
                (position - measured).abs() < 1e-5,
                "{ratio}, {time}s: {position}"
            );
        }
    }

    /// Values of `Animation.interpolatingSpring(mass: 1, stiffness: 100, damping: 10,
    /// initialVelocity: 5)` read from SwiftUI on macOS 26.
    #[test]
    fn an_exact_spring_has_the_values_of_swiftui() {
        let spring = Spring {
            mass: 1.0,
            stiffness: 100.0,
            damping: 10.0,
            velocity: 5.0,
            step: None,
        };
        for (time, measured) in [(0.1, 0.60705), (0.25, 1.16041), (0.5, 1.03062)] {
            assert!((spring.position(time) - measured).abs() < 1e-5, "{time}s");
        }
    }

    #[test]
    fn a_spring_settles_when_it_stays_near_its_end() {
        let spring = Spring::from_response(0.5, 0.7);
        let settled = spring.settling_seconds(0.001).expect("damped");
        let distance = |time: f64| (1.0 - spring.position(time)).abs();
        assert!((distance(settled) - 0.001).abs() < 1e-9);
        assert!((0..100).all(|i| distance(settled + f64::from(i) / 50.0) < 0.001 + 1e-9));
        assert!(
            Spring {
                damping: 0.0,
                ..spring
            }
            .settling_seconds(0.001)
            .is_none()
        );
    }
}
