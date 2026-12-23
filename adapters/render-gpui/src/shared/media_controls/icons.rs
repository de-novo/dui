//! The outlines of a media panel's icons, from the left edge and the middle of each.

type Outline = Vec<(f32, f32)>;

/// Points of an arc from `from` to `to` degrees, clockwise from the right.
fn arc(center: (f32, f32), radius: f32, from: f32, to: f32) -> Outline {
    (0..=16)
        .map(|step| {
            let angle = (from + (to - from) * step as f32 / 16.0).to_radians();
            (
                center.0 + radius * angle.cos(),
                center.1 + radius * angle.sin(),
            )
        })
        .collect()
}

/// The part of a ring right of `left`.
fn wave(center: (f32, f32), radii: (f32, f32), left: f32) -> Outline {
    let end = |radius: f32| {
        ((left - center.0) / radius)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    };
    let (inner, outer) = radii;
    let mut shape = arc(center, outer, -end(outer), end(outer));
    if inner > left - center.0 {
        shape.extend(arc(center, inner, end(inner), -end(inner)));
    }
    shape
}

pub(super) fn play(x: f32, y: f32) -> Outline {
    [(0.0, -5.8), (9.1, 0.0), (0.0, 5.8)]
        .map(|(dx, dy)| (x + dx, y + dy))
        .to_vec()
}

pub(super) fn volume(x: f32, y: f32) -> Vec<Outline> {
    let speaker = [
        (0.0, -2.5),
        (3.0, -2.5),
        (7.5, -7.0),
        (7.5, 7.0),
        (3.0, 2.5),
        (0.0, 2.5),
    ];
    let speaker = speaker.map(|(dx, dy)| (x + dx, y + dy)).to_vec();
    let center = (x + 7.7, y);
    vec![
        speaker,
        wave(center, (0.0, 3.5), x + 9.25),
        wave(center, (5.25, 7.25), x + 9.25),
    ]
}

/// The loudspeaker under a bar from corner to corner that keeps a gap above it.
pub(super) fn muted(x: f32, y: f32) -> Vec<Outline> {
    const MIDDLE: (f32, f32) = (7.5, 0.0);
    let angle = |(x, y): (f32, f32)| (y - MIDDLE.1).atan2(x - MIDDLE.0).to_degrees();
    let bend = |radius, from, to| arc(MIDDLE, radius, angle(from), angle(to));
    // The speaker, the bar and the foot of the wave are one piece.
    let mut body = vec![
        (0.0, -2.5),
        (3.96, -2.5),
        (0.0, -6.46),
        (1.04, -7.5),
        (15.0, 6.42),
        (13.96, 7.46),
    ];
    body.extend(bend(7.5, (12.25, 5.79), (9.17, 7.31)));
    body.extend(bend(5.8, (9.17, 5.55), (11.0, 4.62)));
    body.extend([(7.5, 1.04), (7.5, 6.6), (3.4, 2.5), (0.0, 2.5)]);
    let top = vec![(5.8, -4.93), (7.5, -6.67), (7.5, -3.25)];
    let mut near = bend(3.75, (9.17, -3.36), (11.22, 0.46));
    near.push((9.17, -1.55));
    let mut far = bend(7.5, (9.17, -7.31), (14.17, 3.42));
    far.extend(bend(5.8, (12.92, 2.2), (9.17, -5.55)));
    let mut pieces = vec![body, top, near, far];
    for (dx, dy) in pieces.iter_mut().flatten() {
        (*dx, *dy) = (x + *dx, y + *dy);
    }
    pieces
}

pub(super) fn full_screen(x: f32, y: f32) -> Vec<Outline> {
    let corner = [
        (0.0, 0.0),
        (4.2, 0.0),
        (4.2, 1.7),
        (1.7, 1.7),
        (1.7, 4.2),
        (0.0, 4.2),
    ];
    let side = 11.8;
    [(false, false), (true, false), (false, true), (true, true)]
        .map(|(right, low)| {
            let place = |at: f32, far: bool| if far { side - at } else { at };
            corner
                .map(|(dx, dy)| (x + place(dx, right), y - side / 2.0 + place(dy, low)))
                .to_vec()
        })
        .to_vec()
}
