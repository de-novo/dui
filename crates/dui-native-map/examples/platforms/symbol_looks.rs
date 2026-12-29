//! What the animations of a symbol give it at a time, next to what a host saw of it.
use super::*;
use crate::played::{difference, mix, symbol_time};
use std::collections::BTreeMap;

/// How far each value may be off: the picture has 8 bits and pixels, and slow effects are drawn
/// only every third frame, or every sixth at half the speed.
const NEAR: [(&str, f64); 5] = [
    ("scale", 0.005),
    ("opacity", 0.075),
    ("degrees", 0.8),
    ("x", 0.045),
    ("y", 0.045),
];
/// The layers of a symbol scale around one middle, so that they come into each other's columns.
const NEAR_LAYERS: [(&str, f64); 2] = [("scale", 0.016), ("opacity", 0.12)];
/// A view of SwiftUI goes by the time of the machine, which passes while it is drawn.
const NEAR_VIEWS: [(&str, f64); 2] = [("scale", 0.03), ("opacity", 0.12)];

/// When an effect may have begun: between `first` and `last` of its own frames after the first
/// picture. A picture may be of a turn of the display link up to `behind` frames ago.
pub(super) struct Began {
    pub first: f64,
    pub last: f64,
    pub behind: f64,
}
impl Began {
    pub(super) fn of(row: &V) -> Self {
        let speed = row["facts"][0]["options"]["speed"].as_f64().unwrap_or(1.);
        let last = 5. / speed.min(1.);
        Self {
            first: 0.,
            last,
            behind: 0.,
        }
    }
}

fn quarters(first: f64, last: f64) -> Vec<f64> {
    let count = ((last - first) * 4.).floor() as u32;
    (0..=count)
        .map(|index| first + f64::from(index) / 4.)
        .collect()
}
fn fewest(lists: impl Iterator<Item = Vec<String>>) -> Vec<String> {
    lists.min_by_key(Vec::len).expect("a time")
}

type Values = BTreeMap<&'static str, f64>;
/// What a track gives between two of its keyframes.
fn put(found: &mut Values, track: &V, [from, to]: [&V; 2], share: f64) {
    let [from, to] = [from, to].map(|frame| &frame["value"]);
    if track["property"] == "opacity" {
        let ends = [from, to].map(|value| num(&value["value"]));
        found.insert("opacity", mix(ends[0], ends[1], share));
        return;
    }
    let [from, to] = [from, to].map(|value| {
        let operation = value["operations"][0].as_object();
        operation
            .and_then(|fields| fields.iter().next())
            .expect("an operation")
    });
    let between = |read: &dyn Fn(&V) -> f64| mix(read(from.1), read(to.1), share);
    match from.0.as_str() {
        "scale" => {
            found.insert("scale", between(&|to| num(&to["x"])));
        }
        "rotate" => {
            found.insert("degrees", between(&|to| num(&to["degrees"])));
        }
        "translate" => {
            for axis in ["x", "y"] {
                found.insert(axis, between(&|to| num(&to[axis]["value"])));
            }
        }
        _ => {}
    }
}

/// What the animations give each node at these times, in turn.
fn given(animations: &V, times: &[f64]) -> Vec<BTreeMap<String, Values>> {
    let runs: Vec<_> = list(animations)
        .iter()
        .map(|one| json!({"durationMs": one["timing"]["durationMs"]}))
        .collect();
    let mut owners = Vec::new();
    let mut calls = Vec::new();
    for (at, time) in times.iter().enumerate() {
        for (animation, run) in list(animations).iter().zip(&runs) {
            let Some(inside) = symbol_time(&animation["timing"], *time) else {
                continue;
            };
            for track in list(&animation["tracks"]) {
                owners.push((at, word(&animation["target"])));
                calls.push((track, run, inside));
            }
        }
    }
    let mut found = vec![BTreeMap::new(); times.len()];
    let shown = crate::played::between(&calls);
    for (((at, target), call), (from, to, share)) in owners.into_iter().zip(calls).zip(shown) {
        let values = found[at].entry(target.to_owned()).or_default();
        put(values, call.0, [&from, &to], share);
    }
    found
}

