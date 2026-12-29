//! The items of a Touch Bar that no other control draws: the stepper, the suggestions, the slider
//! with what stands beside it, and the buttons that open the colors. AppKit gives each of them as
//! a view, which the host drew in a window.
use super::*;

const FONT: &str = "\".SF Compact\", system-ui";
const STEPPER: &str = "touch-bar-item.stepper";
const SUGGESTIONS: &str = "touch-bar-item.suggestions";
const CLOSED: &str = "touch-bar-item.suggestions-collapsed";
const HEIGHT: f64 = 30.;
const CORNER: f64 = 6.;

/// The bar is as high as its items may be; what is around them, it does not show here.
pub(super) fn touch_bar() -> F {
    obj! {
        source: "touchBar",
        open: [note("The bar itself: AppKit shows it only on a Mac that has one, where the buttons have a look of their own. The items are drawn as in a window, and the space between them is not measured")],
        root: obj! { name: "bar", style: obj! { alignItems: "center", gap: 8, height: HEIGHT }, slot: "content" },
    }
}

/// A chevron of an item at its place.
fn arrow(f: &Facts, glyph: &str, m: &F, side: &str) -> Read<F> {
    placed(
        f,
        glyph,
        m,
        mark(m, "sideChevron", side)?,
        At::Start(Rect::ZERO),
    )
}

/// The number between two arrows. Only the arrow after the largest number turns pale.
fn stepper(f: &Facts) -> Read<F> {
    let width = f.frame(STEPPER)?.width;
    let line = |name| f.probe(STEPPER, name)?.n("x");
    let lines = [line("line")?, line("endLine")?];
    let way = |side: &str, probe: &str, when: Vec<F>| {
        let glyph = format!("touch-{side}");
        let place = arrow(f, &glyph, &f.probe(STEPPER, probe)?, side)?;
        let style = obj! { _: place, color: f.color_of("touchMark", STEPPER, "arrow")? };
        Ok::<_, String>(obj! {
            name: format!("{side}-arrow"), source: "measured", glyph: &glyph, style: style, when: when,
        })
    };
    let last = f.color_of("touchMarkOff", &format!("{STEPPER}-last"), "endArrow")?;
    let last = vec![rule(["!less:value=maximum"], obj! { color: last })];
    let color = f.color_of("touchLine", STEPPER, "line")?;
    let line = |left: f64| {
        let style = obj! { position: "absolute", left: left, top: 0, bottom: 0, width: 1, background: &color };
        obj! { name: "line", source: "measured", style: style }
    };
    let number = obj! {
        _: cover(), left: lines[0] + 1., right: width - lines[1], alignItems: "center", justifyContent: "center",
        color: "$onAccent", fontFamily: FONT, fontSize: 15,
    };
    Ok(obj! {
        name: "stepper",
        source: "measured",
        only: ["variant:stepper"],
        style: obj! {
            position: "relative", alignItems: "center", width: width, height: HEIGHT, borderRadius: CORNER,
            background: f.color_of("touchFill", STEPPER, "fill")?,
        },
        parts: arr![
            Each(lines.map(line)),
            way("left", "arrow", Vec::new())?,
            way("right", "endArrow", last)?,
            obj! { name: "number", source: "measured", style: number, parts: [words("value", "content")] },
        ],
    })
}

/// The marks on the suggestions: white, which lets 15% of what is behind it through in the dark.
/// That gives the colors of both of their dark pictures.
fn mark_color(f: &Facts) -> Read<&'static str> {
    f.add_pair(
        "suggestionMark",
        &["#ffffff".into(), "#ffffffd9".into()],
        "measured",
    )?;
    Ok("$suggestionMark")
}

/// The words the text could go on with, in fields of the same width, after the mark that
/// closes the list.
fn suggestions(f: &Facts) -> Read<F> {
    let probe = |name| f.probe(SUGGESTIONS, name);
    let (line, ink) = (place(&probe("line")?)?, place(&probe("wordInk")?)?);
    let glyph = "touch-close";
    // A word stands a point over the middle of its field, and as far before it as its ink says.
    let next = probe("secondLine")?.n("x")?;
    let before = round(line.x + line.width + next - 2. * (ink.x + ink.width / 2.));
    let close = obj! { _: arrow(f, glyph, &probe("arrow")?, "right")?, color: mark_color(f)? };
    let field = obj! {
        grow: 1, alignItems: "center", justifyContent: "center", paddingEnd: before, paddingBottom: 2,
        color: f.color_of("suggestionText", SUGGESTIONS, "wordInk")?, fontSize: 15,
    };
    let color = f.color_of("suggestionLine", SUGGESTIONS, "line")?;
    let line_style = obj! { width: line.width, shrink: 0, background: color };
    let suggestion = obj! {
        name: "suggestion",
        source: "measured",
        repeat: "slot:content",
        style: obj! { alignItems: "stretch", grow: 1, shrink: 1, width: 0 },
        parts: [
            obj! { name: "line", source: "measured", style: line_style },
            obj! { name: "field", source: "measured", style: field, parts: [words("word", "item")] },
        ],
    };
    Ok(obj! {
        name: "suggestions",
        source: "measured",
        only: ["variant:suggestions", "!has:collapsed"],
        style: obj! {
            position: "relative", alignItems: "stretch", width: f.frame(SUGGESTIONS)?.width, height: HEIGHT, borderRadius: CORNER,
            paddingStart: line.x, background: f.color("suggestionFill", SUGGESTIONS, "fill")?,
        },
        parts: [obj! { name: "close", source: "measured", glyph: glyph, style: close }, suggestion],
    })
}

