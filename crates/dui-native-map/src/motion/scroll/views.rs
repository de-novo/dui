//! Measured on macOS 26.5. A regular legacy NSScroller takes the width
//! returned by NSScroller.scrollerWidth(for:scrollerStyle:) even when disabled.
use super::{F, Read, last, number, pair, text};
use crate::content::widgets::placement::beside;

const THICK: f64 = 17.;

pub(super) fn indicators(v: &F) -> Read<F> {
    let flag = |key| v.field(key).unwrap_or(&F::Bool(true));
    if v.at("extra") == &F::Bool(true) {
        return Ok(F::Bool(false));
    }
    match (flag("down"), flag("across")) {
        (F::Bool(down), F::Bool(across)) if down == across => Ok(pair(
            "scrollbarWidth",
            text(if *down { "auto" } else { "none" }),
        )),
        (F::Bool(_), F::Bool(_)) => {
            Err("The model hides both scroll bars of a view or none".into())
        }
        _ => Ok(F::Bool(false)),
    }
}

fn size(frame: &F, what: &str) -> Read<(f64, f64)> {
    let (w, h) = match frame.items() {
        [.., w, h] => (w, h),
        _ => (frame.at("width"), frame.at("height")),
    };
    w.number().zip(h.number()).ok_or_else(|| {
        format!("The size of {what} is not known, which decides how much of it the scrollers show")
    })
}

fn bar(length: f64, whole: f64, across: bool, knob: bool) -> F {
    let mut args = F::object([("scrollerStyle", text(".legacy"))]);
    if whole > length {
        args.put("knobProportion", number(length / whole));
        args.put("doubleValue", number(0.));
    } else {
        args.put("isEnabled", F::Bool(false));
    }
    if knob {
        // The host substitutes the source knob object.
        args.put("knobStyle", F::Bool(true));
    }
    if across {
        args.put("isAcross", F::Bool(true));
    }
    F::object([("type", text("AppKit.NSScroller")), ("arguments", args)])
}

fn side(view: &F, item: F, edge: &str) -> Read<F> {
    beside(view, &[item], edge, "fill", &number(0.)).ok_or_else(|| "Unknown scroller edge".into())
}

pub(super) fn scrollers(v: &F) -> Read<F> {
    match last(v.at("style")) {
        Some("overlay") => return Ok(F::Null),
        Some("legacy") => (),
        _ => return Ok(F::Bool(false)),
    }
    if ["down", "across", "hides"]
        .iter()
        .any(|key| v.field(key).is_some_and(|flag| !matches!(flag, F::Bool(_))))
    {
        return Ok(F::Bool(false));
    }
    let flag = |key| v.at(key) == &F::Bool(true);
    let (down, across) = (flag("down"), flag("across"));
    if !down && !across {
        return Ok(F::Null);
    }
    let (width, height) = size(v.at("frame"), "the scroll view")?;
    let (wide, high) = size(v.at("document"), "the document")?;
    // Test overflow in the original room first. Only an independently
    // necessary bar may cause its neighbour to appear.
    let room = |length: f64, shown| if shown { length - THICK } else { length };
    let hides = flag("hides");
    let vertical = down && (!hides || high > room(height, across && wide > width));
    let horizontal = across && (!hides || wide > room(width, down && high > height));
    let knob = flag("knob");
    // Null in the room is the slot for the original opaque document.
    let mut inner = F::Null;
    if vertical {
        inner = side(
            &inner,
            bar(room(height, horizontal), high, false, knob),
            "trailing",
        )?;
    }
    if horizontal {
        let mut bottom = bar(room(width, vertical), wide, true, knob);
        if vertical {
            let corner = F::object([
                ("type", text("corner")),
                ("declares", F::List(vec![pair("width", number(THICK))])),
                ("children", F::List(vec![])),
            ]);
            bottom = side(&bottom, corner, "trailing")?;
        }
        inner = side(&inner, bottom, "bottom")?;
    }
    Ok(inner)
}
