//! Pieces of glass that come and go in a container of SwiftUI against what the motion hosts saw:
//! scripts/platforms/uikit-motion.mjs records fixtures/native-motion/swiftui-glass.json.
use super::*;

fn rows() -> &'static V {
    &read("fixtures/native-motion/swiftui-glass.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "modifier", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
const LENGTH: f64 = 1000.;
/// The host shows a piece that has another box as another view.
fn named(pieces: impl Js) -> V {
    let pieces = json!(pieces);
    each_of(&pieces, |piece| {
        with(piece.clone(), json!({"node": piece.clone().to_string()}))
    })
}
fn is_among(pieces: &V, piece: &V) -> bool {
    let mut pieces = list(pieces).iter();
    pieces.any(|other| other["node"] == piece["node"])
}
/// What lies on a piece in the host.
fn mark_of(given3: impl Js) -> V {
    let given3 = json!(given3);

    json!({"x": num(&given3["x"]) + 3., "y": num(&given3["y"]) + 2., "width": 10, "height": 10})
}
fn converted(given4: impl Js, box_: impl Js, more: impl Js) -> V {
    let given4 = json!(given4);

    let box_ = json!(box_);
    let more = json!(more);
    let fact = with(
        json!({"from": from(), "platform": "iOS", "motion": "transition", "transition": format!("GlassEffectTransition.{}", say(&given4["transition"])), "spec": {"type": "linear", "arguments": {"duration": LENGTH / 1000.}}, "cornerRadius": box_["cornerRadius"], "glass": {"node": box_["node"], "before": given4["before"], "after": given4["after"], "spacing": sent(&given4["spacing"]), "content": [with(json!({"node": "label"}), mark_of(&box_))]}}),
        more.clone(),
    );
    convert_motion(json!([fact]), json!({"target": "card"}))
}
/// A value of a node at a time, by what `read` finds in a keyframe.
fn value_of(
    animations: &V,
    (node, property): (&str, &str),
    part: Option<&str>,
    time: f64,
    read: impl Fn(&V) -> f64,
    rest: f64,
) -> f64 {
    track_of(animations, node, property, part)
        .map_or(rest, |(track, timing)| along(track, timing, time, read))
}
#[derive(Clone, Copy)]
struct Area {
    at: [f64; 2],
    size: [f64; 2],
}
fn area_of(area: &V) -> Area {
    let two = |names: [&str; 2]| names.map(|name| num(&area[name]));
    Area {
        at: two(["x", "y"]),
        size: two(["width", "height"]),
    }
}
/// An area of a node on the screen: moved, and scaled around its own middle.
fn drawn(animations: &V, node: &str, area: Area, time: f64) -> ([f64; 2], [f64; 2]) {
    let part = |name: &str, read: &dyn Fn(&V, &str) -> f64, rest: f64| {
        ["x", "y"].map(|axis| {
            let read = |v: &V| read(&v["operations"][0], axis);
            value_of(
                animations,
                (node, "transform"),
                Some(name),
                time,
                read,
                rest,
            )
        })
    };
    let moved = part(
        "translate",
        &|v, axis| num(&v["translate"][axis]["value"]),
        0.,
    );
    let scale = part("scale", &|v, axis| num(&v["scale"][axis]), 1.);
    let at =
        [0, 1].map(|axis| area.at[axis] + moved[axis] + area.size[axis] * (1. - scale[axis]) / 2.);
    (at, scale)
}
fn within((at, scale): ([f64; 2], [f64; 2]), area: Area) -> Area {
    Area {
        at: [0, 1].map(|axis| at[axis] + area.at[axis] * scale[axis]),
        size: [0, 1].map(|axis| area.size[axis] * scale[axis]),
    }
}
/// What is seen of a piece at a time: its shape and what lies on it.
#[derive(Default)]
struct Seen {
    shapes: Vec<Vec<f64>>,
    contents: Vec<Vec<f64>>,
}
fn seen(animations: &V, phase: &V, piece: &V, time: f64) -> Seen {
    let own = keep(animations, |one| one["trigger"]["phase"] == *phase);
    let get = |of: (&str, &str), read: &dyn Fn(&V) -> f64, rest: f64| {
        value_of(&own, of, None, time, read, rest)
    };
    let plain = |v: &V| num(&v["value"]);
    let area = area_of(piece);
    let side = |name: &str| {
        let read = |v: &V| num(&v["clips"][0]["shape"]["xywh"][name]["value"]);
        get(("card", "decorationArea"), &read, num(&piece[name]))
    };
    let surface = Area {
        at: [0., 0.],
        size: [side("width"), side("height")],
    };
    let card = drawn(&own, "card", area, time);
    let opacity = get(("card", "opacity"), &plain, 1.);
    let is_hidden = list(&own).iter().any(|one| {
        list(&one["tracks"]).iter().any(|track| {
            track["property"] == "visibility" && track["keyframes"][0]["value"]["value"] == "hidden"
        })
    });
    let round = num(&piece["cornerRadius"])
        .min(surface.size[0] / 2.)
        .min(surface.size[1] / 2.);
    let round = get(("card", "borderRadius"), &plain, round);
    let radius = round * card.1[0];
    let down = get(("card", "borderTopLeftRadiusY"), &plain, round) * card.1[1];
    assert!((down - radius).abs() < 0.2);
    let mark = area_of(&mark_of(piece));
    let inside = Area {
        at: [0, 1].map(|axis| mark.at[axis] - area.at[axis]),
        ..mark
    };
    let in_piece = drawn(&own, "label", inside, time);
    let content = within(
        in_piece,
        Area {
            at: [0., 0.],
            ..mark
        },
    );
    let shown = opacity * get(("label", "opacity"), &plain, 1.);
    let blur = |v: &V| num(&v["operations"][0]["radius"]["value"]);
    let blur = get(("label", "filter"), &blur, 0.);
    let row = |area: Area, more: &[f64]| [&area.at[..], &area.size, more].concat();
    let mut seen = Seen::default();
    if !is_hidden {
        seen.shapes.push(row(within(card, surface), &[radius]));
    }
    if shown > 1e-9 {
        seen.contents
            .push(row(within(card, content), &[shown, blur]));
    }
    seen
}
fn in_order(mut all: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    all.sort_by(|one, other| {
        let by = |at: usize| one[at].total_cmp(&other[at]);
        by(0).then(by(2)).then(by(1))
    });
    all
}
fn near(found: Vec<Vec<f64>>, expected: &V, what: &str) {
    let numbers = |row: &V| list(row).iter().map(num).collect();
    let expected = in_order(list(expected).iter().map(numbers).collect());
    let found = in_order(found);
    assert_eq!(
        found.len(),
        expected.len(),
        "{what}: {found:?}, not {expected:?}"
    );
    for (values, other) in found.iter().zip(&expected) {
        for (at, value) in values.iter().enumerate() {
            assert!(
                (value - other[at]).abs() < 0.11,
                "{what}: {values:?}, not {other:?}"
            );
        }
    }
}
#[test]
fn pieces_of_glass_come_and_go_as_swiftui_shows_them() {
    for given in list(&rows()) {
        let name = word(&given["name"]);
        let [before, after] = ["before", "after"].map(|side| named(&given[side]));
        let row = with(given.clone(), json!({"before": before, "after": after}));
        let still = keep(&after, |piece| is_among(&before, piece));
        let mut moving = Vec::new();
        for (phase, pieces, others) in [("enter", &after, &before), ("exit", &before, &after)] {
            for piece in list(&keep(pieces, |piece| !is_among(others, piece))) {
                let result = converted(&row, piece, undef());
                check(&result["unresolved"], &json!([]), name);
                moving.push((json!(phase), piece.clone(), result["animations"].clone()));
            }
        }
        for at in list(&given["at"]) {
            let share = num(&at[0]);
            // Where no piece comes or goes, those after the change are there at once.
            let is_still = moving.iter().all(|(_, _, runs)| list(runs).is_empty());
            let resting = list(if is_still { &after } else { &still }).iter();
            let mut shown: Vec<_> = resting
                .map(|piece| seen(&json!([]), &json!("enter"), piece, 0.))
                .collect();
            if !is_still {
                let moving = moving.iter();
                shown.extend(
                    moving.map(|(phase, piece, runs)| seen(runs, phase, piece, share * LENGTH)),
                );
            }
            let (mut shapes, mut contents) = (Vec::new(), Vec::new());
            for piece in shown {
                shapes.extend(piece.shapes);
                contents.extend(piece.contents);
            }
            near(
                shapes,
                &at[1]["shapes"],
                &format!("{name}, shapes at {share}"),
            );
            let what = format!("{name}, contents at {share}");
            near(contents, &at[1]["contents"], &what);
        }
    }
}

#[test]
fn glass_needs_the_pieces_around_it_and_the_nodes_on_it() {
    let made28 = rows();
    let row = without(&made28[0], &["before", "after"]);
    let made29 = named(&made28[0]["after"]);
    let reason = |glass: V| {
        converted(
            with(
                row.clone(),
                json!({"before": made28[0]["before"], "after": made28[0]["after"]}),
            ),
            &made29[0],
            json!({"glass": glass}),
        )["unresolved"][0]["reason"]
            .clone()
    };
    says(&reason(undef()), &["pieces of glass"]);
    says(
        &reason(json!({"node": made29[0]["node"], "before": made28[0]["before"]})),
        &["pieces of glass"],
    );
    says(
        &reason(json!({"node": "other", "before": made28[0]["before"], "after": [made29[0]]})),
        &["box of a piece"],
    );
    says(
        &reason(
            json!({"node": made29[0]["node"], "before": made28[0]["before"], "after": [made29[0]]}),
        ),
        &["nodes on the glass"],
    );
}

#[test]
fn only_glass_that_comes_out_of_a_neighbour_needs_the_spacing_of_the() {
    let row = find(&rows(), |row30| {
        row30["transition"] == "materialize" && !truthy(&json!(size(&row30["before"])))
    });
    let made31 = named(&row["after"]);
    same!(
        converted(
            with(
                row.clone(),
                json!({"after": [made31[0]], "spacing": undef()})
            ),
            &made31[0],
            undef()
        )["unresolved"],
        []
    );
}
