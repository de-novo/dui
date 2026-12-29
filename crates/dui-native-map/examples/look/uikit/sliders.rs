//! The slider: its track and thumb, the ticks under it, and what stands at its ends.
use super::*;

/// Under the thumb, one point down and as soft as ten: met in light, in dark and in an inactive
/// window to two steps of 255.
const THUMB_SHADOW: &str = "0px 1px 10px 0px #00000024";
/// The most that a slider takes of the height of a row, which is as high as one with a text.
const IN_ROW: i32 = 20;

/// The runs of a row of pixels: where each starts and how long it is.
fn runs(f: &Facts, id: &str, name: &str) -> Read<Vec<[f64; 2]>> {
    let number = |run: &F, at: usize| {
        run.nth(at)?
            .number()
            .ok_or_else(|| format!("{id} has no run in {name}"))
    };
    f.probe(id, name)?
        .items()
        .iter()
        .map(|run| Ok([number(run, 0)?, number(run, 1)?]))
        .collect()
}
fn run_at(f: &Facts, id: &str, at: usize) -> Read<f64> {
    runs(f, id, "bar")?
        .get(at)
        .map(|run| run[0])
        .ok_or_else(|| format!("{id} has no bar[{at}]"))
}

/// The space from what stands at the start to the track: of a picture, as UIKit gives it, and
/// of a text, as SwiftUI does.
fn spaces(f: &Facts) -> Read<[f64; 2]> {
    let first = f.parts("slider.images")?.at("pictures").nth(1)?.rect()?;
    let word = f.place("slider.labels", "words.minimum")?;
    Ok([
        round(run_at(f, "slider.images", 1)? - first.x - first.width),
        nearest(run_at(f, "slider.labels", 2)? - word.right() - word.x),
    ])
}

/// The part of the track between the thumb and the value from which it counts, when the
/// application gives one, or the start.
fn fills(bar: &F, half: f64, background: &str) -> [F; 3] {
    // `right` counts from the end of the thumb's space, half a thumb before the end of the track.
    let at = |name: &str, plus: f64| obj! { _: share(name), plus: plus };
    let part = |name: &str, only: &[&str], place: F| {
        obj! { name: name, only: only.to_vec(), style: obj! { _: bar, _: place, background: background } }
    };
    [
        part(
            "fill",
            &["!has:neutral"],
            obj! { left: 0, width: at("value", half) },
        ),
        part(
            "fill-after",
            &["has:neutral", "above:neutral"],
            obj! { left: at("neutral", half), right: at("rest", -half) },
        ),
        part(
            "fill-before",
            &["has:neutral", "!above:neutral"],
            obj! { left: at("value", half), right: at("neutral-rest", -half) },
        ),
    ]
}

/// The marks under the track: those with places of their own, and a number of them at equal
/// steps. A place counts along the way of the thumb.
fn ticks(f: &Facts, thumb: f64) -> Read<[F; 2]> {
    let id = "slider.ticks";
    let runs = runs(f, id, "ticks")?;
    let tick = f.place(id, "tick")?;
    let width = f.frame(id)?.width;
    let (Some(first), Some(last)) = (runs.first(), runs.last()) else {
        return Err(format!("{id} has no ticks"));
    };
    let row = |place: F| obj! { position: "absolute", top: tick.y, height: tick.height, _: place };
    let dot = obj! { _: size_of(tick), borderRadius: tick.height / 2., background: f.color_of("sliderTick", id, "tick")? };
    let own = obj! {
        name: "tick",
        repeat: "each:mark-after",
        style: obj! { position: "absolute", left: obj! { _: share("each"), plus: first[0] }, _: dot },
    };
    let space = obj! {
        name: "space",
        repeat: "tickMarks",
        style: obj! { alignItems: "center", grow: 1, shrink: 1, flexBasis: 0 },
        when: [rule(["last"], obj! { grow: 0, flexBasis: tick.width })],
        parts: [obj! { name: "tick", style: dot }],
    };
    Ok([
        obj! { name: "tick-places", only: ["has:mark-after-1"], style: row(obj! { left: 0, right: thumb }), parts: [own] },
        obj! {
            name: "ticks",
            only: ["has:tickMarks"],
            style: row(obj! { left: first[0], right: round(width - last[0] - last[1]) }),
            parts: [space],
        },
    ])
}

