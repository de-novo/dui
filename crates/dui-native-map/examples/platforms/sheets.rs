//! The page below a sheet of iOS against what Flutter's own widgets have on the way:
//! scripts/platforms/flutter-host/test/sheets.dart records them.
use super::*;

fn sheets() -> &'static V {
    &read("fixtures/native-motion/samples.json")["flutter"]["sheets"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
const STEP_MS: f64 = 25.;
/// Flutter solves its curves to a thousandth of the time, which is so much of the way at most
/// * where they are steep.
const WAY: f64 = 0.004;
/// An opacity has 256 steps in the model's colors.
const TONE: f64 = 0.1 * WAY + (0.5 / 255.);
fn size_of(area: &V) -> V {
    let [left, top, right, bottom] = [0, 1, 2, 3].map(|side| num(&area[side]));
    json!({"width": right - left, "height": bottom - top})
}
fn convert(given3: impl Js, given: impl Js) -> V {
    let given3 = json!(given3);

    let given = preset(given, json!({}));
    let type_ = (if truthy(&given3["hasParentSheet"]) {
        "CupertinoSheetTransition.secondary"
    } else {
        "CupertinoSheetRoute.delegatedTransition"
    });
    convert_motion(
        json!([with(
            json!({"from": from(), "platform": "Flutter", "motion": "widget", "type": type_, "arguments": (if truthy(&given3["hasParentSheet"]) { json!({}) } else { json!({"topViewPadding": given3["topViewPadding"], "brightness": given3["brightness"]}) }), "size": size_of(&given3["rest"])}),
            given.clone()
        )]),
        json!({"target": "card"}),
    )
}
type Point = [f64; 2];
/// The points of an outline: the ends of its segments and places along its curves.
fn points_of(segments: &V) -> Vec<Point> {
    let mut at = [0., 0.];
    let mut points = Vec::new();
    for segment in list(segments) {
        if segment["kind"] == "close" {
            continue;
        }
        let point = |x: &str, y: &str| [num(&segment[x]), num(&segment[y])];
        let (start, end) = (at, point("x", "y"));
        at = end;
        if segment["kind"] != "cubic" {
            points.push(end);
            continue;
        }
        let (one, two) = (point("x1", "y1"), point("x2", "y2"));
        points.extend([0.25, 0.5, 0.75, 1.].map(|t: f64| {
            [0, 1].map(|axis| {
                (1. - t).powi(3) * start[axis]
                    + 3. * (1. - t).powi(2) * t * one[axis]
                    + 3. * (1. - t) * t.powi(2) * two[axis]
                    + t.powi(3) * end[axis]
            })
        }));
    }
    points
}
/// The points of the cut at a time, where straight lines between its keyframes put them.
fn cut_at(animations: &V, time: f64) -> Vec<Point> {
    let cut = find(animations, |one| {
        one["tracks"][0]["property"] == "clipShape"
    });
    let at = between(&cut["tracks"][0], &cut["timing"], time);
    let segments = |end: usize| &at[end]["value"]["clips"][0]["shape"]["path"]["segments"];
    if at[1]["value"]["kind"] == "keyword" {
        return points_of(segments(0));
    }
    let share = num(&at[2]);
    let (start, end) = (list(segments(0)), segments(1));
    let shown = start.iter().enumerate().map(|(index, segment)| {
        let mut shown = segment.clone();
        for (key, value) in shown.as_object_mut().expect("segment") {
            if key != "kind" {
                let one = num(value);
                *value = json!(one + (num(&end[index][key]) - one) * share);
            }
        }
        shown
    });
    points_of(&shown.collect())
}
fn outline_of(corners: &V, size: &V) -> Vec<Point> {
    let radii = each_of(corners, |radius| {
        let radius = num(radius).max(0.1);
        json!({"x": radius, "y": radius})
    });
    let area = json!({"left": 0, "top": 0, "right": size["width"], "bottom": size["height"]});
    let name = "adapters/native-map/rust.mts#superellipseSegments";
    points_of(&call(name, json!([area, radii])))
}
fn distance([x, y]: Point, [ax, ay]: Point, [bx, by]: Point) -> f64 {
    let (dx, dy) = (bx - ax, by - ay);
    let length = dx * dx + dy * dy;
    let length = if length == 0. { 1. } else { length };
    let share = (((x - ax) * dx + (y - ay) * dy) / length).clamp(0., 1.);
    (x - ax - share * dx).hypot(y - ay - share * dy)
}
/// How far the points of one outline lie from another one at most.
fn apart(points: &[Point], outline: &[Point]) -> f64 {
    let nearest = |point: &Point| {
        let sides = outline.iter().enumerate();
        let away = sides
            .map(|(index, from)| distance(*point, *from, outline[(index + 1) % outline.len()]));
        away.fold(f64::INFINITY, f64::min)
    };
    points.iter().map(nearest).fold(f64::NEG_INFINITY, f64::max)
}
fn same(scene: &V) {
    let made = convert(scene, undef());
    same!(made["unresolved"], []);
    let of_phase = keep(&made["animations"], |one| {
        one["trigger"]["phase"] == scene["phase"]
    });
    let size = size_of(&scene["rest"]);
    let name = without(scene, &["samples"]).to_string();
    let middle = [
        num(&scene["rest"][0]) + num(&size["width"]) / 2.,
        num(&scene["rest"][1]) + num(&size["height"]) / 2.,
    ];
    for (index, sample) in list(&scene["samples"]).iter().enumerate() {
        let time = index as f64 * STEP_MS;
        let shown = shown_at(&of_phase, time, &size);
        for (side, seen) in list(&sample["box"]).iter().enumerate() {
            // The first and the third corner are the ends of the box.
            let corner = &shown["corners"][side / 2 * 2];
            let place = num(&corner[side % 2]) + middle[side % 2];
            assert!((place - num(seen)).abs() < WAY * 80., "{name} at {time}");
        }
        if !known(&sample["corners"]) {
            continue;
        }
        let (shade, seen) = (num(&shown["shade"]), num(&sample["shade"]));
        assert!(
            (shade - seen).abs() < TONE,
            "{name} at {time}: shade {shade}, not {seen}"
        );
        let outline = outline_of(&sample["corners"], &size);
        assert!(
            apart(&cut_at(&of_phase, time), &outline) < 0.15,
            "{name} at {time}: the corners"
        );
        let tracks = flat(&each_of(&of_phase, |one| one["tracks"].clone()));
        let ground = find(&tracks, |track| track["property"] == "background");
        let veil = slice(&ground["keyframes"][0]["value"]["value"], 0, Some(7));
        check(&veil, &sample["veil"], &name);
    }
    if !truthy(&scene["hasParentSheet"]) {
        let places = each_of(&made["parts"], |part| part["place"].clone());
        check(&places, &json!(["inside"]), &name);
    }
}
#[test]
fn a_page_below_a_sheet_moves_darkens_and_is_cut_as_in_flutter() {
    same!(size(&sheets()), 7);
    for scene in list(&sheets()) {
        same(scene);
    }
}

#[test]
fn the_cut_goes_away_with_the_sheet() {
    let made26 = convert(&sheets()[3], undef());
    let cuts = keep(&made26["animations"], |row27| {
        row27["tracks"][0]["property"] == "clipShape"
    });
    same!(
        each_of(&cuts, |row28| json!([
            row28["trigger"]["phase"],
            from_end(&row28["tracks"][0]["keyframes"], 1)["value"]["kind"]
        ])),
        [["enter", "keyword"], ["exit", "clipShape"]]
    );
}

#[test]
fn a_page_below_a_sheet_without_its_size_its_theme_or_the_room_at_the() {
    let made29 = sheets()[0].clone();
    fn reason(given: impl Js) -> V {
        convert(&sheets()[0], &given)["unresolved"][0]["reason"].clone()
    }
    says(&reason(json!({"size": undef()})), &["size of the element"]);
    says(
        &reason(json!({"arguments": {"topViewPadding": made29["topViewPadding"]}})),
        &["brightness"],
    );
    says(
        &reason(json!({"arguments": {"brightness": made29["brightness"]}})),
        &["topViewPadding"],
    );
}
