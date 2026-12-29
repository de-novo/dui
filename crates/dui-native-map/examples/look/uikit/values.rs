//! Controls that show a value: the switch and the progress view. Their sizes are UIKit's answers;
//! their colors and the knob come from the host's pictures. A knob is a capsule: its corner is half
//! its height.
use super::*;

/// How far the switch at the end of a row of a list reaches over the content of the row.
const SWITCH_OVER_ROW: i32 = 2;

/// A switch: a capsule track with a capsule knob at the start, or at the end when it is on.
/// A disabled switch is the same switch at the opacity its pictures show.
pub(super) fn toggle(f: &Facts) -> Read<F> {
    let Rect { width, height, .. } = f.frame("switch")?;
    let (off, on) = (
        f.place("switch", "knob")?,
        f.place("switch-checked", "knob")?,
    );
    let track_of = |id: &str| f.seen(id, "track", "light")?.s("color");
    let dimmed = opacity(
        track_of("switch")?,
        track_of("switch-disabled")?,
        &f.window()?[0],
    );
    let in_row =
        obj! { marginEnd: -SWITCH_OVER_ROW, _: builders::panels::layout::overlap(f, 2, height)? };
    let track = obj! {
        position: "absolute", left: 0, top: 0, width: width, height: height, borderRadius: height / 2.,
        background: f.color_of("switchTrack", "switch", "track")?,
    };
    let knob = obj! {
        position: "absolute", left: off.x, top: off.y, _: size_of(off), borderRadius: off.height / 2.,
        background: f.color_of("switchKnob", "switch", "knob")?,
    };
    let track_on = obj! { background: f.color_of("switchTrackOn", "switch-checked", "track")? };
    let shape = obj! {
        name: "box",
        style: obj! { width: width, height: height },
        when: [rule(["disabled"], obj! { opacity: dimmed }), rule(["has:inRow"], in_row)],
        parts: [
            obj! { name: "track", style: track, when: [rule(["checked"], track_on)] },
            obj! { name: "knob", style: knob, when: [rule(["checked"], obj! { left: on.x })] },
        ],
    };
    let root = obj! {
        name: "root",
        source: "measured",
        style: obj! { alignItems: "center", color: "$label" },
        when: [rule(["slot:label|content"], obj! { width: "fill" })],
        parts: [line("label", obj! { grow: 1 }), line("content", obj! { grow: 1 }), shape],
    };
    Ok(obj! { source: "switch", open: [note("The knob's shadow")], root: root })
}

/// A progress view with pictures of the application, which UIKit stretches over the bar and over what
/// is done, and the style of a bar, which has no track and square ends.
struct Forms {
    track: F,
    fill: F,
    pictures: [F; 2],
}
fn forms(f: &Facts) -> Read<Forms> {
    let height = round(f.frame("progress-bar.bar")?.height);
    let picture = |slot: &str, style: F, only: Option<&str>| {
        obj! {
            name: format!("{slot}-picture"),
            only: arr![format!("slot:{slot}"), only],
            slot: slot,
            style: obj! { position: "absolute", left: 0, top: 0, bottom: 0, alignItems: "stretch", _: style },
        }
    };
    let bare = obj! { overflow: "visible", borderRadius: 0 };
    Ok(Forms {
        track: arr![
            rule(["slot:track|progress"], bare.clone()),
            rule(["slot:track"], obj! { background: "#00000000" }),
            rule(
                ["variant:bar"],
                obj! { _: bare, height: height, background: "#00000000" }
            ),
        ],
        fill: arr![rule(
            ["variant:bar"],
            obj! { height: height, borderRadius: 0 }
        )],
        pictures: [
            picture("track", obj! { right: 0 }, None),
            picture(
                "progress",
                obj! { width: share("value") },
                Some("has:value"),
            ),
        ],
    })
}
/// The tint of an application that an inactive window does not change.
fn steady_tint(f: &Facts) -> Read<&'static str> {
    let system = f.system.as_ref().ok_or("no system colors")?;
    f.add(
        "steadyTint",
        obj! { _: system.tokens.at("tint"), source: "elementColors" },
    )?;
    Ok("$steadyTint")
}

/// A progress view: a capsule track filled up to the value. SwiftUI puts a label over it and
/// the value in words under it.
pub(super) fn progress(f: &Facts) -> Read<F> {
    let height = f.frame("progress-bar")?.height;
    let bar = obj! { height: height, borderRadius: height / 2. };
    let labelled = "progress-bar.value";
    let track = f.parts(labelled)?.at("pictures").nth(0)?.rect()?;
    let (label, value) = (
        f.probe(labelled, "words.label")?,
        f.probe(labelled, "words.value")?,
    );
    let word = |slot: &str, one: &F, style: F| {
        let font = obj! { fontSize: one.n("fontSize")?, fontWeight: weight_of(one), lineHeight: one.n("lineHeight")? };
        Ok::<_, String>(line(slot, obj! { _: font, _: style }))
    };
    let top = |one: &F| Ok::<_, String>(one.n("y")? - one.n("top")?);
    let forms = forms(f)?;
    let above = obj! {
        marginTop: round(top(&label)?), marginBottom: round(track.y - top(&label)? - label.n("lineHeight")?), color: "$label",
    };
    let below =
        obj! { marginTop: round(top(&value)? - track.y - track.height), color: "$secondaryLabel" };
    let ground = chosen(
        "controlTrackColor",
        f.color("progressTrack", "progress-bar", "track")?,
    );
    let fill = obj! {
        name: "fill",
        only: ["has:value", "!slot:progress"],
        style: obj! { position: "relative", _: bar, width: share("value"), background: steady_tint(f)? },
        when: forms.fill,
    };
    let root = obj! {
        name: "progress",
        source: "measured",
        style: obj! { direction: "column", width: "fill" },
        parts: [
            word("label", &label, above)?,
            obj! {
                name: "track",
                style: obj! { position: "relative", width: "fill", _: bar, shrink: 0, overflow: "hidden", background: ground },
                when: forms.track,
                parts: arr![Each(forms.pictures), fill],
            },
            word("value-label", &value, below)?,
        ],
    };
    Ok(
        obj! { source: "progress", open: [unmeasured("A progress view without a value", &["indeterminate"])], root: root },
    )
}
