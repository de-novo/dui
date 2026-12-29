//! A scroller uses two measured widths per appearance. Horizontal slots
//! transpose the measured coordinates after validating the recorded frames.
use super::*;
const OVERLAY: &str = "variant:overlay";
const ACROSS: &str = "has:across";
const REGULAR: &str = "scrollbar.legacy-regular";
mod measurements;

struct Styles {
    base: F,
    when: Vec<F>,
}
fn both(f: &impl Measurements, of: impl Fn(&F, &F) -> Read<F>) -> Read<Styles> {
    let measure = |style: &str| {
        sized(|size| {
            let size = if matches!(size, "mini" | "small") {
                "small"
            } else {
                "regular"
            };
            let case = f.case(
                &format!("scrollbar.{style}-{size}"),
                &["geometry/frame", "parts/knobSlot"],
            )?;
            of(frame(&case), case.at("parts").at("knobSlot"))
        })
    };
    let legacy = measure("legacy")?;
    let overlay = measure("overlay")?;
    let mut when = legacy.entries;
    when.push(condition(&[OVERLAY], overlay.regular));
    for mut entry in overlay.entries {
        let mut tests = vec![text(OVERLAY)];
        tests.extend_from_slice(entry.at("if").items());
        entry.put("if", F::List(tests));
        when.push(entry);
    }
    Ok(Styles {
        base: legacy.regular,
        when,
    })
}

fn orient(style: &F, across: bool) -> F {
    if !across {
        return style.clone();
    }
    let mut out = F::object([]);
    for (key, v) in style.pairs() {
        let axis = match key.as_str() {
            "left" => "top",
            "top" => "left",
            "right" => "bottom",
            "bottom" => "right",
            "width" => "height",
            "height" => "width",
            "minHeight" => "minWidth",
            other => other,
        };
        out.put(
            axis,
            if axis == "direction" {
                text("row")
            } else {
                v.clone()
            },
        );
    }
    out
}
fn variants(styles: &Styles, across: bool, disabled: bool, part: &str) -> F {
    let mut out = Vec::new();
    for entry in &styles.when {
        if disabled && entry.at("if").items().contains(&text(OVERLAY)) {
            continue;
        }
        let mut item = entry.clone();
        item.put("style", orient(entry.at("style"), across));
        out.push(item);
    }
    for tone in ["Dark", "Light"] {
        out.push(condition(
            &[&format!("has:{}-knob", tone.to_ascii_lowercase())],
            F::object([("background", text(&format!("$scroll{part}{tone}")))]),
        ));
    }
    F::List(out)
}
fn room(name: &str, times: &str) -> F {
    let style = F::object([
        ("grow", F::object([("times", text(times))])),
        ("flexBasis", number(0.)),
    ]);
    F::object([("name", text(name)), ("style", style)])
}
fn slots(track: &Styles, thumb: &Styles, y: f64, least: f64, across: bool) -> [F; 2] {
    let axis = if across { ACROSS } else { "!has:across" };
    let place = overlay(
        F::object([
            ("position", text("absolute")),
            ("top", number(y)),
            ("bottom", number(y)),
            ("background", text("$scrollSlot")),
        ]),
        &track.base,
    );
    let mut active = place.clone();
    active.put("direction", text("column"));
    let height = F::object([("times", text("extent")), ("percent", number(100.))]);
    let handle = overlay(
        F::object([
            ("height", height),
            ("minHeight", number(least)),
            ("pixelSnapping", text("none")),
            ("shrink", number(0.)),
            ("background", text("$scrollKnob")),
        ]),
        &thumb.base,
    );
    let knob = F::object([
        ("name", text("knob")),
        ("source", text("measured")),
        ("style", orient(&handle, across)),
        ("when", variants(thumb, false, false, "Knob")),
    ]);
    let parts = list([room("above", "value"), knob, room("below", "rest")]);
    [
        F::object([
            ("name", text("slot")),
            ("source", text("measured")),
            ("only", words(&[axis, "!disabled"])),
            ("when", variants(track, across, false, "Slot")),
            ("style", orient(&active, across)),
            ("parts", parts),
        ]),
        F::object([
            ("name", text("slot")),
            ("source", text("measured")),
            ("only", words(&[axis, "disabled", "!variant:overlay"])),
            ("style", orient(&place, across)),
            ("when", variants(track, across, true, "Slot")),
        ]),
    ]
}
pub(in crate::builders::appkit) fn build(f: &impl Measurements) -> Read<F> {
    let (y, least) = measurements::check(f)?;
    let outer = both(f, |frame, _| {
        Ok(F::object([("width", number(value(frame, "width")?))]))
    })?;
    let track = both(f, |_, slot| {
        let width = value(slot, "width")?;
        Ok(F::object([
            ("left", number(value(slot, "x")?)),
            ("width", number(width)),
            ("borderRadius", number(width / 2.)),
        ]))
    })?;
    let thumb = both(f, |_, slot| {
        Ok(F::object([(
            "borderRadius",
            number(value(slot, "width")? / 2.),
        )]))
    })?;
    measurements::colors(f, f.appkit_window()?)?;
    let style = overlay(
        F::object([("position", text("relative")), ("height", text("fill"))]),
        &outer.base,
    );
    let base = overlay(F::object([("height", text("fill"))]), &outer.base);
    let mut when = outer.when.clone();
    when.push(condition(&[ACROSS], orient(&base, true)));
    for entry in outer.when {
        let mut tests = vec![text(ACROSS)];
        tests.extend_from_slice(entry.at("if").items());
        when.push(F::object([
            ("if", F::List(tests)),
            ("style", orient(entry.at("style"), true)),
        ]));
    }
    let parts = [false, true]
        .into_iter()
        .flat_map(|across| slots(&track, &thumb, y, least, across))
        .collect();
    let root = F::object([
        ("name", text("scroller")),
        ("source", text("measured")),
        ("style", style),
        ("when", F::List(when)),
        ("parts", F::List(parts)),
    ]);
    let defaults = F::object([("value", number(0.)), ("extent", number(0.))]);
    let open = list([F::object([(
        "what",
        text("AppKit cuts the knob to whole points; it is drawn as long as its share"),
    )])]);
    Ok(F::object([
        ("source", text("scrollbar")),
        ("defaults", defaults),
        (
            "plain",
            words(&["legacy", "regular", "large", "extra-large"]),
        ),
        ("open", open),
        ("root", root),
    ]))
}