/// The track UIKit's `trackRect` gives, filled up to the thumb, and the thumb at `thumbRect`,
/// which moves over the width less its own.
fn rail(f: &Facts, height: f64) -> Read<F> {
    let parts = f.parts("slider")?;
    let (track, thumb) = (parts.at("trackRect").rect()?, parts.at("thumbRect").rect()?);
    // A tenth of white or black: over the black window of an iPhone it is #1a1a1a, and #353535 over
    // the #1e1e1e of a Mac.
    f.add_pair(
        "sliderTrack",
        &["#0000001a".into(), "#ffffff1a".into()],
        "measured",
    )?;
    let bar = obj! { position: "absolute", top: track.y, height: track.height, borderRadius: track.height / 2. };
    let knob = obj! {
        position: "absolute", left: share("value"), top: thumb.y, _: size_of(thumb), borderRadius: thumb.height / 2., boxShadow: THUMB_SHADOW,
        background: chosen("controlThumbColor", f.color_of("sliderThumb", "slider", "thumb")?),
    };
    let space = obj! {
        name: "space",
        style: obj! { position: "absolute", left: 0, right: thumb.width, top: 0, height: height },
        parts: arr![
            Each(fills(&bar, thumb.width / 2., &f.color_of("sliderFill", "slider", "filled")?)),
            obj! { name: "thumb", style: knob },
        ],
    };
    Ok(obj! {
        name: "rail",
        only: slider_pictures::PLAIN,
        style: obj! { position: "relative", height: height, grow: 1, shrink: 1, minWidth: 0 },
        parts: arr![
            Each(ticks(f, thumb.width)?),
            obj! { name: "track", style: obj! { _: bar, left: 0, right: 0, background: chosen("controlTrackColor", "$sliderTrack") } },
            space,
        ],
    })
}

pub(super) fn slider(f: &Facts) -> Read<F> {
    let height = f.frame("slider")?.height;
    let [picture, word] = spaces(f)?;
    let filled = |id: &str| f.seen(id, "filled", "light")?.s("color");
    let dimmed = opacity(
        filled("slider")?,
        filled("slider-disabled")?,
        &f.window()?[0],
    );
    let icon = tinted(f, "sliderIcon", "slider.images", "icon")?;
    let image = |slot: &str, side: &str| obj! { name: slot, style: obj! { [side]: picture, color: &icon }, slot: slot };
    let words = |slot: &str, side: &str| line(slot, obj! { [side]: word, color: "$label" });
    let root = obj! {
        name: "root",
        source: "measured",
        style: obj! { alignItems: "center", width: "fill", height: height },
        when: [
            rule(["disabled"], obj! { opacity: dimmed }),
            // In a row of a list the thumb reaches into the space around the content of the row.
            rule(["has:inRow"], obj! { height: IN_ROW }),
        ],
        parts: [
            image("minimum-image", "marginEnd"),
            words("minimum-label", "marginEnd"),
            rail(f, height)?,
            slider_pictures::own_rail(f, height)?,
            words("maximum-label", "marginStart"),
            image("maximum-image", "marginStart"),
        ],
    };
    Ok(obj! {
        source: "slider",
        defaults: obj! { value: 0 },
        open: arr![
            Each(slider_pictures::open()),
            obj! { if: ["slot:minimum-label|maximum-label", "inactive"], what: "SwiftUI keeps the fill of its slider colored in an inactive window; the gray of UIKit's is drawn" },
        ],
        root: root,
    })
}
