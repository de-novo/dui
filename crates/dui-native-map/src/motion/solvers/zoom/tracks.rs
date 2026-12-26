//! Build both clip paths and transforms from the same retained samples.
use super::*;

pub(super) fn px(value: f64) -> F {
    obj([("value", number(value)), ("unit", text("px"))])
}
fn length(value: f64) -> F {
    obj([
        ("kind", text("length")),
        ("value", number(value)),
        ("unit", text("px")),
    ])
}
fn opacity(value: f64) -> F {
    obj([("kind", text("number")), ("value", number(value))])
}
fn declaration(property: &str, value: F) -> F {
    obj([("property", text(property)), ("value", value)])
}
fn key(offset: f64, value: F) -> F {
    obj([("offset", number(offset)), ("value", value)])
}
pub(super) fn track(
    property: &str,
    rows: &[&Moment],
    sample: impl Fn(&Moment) -> F,
    last: Option<F>,
) -> F {
    let mut frames = rows
        .iter()
        .map(|m| key(m.offset, sample(m)))
        .collect::<Vec<_>>();
    if let Some(end) = last {
        frames.push(key(1., end))
    }
    obj([("property", text(property)), ("keyframes", F::List(frames))])
}
pub(super) fn part(id: &str, place: &str, style: Vec<F>, tracks: Vec<F>) -> F {
    obj([
        (
            "part",
            obj([
                ("id", text(id)),
                ("place", text(place)),
                ("style", F::List(style)),
            ]),
        ),
        ("tracks", F::List(tracks)),
    ])
}
pub(super) fn style(cover: bool) -> Vec<F> {
    let mut style = vec![declaration(
        "position",
        obj([("kind", text("keyword")), ("value", text("absolute"))]),
    )];
    if cover {
        style.extend(["top", "right", "bottom", "left"].map(|edge| declaration(edge, length(0.))))
    }
    style
}
fn cut([x, y, w, h, r]: [f64; 5]) -> F {
    let mut rect = obj([
        ("x", px(x)),
        ("y", px(y)),
        ("width", px(w)),
        ("height", px(h)),
    ]);
    if r != 0. {
        let corner = obj([("x", px(r)), ("y", px(r))]);
        rect.put(
            "round",
            obj(["topLeft", "topRight", "bottomRight", "bottomLeft"]
                .map(|name| (name, corner.clone()))),
        )
    }
    let shape = obj([("xywh", rect)]);
    obj([
        ("kind", text("clipShape")),
        ("clips", F::List(vec![obj([("shape", shape)])])),
    ])
}
fn transformed(m: &Moment, index: usize, size: Pair, origin: Pair) -> F {
    let Content { at, scale } = m.inside[index];
    let translation = |i: usize| px(at[i] - origin[i] * size[i] * (1. - scale));
    let scaled = obj([("scale", obj([("x", number(scale)), ("y", number(scale))]))]);
    let moved = obj([(
        "translate",
        obj([("x", translation(0)), ("y", translation(1))]),
    )]);
    let value = obj([
        ("kind", text("transforms")),
        ("operations", F::List(vec![scaled, moved])),
    ]);
    obj([
        ("offset", number(m.offset)),
        ("value", value),
        ("composition", text("add")),
    ])
}
fn placed(rows: &[&Moment], index: usize, size: Pair, origin: Pair) -> Vec<F> {
    let frames = rows
        .iter()
        .map(|m| transformed(m, index, size, origin))
        .collect();
    vec![
        obj([
            ("property", text("transform")),
            ("part", text("functions")),
            ("keyframes", F::List(frames)),
        ]),
        track("clipShape", rows, |m| cut(m.seen(index)), None),
    ]
}
const SIDES: [&str; 4] = ["left", "top", "width", "height"];
fn element(scene: &Scene, rows: &[&Moment]) -> F {
    let [w, h] = scene.sizes[1];
    let mut copied = style(false);
    copied.extend(
        SIDES
            .into_iter()
            .zip([0., 0., w, h])
            .map(|(key, value)| declaration(key, length(value))),
    );
    copied.push(declaration("opacity", opacity(0.)));
    let mut tracks = placed(rows, 1, [w, h], [0.5; 2]);
    let last = Some(opacity(0.));
    tracks.push(if scene.enter {
        track(
            "opacity",
            &[rows[0], rows[rows.len() - 1]],
            |_| opacity(1.),
            last,
        )
    } else {
        track("opacity", rows, |m| opacity(m.shown), last)
    });
    let place = if scene.enter { "before" } else { "after" };
    part(&format!("zoom-element-{place}"), place, copied, tracks)
}
pub(super) fn effects(v: &F, scene: &Scene, rows: &[&Moment]) -> Read<Vec<F>> {
    let [x, y, ..] = v.at("origin").items() else {
        return Err(INVALID.into());
    };
    let mut screen = placed(rows, 0, scene.sizes[0], [scalar(x)?, scalar(y)?]);
    if scene.enter {
        screen.push(track("opacity", rows, |m| opacity(m.shown), None))
    }
    let mut out = paint::overlays(v, scene, rows)?;
    let mut ground = vec![paint::background(v, scene, rows)?];
    for (i, side) in SIDES.into_iter().chain(["borderRadius"]).enumerate() {
        ground.push(track(
            side,
            rows,
            |m| length([m.at[0], m.at[1], m.size[0], m.size[1], m.radius][i]),
            None,
        ))
    }
    out.push(part("zoom-ground", "before", style(false), ground));
    out.push(element(scene, rows));
    out.push(obj([("tracks", F::List(screen))]));
    Ok(out)
}
