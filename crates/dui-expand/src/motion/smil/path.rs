//! `<animateMotion>` (SVG Animations 2 §3.6) as CSS Motion Path: the element's user space moves
//! along the path, which is `offset-path`, by the share of its length that `offset-distance`
//! gives; `rotate` is `offset-rotate`. The path comes from an `<mpath>` child first, then from
//! `path`, then from `values`, then from `from` and `to`.

use super::attributes::Kind;
use super::attributes::css_value;
use super::frames::{CalcMode, Frame, numbers};

/// The path of points `x,y` one after the other.
fn through(points: &[&str]) -> Option<String> {
    let pairs = points
        .iter()
        .map(|point| numbers(&point.replace(',', " "), ' ').filter(|pair| pair.len() == 2))
        .collect::<Option<Vec<Vec<f64>>>>()?;
    let mut path = String::new();
    for (index, pair) in pairs.iter().enumerate() {
        let command = if index == 0 { 'M' } else { 'L' };
        path.push_str(&format!("{command}{},{} ", pair[0], pair[1]));
    }
    Some(path.trim_end().to_owned())
}

/// Where the path comes from.
pub(super) struct Sources<'a> {
    pub mpath: Option<&'a str>,
    pub path: Option<&'a str>,
    pub values: Option<&'a str>,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
}

/// The path data the element moves along.
pub(super) fn path_data(sources: &Sources<'_>) -> Result<String, &'static str> {
    if let Some(data) = sources.mpath.or(sources.path) {
        return Ok(data.trim().to_owned());
    }
    if let Some(values) = sources.values {
        let points: Vec<&str> = values
            .split(';')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        return through(&points).ok_or(BAD_POINTS);
    }
    match (sources.from, sources.to) {
        (Some(from), Some(to)) => through(&[from, to]).ok_or(BAD_POINTS),
        _ => Err("its path is not given by mpath, path, values or from and to"),
    }
}

const BAD_POINTS: &str = "its points are not pairs of numbers";

/// The value of `offset-rotate` for `rotate` (SVG Animations 2 §3.6.4).
pub(super) fn rotation(text: Option<&str>) -> Result<String, &'static str> {
    Ok(match text.map(str::trim) {
        None => "0deg".to_owned(),
        Some("auto") => "auto".to_owned(),
        Some("auto-reverse") => "auto 180deg".to_owned(),
        Some(angle) => match angle.parse::<f64>() {
            Ok(value) if value.is_finite() => format!("{value}deg"),
            _ => return Err("its rotate is not auto, auto-reverse or an angle"),
        },
    })
}

/// The keyframes of `offset-distance`: the whole way at one speed, or the `keyPoints` at the
/// `keyTimes`.
pub(super) fn distances(
    mode: CalcMode,
    key_points: Option<&str>,
    key_times: Option<&str>,
) -> Result<Vec<Frame>, &'static str> {
    let frame = |offset: f64, share: f64| Frame {
        offset,
        value: format!("{}%", (share * 100.0 * 1e6).round() / 1e6),
        easing: if mode == CalcMode::Discrete {
            "step-end"
        } else {
            "linear"
        },
        spline: None,
    };
    let (Some(points), Some(times)) = (key_points, key_times) else {
        if mode != CalcMode::Paced {
            return Err("a motion that is not paced without keyPoints is not converted");
        }
        return Ok(vec![frame(0.0, 0.0), frame(1.0, 1.0)]);
    };
    if matches!(mode, CalcMode::Paced | CalcMode::Spline) {
        return Err("a paced or spline motion with keyPoints is not converted");
    }
    let points = numbers(points, ';').ok_or(KEY_POINTS)?;
    let times = numbers(times, ';').ok_or(KEY_POINTS)?;
    let fits = points.len() == times.len()
        && times.first() == Some(&0.0)
        && times.windows(2).all(|pair| pair[0] <= pair[1])
        && points.iter().all(|point| (0.0..=1.0).contains(point));
    if !fits {
        return Err(KEY_POINTS);
    }
    let mut frames: Vec<Frame> = times
        .iter()
        .zip(&points)
        .map(|(&time, &point)| frame(time, point))
        .collect();
    if let Some(last) = frames.last().cloned().filter(|last| last.offset < 1.0) {
        frames.push(Frame {
            offset: 1.0,
            ..last
        });
    }
    Ok(frames)
}

const KEY_POINTS: &str = "its keyPoints do not fit its keyTimes";

/// The declarations of one keyframe of the motion.
pub(super) fn declarations(path: &str, rotate: &str, distance: &str) -> Option<String> {
    let path = css_value(path, Kind::Path)?;
    Some(format!(
        "offset-path:{path};offset-rotate:{rotate};offset-distance:{distance}"
    ))
}

#[cfg(test)]
mod tests {
    use super::{CalcMode, Sources, distances, path_data, rotation};

    fn sources<'a>() -> Sources<'a> {
        Sources {
            mpath: None,
            path: None,
            values: None,
            from: None,
            to: None,
        }
    }

    #[test]
    fn the_path_comes_from_the_first_source_that_gives_one() {
        let given = Sources {
            mpath: Some("M0 0 H50"),
            path: Some("M0 0 V9"),
            ..sources()
        };
        assert_eq!(path_data(&given).as_deref(), Ok("M0 0 H50"));
        let points = Sources {
            values: Some("0,0; 30,40;"),
            ..sources()
        };
        assert_eq!(path_data(&points).as_deref(), Ok("M0,0 L30,40"));
        let ends = Sources {
            from: Some("5 5"),
            to: Some("10 10"),
            ..sources()
        };
        assert_eq!(path_data(&ends).as_deref(), Ok("M5,5 L10,10"));
        assert!(path_data(&sources()).is_err());
    }

    #[test]
    fn rotation_and_distances_follow_the_attributes() {
        assert_eq!(rotation(Some("auto-reverse")).as_deref(), Ok("auto 180deg"));
        assert_eq!(rotation(None).as_deref(), Ok("0deg"));
        let paced = distances(CalcMode::Paced, None, None).expect("frames");
        assert_eq!(
            paced
                .iter()
                .map(|frame| frame.value.as_str())
                .collect::<Vec<_>>(),
            ["0%", "100%"]
        );
        let keyed = distances(CalcMode::Linear, Some("0;0.5;1"), Some("0;0.8;1")).expect("frames");
        assert_eq!(
            keyed.iter().map(|frame| frame.offset).collect::<Vec<_>>(),
            [0.0, 0.8, 1.0]
        );
        assert!(distances(CalcMode::Linear, None, None).is_err());
    }
}
