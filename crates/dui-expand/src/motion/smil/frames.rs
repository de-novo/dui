//! The keyframes of an animation function (SMIL 3.0 Animation §3.2.3, SVG Animations 2 §2.6):
//! where each value stands in the simple duration, by `calcMode`, `keyTimes` and `keySplines`.

/// How the values follow one another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum CalcMode {
    Discrete,
    Linear,
    Paced,
    Spline,
}

impl CalcMode {
    pub(super) fn of(text: Option<&str>, default: Self) -> Result<Self, &'static str> {
        Ok(match text.map(str::trim) {
            None => default,
            Some("discrete") => Self::Discrete,
            Some("linear") => Self::Linear,
            Some("paced") => Self::Paced,
            Some("spline") => Self::Spline,
            Some(_) => return Err(UNKNOWN_MODE),
        })
    }
}

const UNKNOWN_MODE: &str = "its calcMode is not one of SMIL";
const KEY_TIMES: &str = "its keyTimes do not fit its values";
const KEY_SPLINES: &str = "its keySplines do not fit its values";
const PACED: &str = "it is paced between values whose distance is not converted";

/// One keyframe: its offset, what it declares and the curve to the next one.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Frame {
    pub offset: f64,
    pub value: String,
    pub easing: &'static str,
    pub spline: Option<[f64; 4]>,
}

/// What `timed` needs to know of the animation.
pub(super) struct Function<'a> {
    pub values: &'a [String],
    pub mode: CalcMode,
    pub key_times: Option<&'a str>,
    pub key_splines: Option<&'a str>,
    /// The distances between neighbouring values, for a paced animation.
    pub distances: Option<Vec<f64>>,
}

/// The keyframes of the values. One value alone is a "to" animation: it starts from the value
/// below it, as a keyframe list without its first frame does.
pub(super) fn timed(function: Function<'_>) -> Result<Vec<Frame>, &'static str> {
    let Function { values, mode, .. } = function;
    let count = values.len();
    if count == 0 {
        return Err("it has no values");
    }
    let offsets = offsets(&function)?;
    let splines = match mode {
        CalcMode::Spline => Some(splines(function.key_splines, count)?),
        _ => None,
    };
    let easing = if mode == CalcMode::Discrete {
        "step-end"
    } else {
        "linear"
    };
    let mut frames: Vec<Frame> = (values.iter().zip(&offsets).enumerate())
        .map(|(index, (value, &offset))| Frame {
            offset,
            value: value.clone(),
            easing,
            spline: splines.as_ref().and_then(|all| all.get(index).copied()),
        })
        .collect();
    if mode == CalcMode::Discrete
        && let Some(last) = frames.last().cloned()
        && last.offset < 1.0
    {
        // The last value holds to the end of the simple duration.
        frames.push(Frame {
            offset: 1.0,
            ..last
        });
    }
    Ok(frames)
}

/// The offset of each value.
fn offsets(function: &Function<'_>) -> Result<Vec<f64>, &'static str> {
    let count = function.values.len();
    if count == 1 {
        return match function.mode {
            CalcMode::Discrete => Err("a discrete \"to\" animation is not converted"),
            _ => Ok(vec![1.0]),
        };
    }
    if function.mode == CalcMode::Paced {
        let distances = function.distances.as_ref().ok_or(PACED)?;
        return paced(distances);
    }
    if let Some(text) = function.key_times {
        let times = numbers(text, ';').ok_or(KEY_TIMES)?;
        let ends = function.mode != CalcMode::Discrete;
        let fits = times.len() == count
            && times.first() == Some(&0.0)
            && (!ends || times.last() == Some(&1.0))
            && times.windows(2).all(|pair| pair[0] <= pair[1])
            && times.iter().all(|time| (0.0..=1.0).contains(time));
        return fits.then_some(times).ok_or(KEY_TIMES);
    }
    let parts = if function.mode == CalcMode::Discrete {
        count
    } else {
        count - 1
    };
    Ok((0..count)
        .map(|index| index as f64 / parts as f64)
        .collect())
}

/// Offsets that keep the speed the same over the whole way.
fn paced(distances: &[f64]) -> Result<Vec<f64>, &'static str> {
    let total: f64 = distances.iter().sum();
    if total.is_nan() || total <= 0.0 {
        return Err(PACED);
    }
    let mut done = 0.0;
    let mut offsets = vec![0.0];
    for distance in distances {
        done += distance;
        offsets.push(done / total);
    }
    Ok(offsets)
}

/// One curve for each interval between values.
fn splines(text: Option<&str>, count: usize) -> Result<Vec<[f64; 4]>, &'static str> {
    let text = text.ok_or(KEY_SPLINES)?;
    let curves = (text
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty()))
    .map(|part| numbers(&part.replace(',', " "), ' ').and_then(|parts| parts.try_into().ok()))
    .collect::<Option<Vec<[f64; 4]>>>()
    .ok_or(KEY_SPLINES)?;
    let inside = curves
        .iter()
        .flatten()
        .all(|value| (0.0..=1.0).contains(value));
    (curves.len() + 1 == count && inside)
        .then_some(curves)
        .ok_or(KEY_SPLINES)
}

