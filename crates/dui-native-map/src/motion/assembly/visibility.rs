//! VisibilityPropagation works on the pixel grid. Resolve translation only
//! for the selected view: an unselected epicenter still contributes a delay.
use super::{
    schedule::{Run, Scene},
    *,
};
pub(super) fn pixels([x, y, w, h]: [f64; 4], density: f64) -> [f64; 4] {
    [x, y, x + w, y + h].map(|v| (v * density + 0.5).floor())
}
pub(super) fn center([l, t, r, b]: [f64; 4]) -> [f64; 2] {
    [(l + r) / 2., (t + b) / 2.].map(f64::floor)
}
fn middle([l, t, r, b]: [f64; 4]) -> [f64; 2] {
    [l + ((r - l) / 2.).trunc(), t + ((b - t) / 2.).trunc()]
}
fn edge<'a>(leaf: &'a F, scene: &Scene) -> &'a str {
    match args(leaf).string("slideEdge").unwrap_or("bottom") {
        "start" if scene.rtl => "right",
        "end" if scene.rtl => "left",
        "start" => "left",
        "end" => "right",
        e => e,
    }
}
fn delay(scene: &Scene, run: &Run) -> f64 {
    let [l, t, r, b] = scene.root;
    let [x, y] = middle(run.pixels);
    let factor = (run.duration() * if run.phase == "enter" { 1. } else { -1. } / 3.) as f32;
    let value = match name(run.leaf) {
        "fade" => 0.,
        "explode" => {
            let [ex, ey] = scene
                .epicenter
                .map(center)
                .unwrap_or_else(|| middle(scene.root));
            f64::from(factor) * ((ex - x).hypot(ey - y) / (r - l).hypot(b - t))
        }
        _ => {
            let [ex, ey] = scene
                .epicenter
                .map(center)
                .unwrap_or([((l + r) / 2.).trunc(), ((t + b) / 2.).trunc()]);
            let ratio = match edge(run.leaf, scene) {
                "left" => (r - x + (ey - y).abs()) / (r - l),
                "right" => (x - l + (ey - y).abs()) / (r - l),
                "top" => (b - y + (ex - x).abs()) / (b - t),
                "bottom" => (y - t + (ex - x).abs()) / (b - t),
                _ => f64::NAN,
            };
            f64::from(factor * ratio as f32)
        }
    };
    (value + 0.5).floor()
}
pub(super) fn place<'a>(
    leaf: &'a F,
    views: &[&'a F],
    scene: &Scene,
    at: f64,
    wait: f64,
    runs: &mut Vec<Run<'a>>,
) -> Read<f64> {
    let density = if name(leaf) == "fade" {
        1.
    } else {
        scene.density.ok_or("The transition places views on the pixels of the screen, whose density is a fact of the device")?
    };
    let mode = args(leaf)
        .string("fadingMode")
        .or_else(|| args(leaf).string("transitionVisibilityMode"));
    let first = runs.len();
    let mut least = f64::INFINITY;
    for &view in views {
        if yes(view, "stays") || yes(view, "moved") {
            continue;
        }
        let phase = view.string("phase").unwrap_or(scene.phase);
        if !matches!(phase, "enter" | "exit")
            || match mode {
                Some("fade_in" | "mode_in") => phase != "enter",
                Some("fade_out" | "mode_out") => phase != "exit",
                _ => false,
            }
        {
            continue;
        }
        let mut run = Run {
            view,
            phase,
            leaf,
            delay: 0.,
            pixels: pixels(views::rect(view.at("box"))?, density),
        };
        run.delay = delay(scene, &run);
        if run.delay.is_nan() {
            least = f64::NAN
        } else if !least.is_nan() {
            least = least.min(run.delay)
        }
        runs.push(run)
    }
    let mut end = at;
    for run in &mut runs[first..] {
        run.delay = at + (run.delay - least + wait);
        if run.delay.is_nan() {
            end = f64::NAN
        } else if !end.is_nan() {
            end = end.max(run.delay + run.duration())
        }
    }
    Ok(end)
}
fn away(scene: &Scene, run: &Run) -> Read<[f64; 2]> {
    let [w, h] = scene.size;
    if name(run.leaf) == "slide" {
        return match edge(run.leaf, scene) {
            "left" => Ok([-w, 0.]),
            "right" => Ok([w, 0.]),
            "top" => Ok([0., -h]),
            "bottom" => Ok([0., h]),
            k => Err(gap("The edge of the slide is not known", k)),
        };
    }
    let [l, t, r, b] = scene.root;
    let [ex, ey] = scene
        .epicenter
        .map(center)
        .unwrap_or_else(|| middle(scene.root));
    let [x, y] = center(run.pixels);
    let size = (x - ex).hypot(y - ey);
    if size == 0. {
        return Err(gap(
            "Explode sends a view at the epicenter in a random direction (Math.random)",
            &path(run.view.at("path")),
        ));
    }
    let far = (ex - l)
        .max(r - l - (ex - l))
        .hypot((ey - t).max(b - t - (ey - t)));
    Ok([x - ex, y - ey].map(|d| (far * d / size + 0.5).floor() / scene.density.unwrap_or(1.)))
}
pub(super) fn animate(
    phase: &str,
    input: &str,
    hidden: f64,
    shown: f64,
    times: F,
    unit: bool,
) -> F {
    let (from, to) = if phase == "enter" {
        (hidden, shown)
    } else {
        (shown, hidden)
    };
    let mut a = obj([
        ("phase", text(phase)),
        ("input", text(input)),
        ("values", obj([("from", n(from)), ("to", n(to))])),
        (
            "spec",
            obj([("type", text("objectAnimator")), ("arguments", times)]),
        ),
    ]);
    if unit {
        a.put("unit", text("dp"))
    }
    a
}
pub(super) fn append(out: &mut Vec<F>, scene: &Scene, run: &Run, extra: f64) -> Read<()> {
    let times = run.arguments(run.delay + extra);
    if name(run.leaf) == "fade" {
        out.push(animate(
            run.phase,
            "alpha",
            0.,
            num(run.view, "alpha", 1.),
            times,
            false,
        ))
    } else {
        for (k, d) in ["translationX", "translationY"]
            .into_iter()
            .zip(away(scene, run)?)
        {
            if d != 0. {
                out.push(animate(
                    run.phase,
                    k,
                    d,
                    0.,
                    times.clone(),
                    scene.elevation.is_none(),
                ))
            }
        }
    }
    Ok(())
}
