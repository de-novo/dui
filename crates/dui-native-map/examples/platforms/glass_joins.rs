//! The rule by which close pieces of glass join, against the outlines that
//! scripts/platforms/glass-joins.mjs recorded.
use super::*;

/// SwiftUI's own spacing, which it uses for a container without one.
const USUAL: f64 = 8.;
fn cases() -> &'static V {
    &read("fixtures/native-glass/joins.json")["cases"]
}
/// The signed distance from a rounded box, and the direction in which it grows.
struct Away {
    value: f64,
    way: [f64; 2],
}
fn distance([x, y, width, height, radius]: [f64; 5], [px, py]: [f64; 2]) -> Away {
    let [dx, dy] = [px - x - width / 2., py - y - height / 2.];
    let [qx, qy] = [
        dx.abs() - width / 2. + radius,
        dy.abs() - height / 2. + radius,
    ];
    let [out_x, out_y] = [qx.max(0.), qy.max(0.)];
    let length = out_x.hypot(out_y);
    let way = if length > 0. {
        [out_x / length, out_y / length]
    } else if qx > qy {
        [1., 0.]
    } else {
        [0., 1.]
    };
    Away {
        value: length + qx.max(qy).min(0.) - radius,
        way: [way[0] * sign(dx), way[1] * sign(dy)],
    }
}
/// The distance from two pieces that join: the quadratic smooth minimum of both distances. It
/// reaches as far as `spacing` where the edges face each other, half as far at a right angle, and
/// not at all where they run the same way.
fn joined(first: &Away, second: &Away, spacing: f64) -> f64 {
    let dot = first.way[0] * second.way[0] + first.way[1] * second.way[1];
    let reach = spacing * (1. - dot) / 2.;
    let share = if reach > 0. {
        (1. - (first.value - second.value).abs() / reach).max(0.)
    } else {
        0.
    };
    first.value.min(second.value) - share * share * reach / 4.
}
fn numbers<const N: usize>(row: &V) -> [f64; N] {
    let row: Vec<f64> = list(row).iter().map(num).collect();
    row.try_into().expect("a row of its length")
}
/// How far the measured outline lies from the one of the rule, in points.
fn misses(one: &V) -> V {
    let spacing = one["spacing"].as_f64().unwrap_or(USUAL);
    let [first, second] = [0, 1].map(|at| numbers(&one["pieces"][at]));
    each_of(&one["outline"], |point| {
        let point = numbers(point);
        json!(joined(&distance(first, point), &distance(second, point), spacing).abs())
    })
}
#[test]
fn close_pieces_of_glass_join_by_one_rule_in_uikit_and_swiftui() {
    for one in list(&keep(&cases(), |row3| !truthy(&row3["union"]))) {
        let found = misses(&one);
        assert!(size(&found) > 40., "{}", say(&one["name"]));
        // Beside a sharp corner the direction turns within a point, and up to half a point is missed.
        assert!(
            maximum(&found) < 0.5,
            "{}: {}",
            say(&one["name"]),
            maximum(&found)
        );
        assert!(
            size(&keep(&found, |miss| num(&miss) > 0.13)) <= 2.,
            "{}",
            say(&one["name"])
        );
    }
}

#[test]
fn a_union_is_one_piece_in_the_box_around_its_members() {
    let made5 = keep(&cases(), |row4| truthy(&row4["union"]));
    let edges = |at: usize, long: usize| {
        let pieces = &made5[0]["pieces"];
        [
            minimum(&each_of(pieces, |one| one[at].clone())),
            maximum(&each_of(pieces, |one| {
                json!(num(&one[at]) + num(&one[long]))
            })),
        ]
    };
    let [[left, right], [top, bottom]] = [edges(0, 2), edges(1, 3)];
    let radius = num(&made5[0]["pieces"][0][4]);
    let whole = [left, top, right - left, bottom - top, radius];
    for point in list(&made5[0]["outline"]) {
        let miss = distance(whole, numbers(point)).value.abs();
        assert!(miss < 0.3, "{point}: {miss}");
    }
}
