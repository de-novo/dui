//! A slider with pictures of the application: its thumb, and the track before and after it; and the
//! slider without a thumb. UIKit stretches a picture of the track to its place and keeps its height.
use super::*;

const TRACKS: &str = "slot:start-track|end-track";
/// The slider as UIKit draws it by itself.
pub(super) const PLAIN: [&str; 2] = ["!slot:start-track|end-track|thumb", "!has:no-thumb"];

fn at(name: &str) -> String {
    format!("slider.{name}")
}
fn middle(height: f64) -> F {
    obj! { top: "50%", marginTop: -height / 2., height: height }
}
/// A part of the track up to the value, or from there on. Where it ends lies under the thumb.
fn before(inset: f64) -> F {
    obj! { position: "absolute", left: inset, width: obj! { _: share("value"), plus: 0. - inset } }
}
fn after(inset: f64) -> F {
    obj! { position: "absolute", left: share("value"), right: inset }
}

/// The round thumb of a slider whose track has pictures: a circle in a square of its own, which
/// moves over the width less its own.
fn thumb(f: &Facts) -> Read<F> {
    let id = &at("start-picture");
    let place = f.parts(id)?.at("thumbRect").rect()?;
    let circle = f.place(id, "thumb")?;
    let size = circle.height;
    let round_part = obj! {
        position: "absolute", left: round((place.width - size) / 2.), top: round(circle.y - place.y), width: size, height: size,
        borderRadius: size / 2., background: chosen("controlThumbColor", "$sliderThumb"),
    };
    let left = obj! { _: share("value"), plus: obj! { times: "value", by: -place.width } };
    Ok(obj! {
        name: "round-thumb",
        only: [TRACKS, "!slot:thumb"],
        style: obj! { position: "absolute", left: left, width: place.width, _: middle(place.height) },
        parts: [obj! { name: "circle", style: round_part }],
    })
}

pub(super) fn own_rail(f: &Facts, height: f64) -> Read<F> {
    let track = |name: &str| f.parts(&at(name))?.at("trackRect").rect();
    let (legacy, usual, bare) = (
        track("start-picture")?,
        track("thumb-picture")?,
        track("thumbless")?.height,
    );
    apart_of(f, "sliderEndTrack", &at("start-picture"), "empty")?;
    let inset = legacy.x;
    let picture = |name: &str, place: F| {
        let style = obj! { _: place, top: 0, bottom: 0, alignItems: "center" };
        obj! { name: name, only: [format!("slot:{name}")], slot: name, style: style }
    };
    // The track that UIKit draws itself where the application gives no picture. It is thinner
    // beside a picture, and as long as the slider without one.
    let drawn = |name: &str,
                 slot: &str,
                 place: fn(f64) -> F,
                 background: F,
                 corners: fn(f64) -> [f64; 4]| {
        let ends = |height: f64| obj! { borderRadius: corners(height / 2.) };
        obj! {
            name: name,
            only: [format!("!slot:{slot}")],
            style: obj! { _: place(0.), _: middle(usual.height), background: background, _: ends(usual.height) },
            when: [
                rule([TRACKS], obj! { _: place(inset), _: middle(legacy.height), _: ends(legacy.height) }),
                rule(["has:no-thumb"], obj! { _: middle(bare), _: ends(bare) }),
            ],
        }
    };
    // The picture of the thumb moves over the width less its own, which only the layout knows.
    let across = obj! { value: obj! { times: "value", by: -100 }, unit: "percent" };
    let turn = obj! { kind: "transforms", operations: [obj! { translate: obj! { x: across, y: fills::dp(0.) } }] };
    let own = obj! { position: "absolute", left: share("value"), top: 0, bottom: 0, alignItems: "center", transform: turn };
    let done =
        obj! { _: before(0.), _: middle(bare), borderRadius: bare / 2., background: "$sliderFill" };
    Ok(obj! {
        name: "own-rail",
        only: ["slot:start-track|end-track|thumb or has:no-thumb"],
        style: obj! { position: "relative", height: height, grow: 1, shrink: 1, minWidth: 0 },
        parts: [
            drawn("own-empty", "end-track", after, chosen("controlTrackColor", "$sliderTrack"), |radius| [0., radius, radius, 0.]),
            drawn("own-fill", "start-track", before, text("$sliderFill"), |radius| [radius, 0., 0., radius]),
            obj! { name: "own-fill-end", only: ["has:no-thumb", "!slot:start-track"], style: done },
            picture("end-track", after(inset)),
            picture("start-track", before(inset)),
            thumb(f)?,
            obj! { name: "own-thumb", only: ["slot:thumb"], slot: "thumb", style: own },
        ],
    })
}

pub(super) fn open() -> [F; 2] {
    [
        obj! { if: ["slot:start-track", "slot:end-track"], what: "The height of a slider whose track is all pictures: UIKit makes it as high as the thumb" },
        obj! { if: ["has:no-thumb", TRACKS], what: "Pictures of the track of a slider without a thumb, which the UIKit host has not measured" },
    ]
}
