//! Original marks at the measured sizes. Keep the gesture order used by shortcut rows.
use crate::round;
use std::f64::consts::{FRAC_PI_4, PI};

type Point = (f64, f64);
fn at((x, y): Point) -> String {
    format!("{} {}", round(x), round(y))
}
fn polar((x, y): Point, r: f64, a: f64) -> Point {
    (x + r * a.cos(), y + r * a.sin())
}
fn circle((x, y): Point, r: f64) -> String {
    let left = at((x - r, y));
    let right = at((x + r, y));
    format!("M{left}A{r} {r} 0 1 0 {right}A{r} {r} 0 1 0 {left}Z")
}
fn head(tip: Point, a: f64) -> String {
    format!(
        "M{}L{}L{}",
        at(polar(tip, -7., a + FRAC_PI_4)),
        at(tip),
        at(polar(tip, -7., a - FRAC_PI_4))
    )
}
fn arrow(start: Point, tip: Point) -> String {
    format!(
        "M{}L{}{}",
        at(start),
        at(tip),
        head(tip, (tip.1 - start.1).atan2(tip.0 - start.0))
    )
}
fn pinch(stretch: bool) -> String {
    let mut path = circle((14., 50.), 7.) + &circle((50., 14.), 7.);
    let between = |t: f64| (14. + 36. * t, 50. - 36. * t);
    for (near, inner) in [(0.28, 0.44), (0.72, 0.56)] {
        let (a, b) = if stretch {
            (inner, near)
        } else {
            (near, inner)
        };
        path += &arrow(between(a), between(b));
    }
    path
}
fn turn(clockwise: bool) -> String {
    let (x, end, a) = if clockwise {
        (12, 52., 1.1)
    } else {
        (52, 12., PI - 1.1)
    };
    format!(
        "{}{}M{x} 26A22 22 0 0 {} {end} 26{}",
        circle((20., 44.), 7.),
        circle((44., 44.), 7.),
        u8::from(clockwise),
        head((end, 26.), a)
    )
}
fn swipe(fingers: &[f64], right: bool) -> String {
    let point = |x: f64, y| (if right { 64. - x } else { x }, y);
    let rings: String = fingers.iter().map(|&y| circle(point(48., y), 7.)).collect();
    rings + &arrow(point(34., 32.), point(8., 32.))
}
pub(crate) fn gestures() -> [(&'static str, String); 8] {
    [
        ("pinch", pinch(false)),
        ("stretch", pinch(true)),
        ("rotate-clockwise", turn(true)),
        ("rotate-counterclockwise", turn(false)),
        ("two-finger-swipe-left", swipe(&[20., 44.], false)),
        ("two-finger-swipe-right", swipe(&[20., 44.], true)),
        ("swipe-left", swipe(&[32.], false)),
        ("swipe-right", swipe(&[32.], true)),
    ]
}
// Reverse winding cuts out the inside of the frame.
fn diamond(r: f64, sweep: bool) -> String {
    let sign = if sweep { 1. } else { -1. };
    let corners = (0..4)
        .map(|i| {
            let turn = if sweep { i } else { 3 - i };
            let a = f64::from(turn) * PI / 2.;
            let center = polar((24., 24.), 16., a);
            format!(
                "{}A{r} {r} 0 0 {} {}",
                at(polar(center, r, a - sign * FRAC_PI_4)),
                u8::from(sweep),
                at(polar(center, r, a + sign * FRAC_PI_4))
            )
        })
        .collect::<Vec<_>>();
    format!("M{}Z", corners.join("L"))
}
fn wheel(center: Point, outer: f64, inner: f64, bore: f64) -> String {
    let edges = (0..16)
        .map(|i| {
            let r = if i % 2 == 0 { outer } else { inner };
            let point = |side: f64| at(polar(center, r, (f64::from(i) + side) * PI / 8.));
            format!("{}L{}", point(-0.5), point(0.5))
        })
        .collect::<Vec<_>>();
    format!("M{}Z{}", edges.join("L"), circle(center, bore))
}
pub(crate) fn apps() -> String {
    diamond(8., true)
        + &diamond(3., false)
        + &wheel((19., 19.), 8., 6., 3.)
        + &wheel((30., 29.), 6., 4.4, 2.)
}
pub(crate) const MARKS: &[(&str, u8, &str, f64)] = &[
    ("check", 20, "M5 10L9 14L15 6", 2.0),
    ("dash", 20, "M6 10H14", 4.0),
    ("itemCheck", 16, "M3 8L6.5 11.5L12.5 4.5", 2.0),
    ("down", 16, "M4 7L8 11L12 7", 2.0),
    ("up", 16, "M4 10L8 6L12 10", 2.0),
    ("right", 16, "M7 4L11 8L7 12", 2.0),
    ("left", 16, "M9 4L5 8L9 12", 2.0),
    ("plus", 16, "M7 3H9V7H13V9H9V13H7V9H3V7H7Z", 0.0),
    ("addColor", 14, "M6 0H8V6H14V8H8V14H6V8H0V6H6Z", 0.0),
    ("minus", 16, "M3 7H13V9H3Z", 0.0),
    ("close", 16, "M5 5L11 11M11 5L5 11", 2.0),
    ("minimize", 16, "M4 10H12V12H4Z", 0.0),
    ("maximize", 16, "M4 4H12V12H4ZM6 6V10H10V6Z", 0.0),
    ("restore", 16, "M5 5H11V11H5ZM7 7V9H9V7Z", 0.0),
    (
        "search",
        16,
        "M6.5 1A5.5 5.5 0 1 1 6.5 12A5.5 5.5 0 1 1 6.5 1ZM10.5 10.5L14 14",
        2.0,
    ),
    (
        "eye",
        16,
        "M0 8C2 4.5 4.8 2 8 2S14 4.5 16 8C14 11.5 11.2 14 8 14S2 11.5 0 8ZM8 4A4 4 0 1 0 8 12A4 4 0 1 0 8 4ZM8 6A2 2 0 1 1 8 10A2 2 0 1 1 8 6Z",
        0.0,
    ),
    (
        "clear",
        16,
        "M0 8L4.3 3.2C5 2.4 6 2 7 2H13A3 3 0 0 1 16 5V11A3 3 0 0 1 13 14H7C6 14 5 13.6 4.3 12.8ZM10 6.6L8.7 5.3L7.3 6.7L8.6 8L7.3 9.3L8.7 10.7L10 9.4L11.3 10.7L12.7 9.3L11.4 8L12.7 6.7L11.3 5.3Z",
        0.0,
    ),
    (
        "volume",
        16,
        "M1 6H4L8 2.5V13.5L4 10H1ZM10.5 5.5A3.5 3.5 0 0 1 10.5 10.5M12.5 3.5A6.3 6.3 0 0 1 12.5 12.5",
        1.6,
    ),
    ("on", 16, "M7 2H9V14H7Z", 0.0),
    ("off", 16, "M8 4A4 4 0 1 1 8 12A4 4 0 1 1 8 4Z", 2.0),
    (
        "locked",
        16,
        "M4 7V5A4 4 0 0 1 12 5V7A2 2 0 0 1 14 9V14A1 1 0 0 1 13 15H3A1 1 0 0 1 2 14V9A2 2 0 0 1 4 7ZM6 7H10V5A2 2 0 0 0 6 5Z",
        0.0,
    ),
    (
        "unlocked",
        16,
        "M12 8A2 2 0 0 1 14 10V15A1 1 0 0 1 13 16H3A1 1 0 0 1 2 15V10A2 2 0 0 1 4 8H10V4A2 2 0 0 0 6 4V5A1 1 0 0 1 4 5V4A4 4 0 0 1 12 4Z",
        0.0,
    ),
    ("play", 16, "M4 2.5L13 8L4 13.5Z", 0.0),
];
