//! LayoutAnimationController and GridLayoutAnimationController perform
//! intermediate products and interpolation in single precision.
use super::*;
fn along(one: f64, two: f64, t: f64) -> f64 {
    3. * one * t * (1. - t).powi(2) + 3. * two * t.powi(2) * (1. - t) + t.powi(3)
}
pub(super) fn eased(curve: &F, t: f64) -> Read<f64> {
    Ok(match curve.string("kind").unwrap_or("linear") {
        "linear" => t,
        "halfCosine" => (1. - (std::f64::consts::PI * t).cos()) / 2.,
        "power" => t.powf(num(curve, "exponent", 1.)),
        "flipped" => 1. - eased(curve.at("easing"), 1. - t)?,
        "cubicBezier" => {
            let [x, y, u, v] = views::rect(curve.at("points"))?;
            let (mut lo, mut hi) = (0., 1.);
            for _ in 0..50 {
                let mid = (lo + hi) / 2.;
                if along(x, u, mid) < t {
                    lo = mid
                } else {
                    hi = mid
                }
            }
            along(y, v, lo)
        }
        "points" => {
            let points = curve.at("points").items();
            match points.iter().position(|p| num(p, "input", 0.) >= t) {
                Some(0) => num(&points[0], "output", t),
                None => points.last().map_or(t, |p| num(p, "output", t)),
                Some(i) => {
                    let (a, b) = (&points[i - 1], &points[i]);
                    let (x, y) = (num(a, "input", 0.), num(a, "output", 0.));
                    y + (t - x) / (num(b, "input", 0.) - x) * (num(b, "output", 0.) - y)
                }
            }
        }
        k => return Err(gap("The interpolator is not read here", k)),
    })
}
fn duration(a: &F) -> f64 {
    if let Some(d) = args(a).at("duration").number() {
        return d;
    }
    if name(a) == "set" {
        children(a).iter().map(duration).fold(0., f64::max)
    } else {
        0.
    }
}
fn share(g: &F, key: &str, d: f64) -> Read<f32> {
    let Some(v) = g.field(key) else { return Ok(0.) };
    let s = if let Some(x) = v.number() {
        x
    } else {
        let x = v
            .text()
            .and_then(|s| s.strip_suffix('%'))
            .filter(|s| {
                s.trim_start_matches('-')
                    .bytes()
                    .all(|b| b.is_ascii_digit() || b == b'.')
            })
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| gap("The delay of the layout animation is not known", &label(v)))?;
        prepare::android::complex(x, 0.01)?
    };
    Ok((f64::from(s as f32) * d) as f32)
}
fn ordered(g: &F, i: f32, count: f32) -> Read<f32> {
    match g.string("animationOrder").unwrap_or("normal") {
        "normal" => Ok(i),
        "reverse" => Ok(count - 1. - i),
        "random" => Err(gap(
            "A layout animation in random order takes the places of Random",
            "random",
        )),
        k => Err(gap("The order of the layout animation is not known", k)),
    }
}
fn grid(g: &F, p: &F, d: f64) -> Read<(f32, f32)> {
    let [i, j, w, h] = ["column", "row", "columns", "rows"].map(|k| num(p, k, f64::NAN) as f32);
    let flags = g.string("direction").unwrap_or_default();
    let place = |i, count, k| {
        ordered(g, i, count).map(|v| {
            if flags.split('|').any(|s| s == k) {
                count - 1. - v
            } else {
                v
            }
        })
    };
    let (x, y) = (place(i, w, "right_to_left")?, place(j, h, "bottom_to_top")?);
    let (a, b) = (share(g, "columnDelay", d)?, share(g, "rowDelay", d)?);
    match g.string("directionPriority").unwrap_or("none") {
        "column" => Ok((y * b + x * h * b, h * b + w * h * b)),
        "row" => Ok((x * a + y * w * a, w * a + h * w * a)),
        "none" => Ok((x * a + y * b, w * a + h * b)),
        k => Err(gap("The direction priority of the grid is not known", k)),
    }
}
pub(super) fn delay(f: &F) -> Read<F> {
    let c = f.at("controller");
    if !matches!(name(c), "layoutAnimation" | "gridLayoutAnimation") {
        return Err(gap(
            "The controller of the layout animation is not known",
            name(c),
        ));
    }
    let p = need(
        f,
        "place",
        "The place of the child among the others is a fact of the layout",
    )?;
    let d = duration(f.at("animation"));
    let g = args(c);
    let (wait, total) = if name(c) == "gridLayoutAnimation" {
        grid(g, p, d)?
    } else {
        let a = share(g, "delay", d)?;
        let count = num(p, "count", f64::NAN) as f32;
        (
            ordered(g, num(p, "index", f64::NAN) as f32, count)? * a,
            a * count,
        )
    };
    if total <= 0. || total.is_nan() {
        return Ok(n(0.));
    }
    let t = f64::from((f64::from(wait.trunc()) / f64::from(total)) as f32);
    let value = if let Some(k) = g.field("interpolator") {
        eased(
            &curves::read(f.string("platform").unwrap_or_default(), k, 0)?,
            t,
        )?
    } else {
        t
    };
    Ok(n(f64::from((value as f32 * total).trunc())))
}

/// A layout controller delays the complete set once. An opaque offset must
/// still undergo JavaScript addition in the host, after delay validation.
pub(super) fn start(f: &F) -> Read<F> {
    let wait = delay(f)?;
    if let (Some(value), Some(offset)) = (wait.number(), f.at("offset").number())
        && (value + offset).is_finite()
    {
        return Ok(obj([("start", n(value + offset))]));
    }
    Ok(obj([("wait", wait)]))
}
