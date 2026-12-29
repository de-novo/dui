//! EpicenterTranslateClipReveal. A frame holds integer edges and a float
//! translation, then removes that translation before constructing its clip.
use super::{
    delays::eased,
    schedule::{Run, Scene},
    visibility::center,
    *,
};
fn dp(value: f64) -> F {
    obj([("value", n(six_decimals(value))), ("unit", text("dp"))])
}
fn frame(t: f64, value: F) -> F {
    obj([("offset", n(six_decimals(t))), ("value", value)])
}
fn axis(scene: &Scene, axis: usize, t: f64) -> [f64; 3] {
    let bounds = scene.root;
    let epicenter = scene.epicenter.unwrap_or(bounds);
    let shown = [bounds[axis], bounds[axis + 2], 0.];
    let hidden = [
        epicenter[axis],
        epicenter[axis + 2],
        center(epicenter)[axis] - center(bounds)[axis],
    ];
    let (a, b) = if scene.phase == "enter" {
        (hidden, shown)
    } else {
        (shown, hidden)
    };
    let mut values: [f64; 3] =
        std::array::from_fn(|i| a[i] + f64::from(((b[i] - a[i]) as f32 * t as f32).trunc()));
    values[2] = f64::from(values[2] as f32);
    let [l, r, d] = values;
    let density = scene.density.unwrap_or(1.);
    [
        (l - d.trunc()) / density,
        (r - d.trunc()) / density,
        d / density,
    ]
}
fn curve(g: &F, k: &str, default: &str) -> Read<F> {
    curves::read(
        "Android",
        g.field(k).filter(|v| exists(v)).unwrap_or(&text(default)),
        0,
    )
}
pub(super) fn animation(scene: &Scene, run: &Run) -> Read<F> {
    let g = args(run.leaf);
    let x = curve(g, "interpolatorX", "linear_out_slow_in")?;
    let y = curve(g, "interpolatorY", "fast_out_slow_in")?;
    let z = curve(g, "interpolatorZ", "fast_out_slow_in")?;
    let rate=scene.rate.ok_or("The reveal moves by whole pixels on each frame, and the frames are those of the device's refresh rate")?;
    let duration = run.duration();
    let count = (duration * rate / 1000.).ceil();
    if count > 65536. {
        return Err("The movement needs too many samples".into());
    }
    let mut moved = vec![];
    let mut clips = vec![];
    let mut heights = vec![];
    let density = scene.density.unwrap_or(1.);
    let elevation = scene.elevation.unwrap_or(0.);
    let depth = f64::from((elevation * density) as f32);
    let (a, b) = if scene.phase == "enter" {
        (-depth, 0.)
    } else {
        (0., -depth)
    };
    for i in 0..=count as usize {
        let t = (i as f64 * 1000. / rate / duration).min(1.);
        let [left, right, dx] = axis(scene, 0, eased(&x, t)?);
        let [top, bottom, dy] = axis(scene, 1, eased(&y, t)?);
        let translate = obj([("x", dp(dx)), ("y", dp(dy))]);
        let mut key = frame(
            t,
            obj([
                ("kind", text("transforms")),
                ("operations", F::List(vec![obj([("translate", translate)])])),
            ]),
        );
        key.put("composition", text("accumulate"));
        moved.push(key);
        let xywh = obj([
            ("x", dp(left)),
            ("y", dp(top)),
            ("width", dp(right - left)),
            ("height", dp(bottom - top)),
        ]);
        let shape = obj([("shape", obj([("xywh", xywh)]))]);
        clips.push(frame(
            t,
            obj([("kind", text("clipShape")), ("clips", F::List(vec![shape]))]),
        ));
        let raised = (a + (b - a) * eased(&z, t)?) / density;
        heights.push(frame(
            t,
            overlay(&obj([("kind", text("length"))]), &dp(elevation + raised)),
        ));
    }
    let tracks = F::List(vec![
        obj([
            ("property", text("transform")),
            ("part", text("translate")),
            ("keyframes", F::List(moved)),
        ]),
        obj([
            ("property", text("clipShape")),
            ("keyframes", F::List(clips)),
        ]),
        obj([
            ("property", text("elevation")),
            ("keyframes", F::List(heights)),
        ]),
    ]);
    let mut timing = obj([("durationMs", n(duration))]);
    if run.delay != 0. {
        timing.put("delayMs", n(run.delay))
    }
    timing.put("fill", text("both"));
    Ok(obj([
        ("phase", text(scene.phase)),
        ("timing", timing),
        ("tracks", tracks),
    ]))
}