/// What is off when the effect began at the best of the times that it may have.
pub(super) fn symbol_differences(
    row: &V,
    animations: &V,
    began: &Began,
    near: Option<&[(&str, f64)]>,
) -> Vec<String> {
    let fact = &row["facts"][0];
    let layers = &fact["layers"];
    let near = near.unwrap_or(if truthy(&fact["runs"]) {
        &NEAR_VIEWS
    } else if truthy(layers) {
        &NEAR_LAYERS
    } else {
        &NEAR
    });
    let single = json!(["symbol"]);
    let nodes = list(or(layers, &single));
    // The delays are all quarters of a frame, so most times come up more than once.
    let quarter = |frame: f64| (frame * 4.).round() as i64;
    let lates = quarters(began.first, began.last);
    let agos = quarters(0., began.behind);
    let mut places = BTreeMap::new();
    for seen in list(&row["at"]) {
        for (late, ago) in lates
            .iter()
            .flat_map(|late| agos.iter().map(move |ago| (late, ago)))
        {
            let frame = num(&seen[0]) - late - ago;
            places.insert(quarter(frame), frame);
        }
    }
    let times: Vec<_> = places.values().map(|frame| frame * 1000. / 60.).collect();
    let shown = given(animations, &times);
    let shown: BTreeMap<_, _> = places.into_keys().zip(shown).collect();
    let off_at = |frame: f64, parts: &V| {
        let values = &shown[&quarter(frame)];
        let mut off = Vec::new();
        for (index, node) in nodes.iter().enumerate() {
            let (node, seen) = (word(node), &parts[index]);
            let values = values.get(node);
            for (name, near) in near {
                // The shape of a part that is hardly there cannot be read.
                if *name != "opacity" && num(&seen["opacity"]) <= 0.2 {
                    continue;
                }
                let still = f64::from(["scale", "opacity"].contains(name));
                let value = values.and_then(|values| values.get(name).copied());
                let value = value.unwrap_or(still);
                let apart = difference(value, num(&seen[name]), *name == "degrees");
                if apart > *near {
                    off.push(format!("{node}: {name} {value}, not {}", seen[name]));
                }
            }
        }
        off
    };
    fewest(lates.iter().map(|late| {
        let pictures = list(&row["at"]).iter().flat_map(|seen| {
            let frame = num(&seen[0]);
            let off = fewest(agos.iter().map(|ago| off_at(frame - late - ago, &seen[1])));
            off.into_iter()
                .map(move |text| format!("{text} (frame {frame})"))
        });
        pictures.collect()
    }))
}

#[test]
fn a_value_that_the_animations_do_not_give_is_named_with_its_frame() {
    let scale = |x: f64| json!({"offset": x - 1., "value": {"operations": [{"scale": {"x": x}}]}});
    let animations = json!([{
        "target": "symbol",
        "timing": {"durationMs": 1000, "fill": "both"},
        "tracks": [{"property": "transform", "keyframes": [scale(1.), scale(2.)]}]
    }]);
    let part = |scale: f64| json!([{"scale": scale, "opacity": 1, "degrees": 180, "x": 0, "y": 0}]);
    let row = |scale: f64| json!({"facts": [{}], "at": [[0, part(1.)], [30, part(scale)], [60, part(2.)]]});
    let began = Began {
        first: 0.,
        last: 0.,
        behind: 0.,
    };
    let off = |scale: f64| symbol_differences(&row(scale), &animations, &began, None);
    assert_eq!(off(1.5), [""; 0]);
    assert_eq!(off(1.6), ["symbol: scale 1.5, not 1.6 (frame 30)"]);
}
