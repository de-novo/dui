//! Screens that grow out of an element, against the frames that UIKit and SwiftUI show:
//! scripts/platforms/uikit-motion.mjs records them in fixtures/native-motion/uikit-zooms.json.
use super::*;

fn gaps() -> &'static V {
    &read("rules/input/motion.v1.json")["gaps"]
}
fn rows() -> &'static V {
    &read("fixtures/native-motion/uikit-zooms.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn convert(facts: impl Js) -> V {
    let facts = json!(facts);
    convert_motion(
        each_of(&facts, |fact| with(json!({"from": from()}), fact.clone())),
        json!({"target": "card"}),
    )
}
fn zoom(facts: impl Js, name: impl Js) -> V {
    let facts = json!(facts);
    let name = preset(name, "a screen from a wide element, comes");
    convert(json!([with(
        with(
            json!({"platform": "iOS"}),
            find(&rows(), |row| equal(&row["name"], &name))["facts"][0].clone()
        ),
        facts.clone()
    )]))
}
const FRAME: f64 = 1000. / 60.;
/// In points, and as a share of an opacity.
const NEAR: f64 = 0.25;
const TONE: f64 = 0.006;
/// What the tracks of the nodes have at one time, by the node and the property.
type Look = BTreeMap<(String, String), V>;

