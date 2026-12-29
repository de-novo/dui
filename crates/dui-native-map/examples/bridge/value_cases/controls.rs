//! UIKit tint inputs and SwiftUI control size and redaction.
use super::swift::{hosted, ink, modifier, stack, title};
use super::*;
fn button(size: Option<&str>) -> Js {
    let facts = size.map(|s| modifier("controlSize(_:)", text(s)));
    object([
        ("view", text("Button")),
        (
            "control",
            object([
                ("kind", text("button")),
                ("variant", text("bordered-accent")),
            ]),
        ),
        ("text", text("Button")),
        ("facts", list(facts.as_slice())),
    ])
}
fn colored(kind: &str, w: f64, h: f64, values: Js, key: &str, value: Js) -> Js {
    // Set the frame last so UIKit lays out the slider marks on resize.
    let facts = list(&[
        fact(&format!("UIKit.{kind}.{key}"), value),
        fact("UIKit.UIView.frame", rect([8., 8., w, h].map(numeric))),
    ]);
    let child = object([("view", text(kind)), ("values", values), ("facts", facts)]);
    let (w, h) = (w + 16., h + 16.);
    object([
        ("size", size(w, h)),
        ("tree", boolean(true)),
        (
            "root",
            view("UIView", [0., 0., w, h], &[], children(&[child])),
        ),
    ])
}
pub(super) fn cases(colors: Js) -> Js {
    let (red, blue) = (colors.field("RED"), colors.field("BLUE"));
    let slider = |key, value| colored("UISlider", 160., 34., wrap(numeric(0.4)), key, value);
    let out = object([
        ("control-slider-track", slider("maximumTrackTintColor", red)),
        ("control-slider-thumb", slider("thumbTintColor", red)),
        (
            "control-slider-ticks",
            slider(
                "TrackConfiguration.init(allowsTickValuesOnly:neutralValue:enabledRange:numberOfTicks:)",
                object([("numberOfTicks", wrap(numeric(5.)))]),
            ),
        ),
        (
            "control-slider-tick-places",
            slider(
                "TrackConfiguration.ticks",
                list(&[0.1, 0.35, 0.8].map(numeric)),
            ),
        ),
        (
            "control-switch-thumb",
            colored(
                "UISwitch",
                63.,
                28.,
                object([("isOn", boolean(true))]),
                "thumbTintColor",
                blue,
            ),
        ),
        (
            "control-progress-track",
            colored(
                "UIProgressView",
                160.,
                4.,
                object([("progress", numeric(0.4))]),
                "trackTintColor",
                red,
            ),
        ),
    ]);
    for size in ["mini", "small", "regular", "large", "extra-large"] {
        let name = if size == "extra-large" {
            "extraLarge"
        } else {
            size
        };
        store(
            out,
            &format!("control-size-{size}"),
            hosted(120., 60., button(Some(name))),
        )
    }
    let row = stack(
        &[modifier("controlSize(_:)", text("small"))],
        &[button(None), button(Some("large"))],
    );
    store(out, "control-size-around", hosted(200., 60., row));
    let lines = "Harbour\nBridge\nLantern";
    for (key, height, content, reason) in [
        ("line", 60., "Harbour", "placeholder"),
        ("lines", 112., lines, "placeholder"),
        ("unmarked", 112., lines, "privacy"),
        ("private", 112., "Harbour", "privacy"),
    ] {
        let mut facts = vec![
            modifier("font(_:)", title()),
            modifier("foregroundStyle(_:)", ink(blue)),
        ];
        if key == "private" {
            facts.push(modifier("privacySensitive(_:)", boolean(true)))
        }
        facts.push(modifier("redacted(reason:)", text(reason)));
        let case = hosted(
            160.,
            height,
            object([
                ("view", text("Text")),
                ("text", text(content)),
                ("facts", list(&facts)),
            ]),
        );
        if key != "unmarked" {
            store(
                case,
                "shows",
                text(&"\u{100bb7}".repeat(content.encode_utf16().count())),
            )
        }
        if key == "lines" {
            store(
                case,
                "gap",
                gap(text(
                    "The first of two lines of bars reaches the end of the room. dui makes both as wide as their glyphs and centers them.",
                )),
            )
        }
        store(out, &format!("redacted-{key}"), case)
    }
    out
}
