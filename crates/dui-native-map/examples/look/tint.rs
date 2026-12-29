//! Infer a shared ground from the two captures, one with each tint.
use super::{Color, channels, hex, over};

fn apart(a: Color, b: Color) -> u8 {
    a[0].abs_diff(b[0])
        .max(a[1].abs_diff(b[1]))
        .max(a[2].abs_diff(b[2]))
}

pub(super) fn same(a: &str, b: &str, noise: f64) -> bool {
    a == b || (a.len() == 7 && b.len() == 7 && f64::from(apart(channels(a), channels(b))) <= noise)
}

fn ground(opacity: f64, tints: [Color; 2], colors: [Color; 2]) -> Color {
    if opacity == 1. {
        return [0, 0, 0, 255];
    }
    let at = |i: usize, k: usize| {
        (f64::from(colors[i][k]) - opacity * f64::from(tints[i][k])) / (1. - opacity)
    };
    let channel = |k| ((at(0, k) + at(1, k)) / 2.).round() as u8;
    [channel(0), channel(1), channel(2), 255]
}

fn shade(name: &str, tints: [&str; 2], colors: [&str; 2], window: &str) -> Option<String> {
    if colors.iter().any(|v| v.len() != 7) {
        return None;
    }
    let t = tints.map(channels);
    let c = colors.map(channels);
    let mut best = None;
    for step in 10..=200 {
        let opacity = f64::from(step) / 200.;
        let tint = [0, 1].map(|i| {
            let mut value = t[i];
            if tints[i].len() == 7 {
                value[3] = (opacity * 255.).round() as u8;
            }
            value
        });
        let computed = ground(opacity, t, c);
        for (index, base) in [[255; 4], channels(window), computed]
            .into_iter()
            .enumerate()
        {
            let [usual, own] = [0, 1].map(|i| apart(over(tint[i], base), c[i]));
            let far = usual.max(own);
            // A strict improvement preserves the white-before-window tie break.
            let rank = (index == 2, usual, far, 200 - step);
            if far <= 1
                && best
                    .as_ref()
                    .is_none_or(|(previous, _, _)| rank < *previous)
            {
                best = Some((rank, index, base));
            }
        }
    }
    let ((_, _, _, back), index, base) = best?;
    if back == 0 {
        return Some(format!("${name}"));
    }
    let opacity = f64::from(200 - back) / 200.;
    let base = if index == 1 {
        window.to_owned()
    } else {
        hex(base)
    };
    Some(format!("${name}/{opacity} over {base}"))
}

pub(super) fn pair(
    name: &str,
    tints: [&str; 2],
    app: &str,
    usual: [&str; 2],
    own: [&str; 2],
    windows: [&str; 2],
) -> Option<[String; 2]> {
    let [Some(light), Some(dark)] =
        [0, 1].map(|i| shade(name, [tints[i], app], [usual[i], own[i]], windows[i]))
    else {
        return None;
    };
    let shades = [light, dark];
    if shades.iter().zip(windows).all(|(s, w)| {
        s.split_once(" over ")
            .is_some_and(|(_, base)| Some(base) == w.get(..7))
    }) {
        return Some(shades.map(|s| s.split_whitespace().next().unwrap_or_default().to_owned()));
    }
    Some(shades)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quarter_tint_only_lets_through_a_window_in_both_schemes() {
        let tint = ["#0088ff", "#0091ff"];
        let app = "#ff2d55";
        let window = ["#ffffff", "#000000"];
        for (grounds, expected) in [
            (window, "$tint/0.25"),
            (["#ffffff"; 2], "$tint/0.25 over #ffffff"),
        ] {
            let mix = |a: [&str; 2]| {
                [0, 1].map(|i| hex(over(channels(&format!("{}40", a[i])), channels(grounds[i]))))
            };
            let a = mix(tint);
            let b = mix([app; 2]);
            assert_eq!(
                pair(
                    "tint",
                    tint,
                    app,
                    a.each_ref().map(String::as_str),
                    b.each_ref().map(String::as_str),
                    window
                ),
                Some([expected.to_owned(), expected.to_owned()])
            );
        }
    }
    #[test]
    fn noise_only_applies_to_opaque_rgb() {
        assert!(same("#000000", "#020100", 2.));
        assert!(!same("#000000ff", "#020100ff", 2.));
        assert_eq!(
            shade(
                "tint",
                ["#0088ff", "#ff2d55"],
                ["#00000080", "#000000"],
                "#ffffff"
            ),
            None
        );
    }
}