/// What the tracks of these nodes have at each time. A later track goes before an earlier one.
fn values_at(animations: &V, nodes: &[&str], times: &[f64]) -> Vec<Look> {
    let own = list(animations).iter();
    let own = own.filter(|one| nodes.iter().any(|node| one["target"] == *node));
    let tracks: Vec<_> = own
        .flat_map(|one| list(&one["tracks"]).iter().map(move |track| (one, track)))
        .collect();
    let held: Vec<_> = tracks
        .iter()
        .flat_map(|(one, track)| [*track, &one["timing"]])
        .collect();
    let refs = |time: f64| {
        (0..tracks.len()).map(move |at| {
            let [track, timing] = [2 * at, 2 * at + 1].map(|at| format!("held{at}"));
            json!([{"$ref": track}, {"$ref": timing}, time])
        })
    };
    let calls = times.iter().flat_map(|time| refs(*time));
    let found = replayed("play-motion.between", &held, calls);
    let looks = found.chunks(tracks.len()).map(|row| {
        let named = tracks.iter().zip(row).map(|((one, track), value)| {
            let name = (say(&one["target"]), say(&track["property"]));
            (name, value.clone())
        });
        named.collect()
    });
    looks.collect()
}
fn value_of<'a>(look: &'a Look, node: &str, property: &str) -> Option<&'a V> {
    look.get(&(node.into(), property.into()))
}
fn numeric(at: Option<&V>, read: impl Fn(&V) -> f64) -> f64 {
    let at = at.expect("a track");
    let [one, other] = [0, 1].map(|end| read(&at[end]["value"]));
    one + (other - one) * num(&at[2])
}
struct Content {
    content: [f64; 3],
    box_: [f64; 5],
    opacity: f64,
}
/// Where the content of a node is and where it is cut, as UIKit counts them.
fn content_at(look: &Look, node: &str, area: &V) -> Content {
    let [width, height] = ["width", "height"].map(|side| num(&area[side]));
    let transform = value_of(look, node, "transform");
    let scale = numeric(transform, |v| num(&v["operations"][0]["scale"]["x"]));
    let [x, y] = ["x", "y"].map(|axis| {
        numeric(transform, |v| {
            num(&v["operations"][1]["translate"][axis]["value"])
        })
    });
    let corner = [
        x + width * (1. - scale) / 2.,
        y + height * (1. - scale) / 2.,
    ];
    let clip = value_of(look, node, "clipShape");
    let cut =
        |read: fn(&V) -> f64| numeric(clip, |v| read(&v["clips"][0]["shape"]["xywh"])) * scale;
    Content {
        content: [corner[0], corner[1], width * scale],
        box_: [
            corner[0] + cut(|rect| num(&rect["x"]["value"])),
            corner[1] + cut(|rect| num(&rect["y"]["value"])),
            cut(|rect| num(&rect["width"]["value"])),
            cut(|rect| num(&rect["height"]["value"])),
            cut(|rect| {
                rect["round"]["topLeft"]["x"]["value"]
                    .as_f64()
                    .unwrap_or(0.)
            }),
        ],
        opacity: match value_of(look, node, "opacity") {
            Some(at) => numeric(Some(at), |v| num(&v["value"])),
            None => 1.,
        },
    }
}
fn channels(value: &V) -> [f64; 4] {
    let digits = format!("{:f<8}", &word(&value["value"])[1..]);
    [0, 2, 4, 6].map(|at| {
        let channel = u8::from_str_radix(&digits[at..at + 2], 16).expect("a color");
        f64::from(channel) / 255.
    })
}
fn color_at(look: &Look, node: &str) -> [f64; 4] {
    let background = value_of(look, node, "background");
    [0, 1, 2, 3].map(|index| numeric(background, |v| channels(v)[index]))
}
fn box_at(look: &Look, node: &str) -> [f64; 5] {
    let sides = ["left", "top", "width", "height", "borderRadius"];
    sides.map(|side| numeric(value_of(look, node, side), |v| num(&v["value"])))
}
fn off(one: &[f64], other: &V) -> f64 {
    let gaps = one.iter().enumerate();
    let gaps = gaps.map(|(index, value)| (value - num(&other[index])).abs());
    gaps.fold(0., f64::max)
}
const GROUND: &str = "card/zoom-ground";
const SHADE: &str = "card/zoom-shade";
fn element_of(phase: &V) -> &'static str {
    if phase == "enter" {
        "card/zoom-element-before"
    } else {
        "card/zoom-element-after"
    }
}
/// What misses UIKit's frame at a time, for the places and the tones of the picture.
fn missed(look: &Look, phase: &V, fact: &V, frame: &V) -> [f64; 2] {
    let screen = content_at(look, "card", &fact["size"]);
    let element = content_at(look, element_of(phase), &fact["source"]);
    let [under, over] = if phase == "enter" {
        [element, screen]
    } else {
        [screen, element]
    };
    let places = [
        off(&under.box_, &frame["box"]),
        off(&over.box_, &frame["box"]),
        off(&box_at(look, GROUND), &frame["box"]),
        off(&under.content, &frame["under"]),
        off(&over.content, &frame["over"]),
    ];
    let shade = color_at(look, SHADE)[3] - num(&frame["shade"][3]);
    let tones = [
        (under.opacity - num(&frame["under"][3])).abs(),
        (over.opacity - num(&frame["over"][3])).abs(),
        off(&color_at(look, GROUND), &frame["ground"]),
        // UIKit ends the fade of the shade when 1/255 is left.
        shade.abs() - 0.006,
    ];
    let most = |all: &[f64]| all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    [most(&places), most(&tones)]
}
/// The time with the smallest miss, the first of them if there are several.
fn best_of(times: &[f64], misses: impl Iterator<Item = f64>) -> f64 {
    let both = times.iter().zip(misses);
    let best = both.min_by(|(_, one), (_, other)| one.total_cmp(other));
    *best.expect("a time").0
}
/// The animations of the phase that a row saw.
fn of_phase(row: &V) -> V {
    let platform = json!({"platform": row["platform"]});
    let facts = each_of(&row["facts"], |fact| with(platform.clone(), fact.clone()));
    let made = convert(facts);
    if !truthy(&row["byPlace"]) {
        check(&made["unresolved"], &json!([]), word(&row["name"]));
    }
    keep(&made["animations"], |one| {
        equal(&one["trigger"]["phase"], &row["phase"])
    })
}