/// The box around a keyboard, drawn along the middle of its line.
const LINE: f64 = 1.5;
fn outline(own: Rect) -> String {
    let corner = 1.5;
    let edge = LINE / 2.;
    let n = js_text;
    let (across, down) = (
        own.width - LINE - 2. * corner,
        own.height - LINE - 2. * corner,
    );
    let turn = |x: f64, y: f64| format!("a{0} {0} 0 0 1 {1} {2}", n(corner), n(x), n(y));
    [
        format!("M{} {}h{}", n(edge + corner), n(edge), n(across)),
        turn(corner, corner),
        format!("v{}", n(down)),
        turn(-corner, corner),
        format!("h{}", n(-across)),
        turn(-corner, -corner),
        format!("v{}", n(-down)),
        turn(corner, -corner),
        "Z".to_owned(),
    ]
    .concat()
}
/// The keys in it: two rows of keys, and a wide key between two small ones.
fn keyboard(width: f64) -> String {
    let (side, step) = (1.5, 2.5);
    let n = js_text;
    let key = |x: f64, y: f64, long: f64| {
        let (x, y, long, back) = (n(round(x)), n(y), n(long), n(-long));
        format!("M{x} {y}h{long}v{0}h{back}Z", n(side))
    };
    let count = ((width - 4.) / step).floor();
    let at = |index: f64| round((width - (count * step - 1.)) / 2. + index * step);
    let row = |y: f64| {
        let keys = 0..count.max(0.) as u32;
        keys.map(|index| key(at(f64::from(index)), y, side))
            .collect::<String>()
    };
    [
        row(3.),
        row(5.5),
        key(at(0.), 8., side),
        key(at(1.), 8., round((count - 2.) * step - 1.)),
        key(at(count - 1.), 8., side),
    ]
    .concat()
}

/// The button that a closed list leaves. In a light window its white marks lie on white.
fn closed(f: &Facts) -> Read<F> {
    let color = mark_color(f)?;
    let chevron = f.probe_in(CLOSED, "chevron", "dark")?;
    let around = f.probe_in(CLOSED, "keyboard", "dark")?;
    let own = place(&around)?;
    let part = |name: &str, glyph: &str, place: F| {
        obj! { name: name, source: "measured", glyph: glyph, style: obj! { _: place, color: color } }
    };
    let drawn = |glyph: &str, d: String, stroke: Option<f64>| {
        let shape = obj! { d: d, source: "drawn", stroke: stroke };
        placed(f, glyph, &around, shape, At::Start(Rect::ZERO))
    };
    let open = part(
        "open",
        "touch-open",
        arrow(f, "touch-open", &chevron, "left")?,
    );
    let frame = drawn("touch-keyboard", outline(own), Some(LINE))?;
    let keys = drawn("touch-keys", keyboard(own.width), None)?;
    Ok(obj! {
        name: "closed",
        source: "measured",
        only: ["variant:suggestions", "has:collapsed"],
        style: obj! {
            position: "relative", width: f.frame(CLOSED)?.width, height: HEIGHT, borderRadius: CORNER,
            background: f.color("closedFill", CLOSED, "fill")?,
        },
        parts: [open, part("keyboard", "touch-keyboard", frame), part("keys", "touch-keys", keys)],
    })
}

/// What stands at an end of a slider: a picture in the middle of its room, which looks the
/// same when nobody may press it.
fn accessory() -> F {
    obj! {
        name: "accessory", source: "measured", only: ["variant:accessory"],
        style: obj! { alignItems: "center", justifyContent: "center", width: 36 }, slot: "icon",
    }
}
/// A slider with its label or an accessory at each end.
fn slider() -> F {
    let end = |slot: &str| obj! { name: slot, style: obj! { alignItems: "center", shrink: 0 }, slot: slot };
    let shared = ["value", "minimum", "maximum"];
    let slider = obj! { kind: "slider", shared: shared, inherit: ["disabled", "inactive"] };
    obj! {
        name: "slider",
        source: "measured",
        only: ["variant:slider"],
        style: obj! { alignItems: "center", width: "fill" },
        when: [rule(["slot:label"], obj! { paddingStart: 8, paddingEnd: 6, gap: 10 })],
        parts: [
            obj! {
                name: "label", style: obj! { whiteSpace: "nowrap", shrink: 0, color: "$secondaryLabel" }, slot: "label",
            },
            end("leading"),
            obj! { name: "track", style: obj! { grow: 1, shrink: 1, width: 0 }, use: slider },
            end("trailing"),
        ],
    }
}

pub(super) fn touch_bar_item(f: &Facts) -> Read<F> {
    Ok(obj! {
        source: "touchBar",
        defaults: obj! { minimum: 0, maximum: 1, value: 0 },
        open: [
            when_drawn(["variant:stepper"], "Each arrow"),
            when_drawn(["variant:suggestions"], "The arrow and the keyboard"),
            obj! {
                if: ["variant:color-text"],
                what: "The letter runs through the colors of the wheel; it is drawn in short pieces of one color each",
            },
        ],
        root: obj! {
            name: "item",
            source: "measured",
            style: obj! { alignItems: "center" },
            when: [rule(["variant:slider"], obj! { width: "fill" })],
            parts: [stepper(f)?, suggestions(f)?, closed(f)?, slider(), accessory(), touch_colors::colors(f)?],
        },
    })
}
