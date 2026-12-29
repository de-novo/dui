//! The navigation bars of two iOS screens against the parts that Flutter's own flight draws:
//! scripts/platforms/flutter-host/test/bars.dart records them, from the lowest to the highest one.
use super::*;

fn scenes() -> &'static V {
    &read("fixtures/native-motion/samples.json")["flutter"]["bars"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
const WIDTH: f64 = 390.;
fn roles() -> V {
    json!([
        "background",
        "leading",
        "backChevron",
        "backLabel",
        "middle",
        "largeTitle",
        "trailing",
        "bottom"
    ])
}
const STEP_MS: f64 = 50.;
/// Flutter solves its curves to a thousandth of the time. The steepest parts here, a fade in a
/// * fifth of the flight and a way of 390 pixels, move by so much in it.
const TONE: f64 = 0.015;
const NEAR: f64 = 1.6;
/// The host sets text on whole pixels.
const PIXEL: f64 = 1.;
fn bars_of(given3: impl Js) -> V {
    let given3 = json!(given3);

    let looks = json!({"title": given3["below"]["middle"]["style"], "back": sent(&given3["above"]["backLabel"]["style"])});
    let bar = |parts: V, large: V| json!({"width": WIDTH, "large": large, "parts": parts, "styles": with(looks.clone(), json!({"largeTitle": sent(&parts["largeTitle"]["style"])}))});
    json!({"below": bar(given3["below"].clone(), given3["belowLarge"].clone()), "above": bar(given3["above"].clone(), given3["aboveLarge"].clone())})
}
fn convert(scene: impl Js, side: impl Js, role: impl Js, given: impl Js) -> V {
    let scene = json!(scene);
    let given = preset(given, json!({}));
    convert_motion(
        json!([with(
            json!({"from": from(), "platform": "Flutter", "motion": "widget", "type": "CupertinoNavigationBar.transitionBetweenRoutes", "side": side, "role": role, "bars": bars_of(&scene)}),
            given.clone()
        )]),
        json!({"target": role, "direction": scene["direction"]}),
    )
}
fn channels(color: &V) -> [f64; 3] {
    let color = word(color);
    [1, 3, 5].map(|at| {
        let channel = u8::from_str_radix(&color[at..at + 2], 16);
        f64::from(channel.expect("hex color"))
    })
}
/// What the tracks of a part make of it at a time: its place, its size and its style.
struct Shown {
    x: f64,
    y: f64,
    scale: f64,
    style: V,
}
fn shown_at(animation: &V, time: f64) -> Shown {
    let mut shown = Shown {
        x: 0.,
        y: 0.,
        scale: 1.,
        style: json!({}),
    };
    let timing = &animation["timing"];
    for track in list(&animation["tracks"]) {
        let at = between(track, timing, time);
        let read = |get: &dyn Fn(&V) -> f64| along(track, timing, time, get);
        let kind = &at[0]["value"]["kind"];
        if track["part"] == "translate" {
            let moved = ["x", "y"]
                .map(|axis| read(&|v| num(&v["operations"][0]["translate"][axis]["value"])));
            [shown.x, shown.y] = moved;
        } else if track["part"] == "scale" {
            shown.scale = read(&|v| num(&v["operations"][0]["scale"]["x"]));
        } else {
            shown.style[word(&track["property"])] = if kind == "color" {
                json!([0, 1, 2].map(|index| read(&|v| channels(&v["value"])[index])))
            } else if kind == "keyword" {
                at[usize::from(num(&at[2]) >= 0.5)]["value"]["value"].clone()
            } else {
                json!(read(&|v| num(&v["value"])))
            };
        }
    }
    shown
}
#[track_caller]
fn near(one: f64, other: f64, most: f64, name: &str) {
    assert!((one - other).abs() <= most, "{name}: {one}, not {other}");
}
fn same_text(part: &V, seen: &V, shown: &V, name: &str) {
    let look = with(part["style"].clone(), shown.clone());
    let seen = &seen["style"];
    for (field, most) in [
        ("fontSize", 0.1),
        ("fontWeight", 1.5),
        ("letterSpacing", 0.01),
    ] {
        let what = format!("{name} {field}");
        near(num(&look[field]), num(&seen[field]), most, &what);
    }
    check(&look["fontFamily"], &seen["fontFamily"], name);
    let color = &look["color"];
    let color = if color.is_array() {
        [0, 1, 2].map(|index| num(&color[index]))
    } else {
        channels(color)
    };
    for (one, other) in color.into_iter().zip(channels(&seen["color"])) {
        near(one, other, 2.5, &format!("{name} color"));
    }
}
fn same(part: &V, animation: &V, seen: &V, time: f64, rtl: bool, name: &str) {
    let shown = shown_at(animation, time);
    let opacity = shown.style["opacity"].as_f64().unwrap_or(1.);
    near(
        opacity,
        num(&seen["opacity"]),
        TONE,
        &format!("{name} opacity"),
    );
    if truthy(&seen["style"]) {
        same_text(part, seen, &shown.style, name);
    }
    if shown.scale < 0.999 {
        return;
    }
    let area = or(&part["textBox"], &part["box"]);
    let there = or(&seen["textBox"], &seen["box"]);
    // A text that changes its size keeps the edge at which it starts.
    let edge = |area: &V| num(&area[0]) + if rtl { num(&area[2]) } else { 0. };
    near(
        edge(area) + shown.x,
        edge(there),
        NEAR,
        &format!("{name} x"),
    );
    let y = num(&area[1]) + shown.y;
    near(y, num(&there[1]), PIXEL + 0.2, &format!("{name} y"));
}
#[test]
fn the_parts_of_two_navigation_bars_fly_as_in_flutter() {
    let scenes = scenes();
    assert_eq!(list(&scenes).len(), 6);
    for (index, scene) in list(&scenes).iter().enumerate() {
        for phase in ["comes", "goes"] {
            let mut parts = Vec::new();
            for side in ["below", "above"] {
                for role in list(&roles()).iter().map(word) {
                    let part = &scene[side][role];
                    if !known(part) {
                        continue;
                    }
                    let made = convert(scene, side, role, undef());
                    same!(made["unresolved"], []);
                    let way = if (phase == "comes") == (side == "above") {
                        "enter"
                    } else {
                        "exit"
                    };
                    let animation = find(&made["animations"], |one| one["trigger"]["phase"] == way);
                    let tracks = &animation["tracks"];
                    let order = find(tracks, |track| track["property"] == "zIndex");
                    let order = num(&order["keyframes"][0]["value"]["value"]);
                    let mut frames = list(&tracks[0]["keyframes"]).iter();
                    let is_hidden = tracks[0]["property"] == "opacity"
                        && frames.all(|frame| frame["value"]["value"].as_f64() == Some(0.));
                    let name = format!("{index} {phase} {side} {role}");
                    if !is_hidden {
                        parts.push((order, part, animation, name));
                    }
                }
            }
            parts.sort_by(|one, other| one.0.total_cmp(&other.0));
            for (step, seen) in list(&scene[phase]).iter().enumerate() {
                assert_eq!(parts.len(), list(seen).len(), "{index} {phase}");
                let time = if step == 10 {
                    499.
                } else {
                    step as f64 * STEP_MS
                };
                for (at, (_, part, animation, name)) in parts.iter().enumerate() {
                    let name = format!("{name} at {time}");
                    let rtl = scene["direction"] == "rtl";
                    same(part, animation, &seen[at], time, rtl, &name);
                }
            }
        }
    }
}

#[test]
fn a_bar_that_stays_with_its_screen_one_without_a_background_and_one() {
    let made14 = scenes();
    same!(
        convert(
            &made14[0],
            "below",
            "middle",
            json!({"arguments": {"transitionBetweenRoutes": false}})
        )["animations"],
        []
    );
    let bars = bars_of(&made14[0]);
    same!(
        convert(
            &made14[0],
            "below",
            "background",
            json!({"bars": with(bars.clone(), json!({"below": with(bars["below"].clone(), json!({"background": false}))}))})
        )["animations"],
        []
    );
    says(
        &convert(&made14[0], "below", "middle", json!({"bars": undef()}))["unresolved"][0]["reason"],
        &["two navigation bars"],
    );
}

#[test]
fn the_bar_below_takes_the_border_of_the_bar_above_while_they_fly() {
    let bars = bars_of(&scenes()[0]);
    let made15 = convert(
        &scenes()[0],
        "below",
        "background",
        json!({"bars": with(bars.clone(), json!({"above": with(bars["above"].clone(), json!({"border": "#0000004d"}))}))}),
    );
    let border = find(&made15["animations"][0]["tracks"], |row16| {
        row16["property"] == "borderBottomColor"
    });
    same!(
        each_of(&border["keyframes"], |row17| row17["value"]["value"]
            .clone()),
        ["#0000004d", "#0000004d"]
    );
}