#[test]
fn the_effect_over_the_screen_below_goes_as_far_as_the_box() {
    const EFFECT: &str = "card/zoom-effect";
    for row in list(&keep(rows(), |row| truthy(&row["byPlace"]))) {
        let animations = of_phase(row);
        let effect = &row["facts"][0]["transition"]["arguments"]["dimmingVisualEffect"];
        let style = word(&effect["arguments"]["style"]);
        let color = match style.rsplit('.').next() {
            Some("light") => 77. / 255.,
            Some("dark") => 186. / 255.,
            other => unreachable!("an effect of style {other:?}"),
        };
        let times: Vec<_> = (0..6000).map(|index| f64::from(index) / 10.).collect();
        let boxes = values_at(&animations, &[GROUND], &times);
        let boxes: Vec<_> = boxes.iter().map(|look| box_at(look, GROUND)).collect();
        // These frames are found by where the box is, and not by their time.
        for at in list(&row["at"]) {
            let frame = &at[1];
            let misses = boxes.iter().map(|one| off(one, &frame["box"]));
            let time = best_of(&times, misses);
            let look = &values_at(&animations, &[EFFECT], &[time])[0];
            let blurred = value_of(look, EFFECT, "backdropBlur");
            let blur = numeric(blurred, |v| num(&v["operations"][0]["radius"]["value"]));
            let saturation = numeric(blurred, |v| num(&v["operations"][1]["amount"]));
            let alpha = color_at(look, EFFECT)[3];
            let seen = [0, 1, 2].map(|index| num(&frame["effect"][index]));
            let expected = json!([seen[0] / 30., seen[1] - 1., seen[2] * color]);
            assert!(
                off(&[blur / 30., saturation - 1., alpha], &expected) < TONE,
                "{}: {blur} {saturation} {}, not {seen:?}",
                say(&row["name"]),
                alpha / color
            );
        }
    }
}

#[test]
fn the_screens_and_elements_are_where_the_platform_shows_them() {
    for row in list(&keep(rows(), |row| !truthy(&row["byPlace"]))) {
        let (name, phase, fact) = (word(&row["name"]), &row["phase"], &row["facts"][0]);
        let animations = of_phase(row);
        let nodes = ["card", element_of(phase), GROUND, SHADE];
        // The first frame is a part of a frame after the start; which one, the place itself says.
        let starts: Vec<_> = (0..1000)
            .map(|index| f64::from(index) / 500. * FRAME)
            .collect();
        let looks = values_at(&animations, &nodes, &starts);
        let first = &row["at"][0][1];
        let misses = looks.iter().map(|look| missed(look, phase, fact, first)[0]);
        let start = best_of(&starts, misses);
        let frames = &list(&row["at"])[1..];
        let times: Vec<_> = frames.iter().map(|frame| start + num(&frame[0])).collect();
        let looks = values_at(&animations, &nodes, &times);
        for (frame, look) in frames.iter().zip(&looks) {
            let [places, tones] = missed(look, phase, fact, &frame[1]);
            assert!(
                places < NEAR,
                "{name} at {}: {places} points away",
                frame[0]
            );
            assert!(tones < TONE, "{name} at {}: a tone {tones} away", frame[0]);
        }
    }
}

#[test]
fn the_nodes_that_uikit_adds_lie_around_the_screen_and_copy_the() {
    let made34 = zoom(json!({}), undef());
    same!(
        each_of(&made34["parts"], |row35| json!([
            row35["id"],
            row35["place"],
            row35["copyOf"]
        ])),
        [
            ["card/zoom-shade", "before", undef()],
            ["card/zoom-ground", "before", undef()],
            ["card/zoom-element-before", "before", "element"],
            ["card/zoom-element-after", "after", "element"]
        ]
    );
}

#[test]
fn the_element_itself_is_hidden_while_its_copy_moves() {
    let made36 = zoom(
        json!({"transition": {"type": "UIViewController.Transition.zoom.source"}}),
        undef(),
    )["animations"]
        .clone();
    same!(
        cat(&[
            json!([made36[0]["tracks"][0]["property"]]),
            each_of(&made36[0]["tracks"][0]["keyframes"], |row37| row37["value"]
                ["value"]
                .clone())
        ]),
        ["opacity", 0, 0]
    );
}

#[test]
fn a_zoom_without_its_element_or_its_size_or_with_an_effect_over_the() {
    fn reason(facts: impl Js) -> V {
        zoom(&facts, undef())["unresolved"][0]["reason"].clone()
    }
    same!(
        reason(json!({"source": undef()})),
        "The element that the screen grows from is not known"
    );
    same!(
        reason(json!({"size": undef()})),
        "The size of the element is not known"
    );
    fn over(style: impl Js) -> V {
        json!({"type": "UIViewController.Transition.zoom", "arguments": {"dimmingVisualEffect": {"type": "UIBlurEffect", "arguments": {"style": style}}}})
    }
    assert!(
        word(&reason(
            json!({"transition": over("UIBlurEffect.Style.systemMaterial")})
        ))
        .starts_with(word(&gaps()["dimmingMaterial"]))
    );
    says(
        &reason(json!({"transition": over("UIBlurEffect.Style.regular")})),
        &["colorScheme"],
    );
}
