//! Minimize the maximum absolute error over all frame-clock alignments.
use crate::round;

#[derive(Debug, PartialEq)]
pub(crate) struct Fit {
    pub easing: String,
    pub choice: Option<usize>,
    pub off: f64,
}
/// The times and the values of one animation, which has a first sample.
pub(crate) type Series = Vec<(f64, f64)>;
#[derive(Clone, Copy)]
enum Curve {
    Linear,
    In(i32),
    Out(i32),
    Both(i32),
    Sine,
}
impl Curve {
    fn name(self) -> String {
        match self {
            Self::Linear => "linear".into(),
            Self::In(n) => format!("ease-in-{n}"),
            Self::Out(n) => format!("ease-out-{n}"),
            Self::Both(n) => format!("ease-in-out-{n}"),
            Self::Sine => "ease-out-sine".into(),
        }
    }
    fn at(self, t: f64) -> f64 {
        match self {
            Self::Linear => t,
            Self::In(n) => t.powf(n.into()),
            Self::Out(n) => 1. - (1. - t).powf(n.into()),
            Self::Both(n) if t < 0.5 => (2. * t).powf(n.into()) / 2.,
            Self::Both(n) => 1. - (2. - 2. * t).powf(n.into()) / 2.,
            Self::Sine => (t * std::f64::consts::PI / 2.).sin(),
        }
    }
    fn distance(self, samples: &Series, duration: f64, mut best: f64) -> f64 {
        let (at, from) = samples[0];
        let to = samples[samples.len() - 1].1;
        for tick in 0..=120 {
            let start = at + (f64::from(tick) / 2. - 40.);
            let mut error = 0f64;
            for &(time, value) in samples {
                let share = ((time - start) / duration).clamp(0., 1.);
                let delta = (from + (to - from) * self.at(share) - value).abs();
                if delta.is_nan() {
                    return f64::NAN;
                }
                error = error.max(delta);
                if error >= best {
                    break;
                }
            }
            best = best.min(error);
        }
        best
    }
}
pub(crate) fn fit(series: &[Series], durations: impl IntoIterator<Item = f64>) -> Fit {
    let mut best = Fit {
        easing: String::new(),
        choice: None,
        off: f64::INFINITY,
    };
    for (index, duration) in durations.into_iter().enumerate() {
        let curves = std::iter::once(Curve::Linear)
            .chain((2..=5).flat_map(|n| [Curve::In(n), Curve::Out(n), Curve::Both(n)]))
            .chain([Curve::Sine]);
        for curve in curves {
            let off = series
                .iter()
                .map(|s| curve.distance(s, duration, best.off))
                .fold(f64::NEG_INFINITY, |a, b| {
                    if a.is_nan() || b.is_nan() {
                        f64::NAN
                    } else {
                        a.max(b)
                    }
                });
            if off < best.off {
                best = Fit {
                    easing: curve.name(),
                    choice: Some(index),
                    off,
                };
            }
        }
    }
    best.off = round(best.off);
    best
}
#[test]
fn names_the_observed_curve_and_duration() {
    for name in ["linear", "ease-out-3"] {
        let samples = (0..40)
            .map(|at| {
                let share = (f64::from(at) / 30.).min(1.);
                let value = if name == "linear" {
                    share
                } else {
                    1. - (1. - share).powi(3)
                };
                (5. + f64::from(at) * 10., 100. * value)
            })
            .collect();
        assert_eq!(
            fit(&[samples], [200., 300.]),
            Fit {
                easing: name.into(),
                choice: Some(1),
                off: 0.
            }
        );
    }
}

#[test]
fn ties_keep_the_first_duration_and_linear_curve() {
    let found = fit(&[vec![(0., 7.), (50., 7.)]], [250., 100.]);
    assert_eq!(found.choice, Some(0));
    assert_eq!(found.easing, "linear");
    assert_eq!(found.off, 0.);
    let missing = fit(&[vec![(0., f64::NAN)]], [100.]);
    assert_eq!(missing.choice, None);
    assert_eq!(missing.off, f64::INFINITY);
}