/// The numbers of a list split at `separator`, leaving out empty items.
pub(super) fn numbers(text: &str, separator: char) -> Option<Vec<f64>> {
    let parts = text
        .split(separator)
        .map(str::trim)
        .filter(|part| !part.is_empty());
    parts
        .map(|part| part.parse().ok().filter(|value: &f64| value.is_finite()))
        .collect()
}

/// The `@keyframes` rule `name` with these frames, each declaring `property`.
pub(super) fn rule(name: &str, frames: &[Frame], declare: impl Fn(&str) -> String) -> String {
    let blocks: Vec<String> = frames
        .iter()
        .map(|frame| {
            let easing = match frame.spline {
                Some([x1, y1, x2, y2]) => format!("cubic-bezier({x1},{y1},{x2},{y2})"),
                None => frame.easing.to_owned(),
            };
            let percent = (frame.offset * 100.0 * 1e6).round() / 1e6;
            format!(
                "{percent}%{{{};animation-timing-function:{easing}}}",
                declare(&frame.value)
            )
        })
        .collect();
    format!("@keyframes {name}{{{}}}", blocks.join(""))
}

#[cfg(test)]
mod tests {
    use super::{CalcMode, Function, rule, timed};

    fn function(values: &[String], mode: CalcMode) -> Function<'_> {
        Function {
            values,
            mode,
            key_times: None,
            key_splines: None,
            distances: None,
        }
    }

    fn offsets(function: Function<'_>) -> Vec<f64> {
        timed(function)
            .expect("frames")
            .iter()
            .map(|frame| frame.offset)
            .collect()
    }

    #[test]
    fn values_stand_by_the_calc_mode() {
        let values: Vec<String> = ["0", "10", "30"].map(String::from).into();
        assert_eq!(
            offsets(function(&values, CalcMode::Linear)),
            [0.0, 0.5, 1.0]
        );
        assert_eq!(
            offsets(function(&values, CalcMode::Discrete)),
            [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]
        );
        let paced = Function {
            distances: Some(vec![10.0, 20.0]),
            ..function(&values, CalcMode::Paced)
        };
        assert_eq!(offsets(paced), [0.0, 1.0 / 3.0, 1.0]);
        let keyed = Function {
            key_times: Some("0; 0.2; 1"),
            ..function(&values, CalcMode::Linear)
        };
        assert_eq!(offsets(keyed), [0.0, 0.2, 1.0]);
    }

    #[test]
    fn splines_curve_each_interval() {
        let values: Vec<String> = ["0", "10"].map(String::from).into();
        let spline = Function {
            key_splines: Some("0.5 0 0.5 1"),
            ..function(&values, CalcMode::Spline)
        };
        let frames = timed(spline).expect("frames");
        let text = rule("k", &frames, |value| format!("x:{value}px"));
        assert_eq!(
            text,
            "@keyframes k{0%{x:0px;animation-timing-function:cubic-bezier(0.5,0,0.5,1)}100%{x:10px;animation-timing-function:linear}}"
        );
    }

    #[test]
    fn lists_that_do_not_fit_are_reasons() {
        let values: Vec<String> = ["0", "10", "30"].map(String::from).into();
        assert!(
            timed(Function {
                key_times: Some("0;1"),
                ..function(&values, CalcMode::Linear)
            })
            .is_err()
        );
        assert!(
            timed(Function {
                key_splines: Some("0 0 1 1"),
                ..function(&values, CalcMode::Spline)
            })
            .is_err()
        );
        assert!(timed(function(&values, CalcMode::Paced)).is_err());
        assert!(timed(function(&values[..1], CalcMode::Discrete)).is_err());
        assert_eq!(offsets(function(&values[..1], CalcMode::Linear)), [1.0]);
    }
}
