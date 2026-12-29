//! The ways to choose a time: the dial and the two fields to type into (`MaterialTimePicker`).
use super::*;
use dial::{Spot, Turn, selector};
use windows::*;

/// What a design gives the picker: the colors of its grounds, texts and lines. `typed` are the
/// ones of the box that is typed into, and `on_hand` is that of a number below the disc.
pub(in super::super) struct Design {
    pub(in super::super) ground: &'static str,
    /// The color of the title, and whether it is in capitals.
    pub(in super::super) title: (&'static str, bool),
    pub(in super::super) mode: &'static str,
    pub(in super::super) caption: &'static str,
    /// The box of the hour or the minute, and that of the one being chosen.
    pub(in super::super) box_: Ground,
    pub(in super::super) corner: f64,
    pub(in super::super) chosen: Ground,
    /// The text of a box that is typed into, and the line around it.
    pub(in super::super) typed: (&'static str, &'static str),
    /// The chosen half of the day, and the line around both.
    pub(in super::super) half: Ground,
    pub(in super::super) half_line: &'static str,
    pub(in super::super) dial: &'static str,
    pub(in super::super) on_hand: &'static str,
    pub(in super::super) touched: Touched,
}
/// A ground and what stands on it.
#[derive(Clone, Copy)]
pub(in super::super) struct Ground {
    pub(in super::super) ground: &'static str,
    pub(in super::super) ink: &'static str,
}
/// The highlights of the parts under a pointer, a finger and with the focus.
pub(in super::super) struct Touched {
    pub(in super::super) mode: Inks,
    pub(in super::super) box_: Inks,
    pub(in super::super) chosen: Inks,
    pub(in super::super) half: Inks,
    pub(in super::super) chosen_half: Inks,
}
pub(super) fn material3() -> Design {
    let (quiet, ink) = ("$onSurfaceVariant", "$onSurface");
    let (primary, tertiary) = ("$onPrimaryContainer", "$onTertiaryContainer");
    // How opaque a pointer, a finger and the focus are.
    let shares = [0.08, 0.08, 0.1];
    Design {
        ground: "$surfaceContainerHigh",
        title: (quiet, false),
        mode: quiet,
        caption: quiet,
        box_: Ground {
            ground: "$surfaceContainerHighest",
            ink,
        },
        corner: 8.,
        chosen: Ground {
            ground: "$primaryContainer",
            ink: primary,
        },
        typed: (primary, "$outline"),
        half: Ground {
            ground: "$tertiaryContainer",
            ink: tertiary,
        },
        half_line: "$outline",
        dial: "$surfaceContainerHighest",
        on_hand: "$surface",
        touched: Touched {
            mode: inks(ink, shares, ink),
            box_: inks(ink, shares, primary),
            chosen: inks(primary, shares, primary),
            half: inks(quiet, shares, tertiary),
            chosen_half: inks(tertiary, shares, tertiary),
        },
    }
}
const HALF: &str = "!variant:twenty-four";
const FULL: &str = "variant:twenty-four";
/// The minutes are being chosen, not the hours.
const MINUTES: &str = "is:minute-dial=1";
const HOURS: &str = "!is:minute-dial=1";
/// The twelve numbers of a ring.
const STEPS: u32 = 12;
const TURN: f64 = 30.;

/// How high a pressed box stands. It is a chip, and only a pressed one has a shadow.
fn raised(facts: Facts, name: &str) -> Outcome {
    let view = |id: &str| -> Outcome {
        let nodes = facts.case(id)?.need("parts").need("nodes");
        let id = text(&format!("material_{name}_tv"));
        Ok(found(nodes, |one| equal(one.need("id"), id)))
    };
    let pressed = view(&format!("time-picker-{name}-pressed"))?;
    let resting = view("time-picker")?;
    let height = pressed.need("elevation");
    if !truth(height) || truth(resting.need("elevation")) {
        return fail(&format!(
            "the box of the {name} is not raised by a finger alone"
        ));
    }
    Ok(height)
}

/// The box of the hour or the minute, in two colors: one for the part being chosen.
fn field(
    window: &Window,
    design: &Design,
    chosen: Ground,
    name: &str,
    words: &str,
    frame: Js,
) -> Outcome {
    let (facts, plain, touched) = (window.facts, design.box_, &design.touched);
    let is_minute = name == "minute";
    let shown = if is_minute { plain } else { chosen };
    let font = without(window.font(words, shown.ink, false)?, &["color"]);
    facts.paint(&window.id, &format!("{name}Box"), shown.ground)?;
    let when = array();
    if window.id == "time-picker" {
        let colors = if is_minute {
            &touched.box_
        } else {
            &touched.chosen
        };
        window.touched(name, colors, shown.ground)?;
        append(
            when,
            on!([format!("has:touched-{name}"), "pressed"], { elevation: raised(facts, name)? }),
        )
    }
    let is_chosen = if is_minute { MINUTES } else { HOURS };
    extend_array(when, touches(name, &touched.box_, Some(plain.ground), None));
    append(
        when,
        on!([is_chosen], { background: chosen.ground, color: chosen.ink }),
    );
    let strong = touches(name, &touched.chosen, Some(chosen.ground), Some(is_chosen));
    extend_array(when, strong);
    Ok(js!({
        name: name,
        style: {
            ..centred(),
            ..font,
            width: frame.need("width"),
            height: frame.need("height"),
            borderRadius: design.corner,
            background: plain.ground,
            color: plain.ink,
        },
        when: when,
        slot: name,
    }))
}

/// The hour, a colon and the minute in a row.
fn time(window: &Window, design: &Design, chosen: Ground, hour: Js, minute: Js) -> Outcome {
    let (left, right) = (number(hour, "x"), number(minute, "x"));
    let height = hour.need("height");
    Ok(js!({
        name: "time",
        // The row cuts off the shadow of a pressed box.
        style: {
            position: "absolute",
            left: hour.need("x"),
            top: hour.need("y"),
            width: right + number(minute, "width") - left,
            height: height,
            overflow: "hidden",
        },
        parts: [
            field(window, design, chosen, "hour", "09", hour)?,
            {
                name: "separator",
                style: {
                    ..centred(),
                    ..window.font(":", "$onSurface", false)?,
                    width: right - left - number(hour, "width"),
                    height: height,
                },
                text: ":",
            },
            field(window, design, chosen, "minute", "30", minute)?,
        ],
    }))
}

/// The two halves of the day in one outline with a line between them. The lines of the outline
/// lie over the ground of the chosen half, which shows through them where they are see-through.
fn period(window: &Window, design: &Design) -> Outcome {
    let (facts, id) = (window.facts, window.id.as_str());
    let toggle = window.named("material_clock_period_toggle")?;
    let (color, under) = (design.half_line, design.ground);
    let Ground {
        ground: chosen,
        ink,
    } = design.half;
    let seen = [
        format!("{color} over {chosen} over {under}"),
        format!("{color} over {under}"),
    ];
    let lines = array();
    for run in each(facts.probe(id, "halves")?, "filter") {
        let paint = taken(run, 2)?;
        for one in &seen {
            if truth(facts.ask("shows", &[text(one), paint, text("light")])?) {
                append(lines, run);
                break;
            }
        }
    }
    facts.paint(id, "chosenHalf", &format!("{chosen} over {under}"))?;
    let (top, line, end) = (at(lines, 0), at(lines, 1), at(lines, 2));
    let from = as_number(at(top, 0));
    let start = as_number(at(line, 0)) - from;
    let height = as_number(at(end, 0)) + as_number(at(end, 1)) - from;
    let thick = at(line, 1);
    let half = |name: &str, words: &str, is_chosen: &str, from: f64, length: f64| -> Outcome {
        let font = window.font("PM", design.title.0, false)?;
        window.ink("AM", ink)?;
        Ok(js!({
            name: name,
            style: {
                ..centred(),
                ..font,
                position: "absolute",
                left: 0,
                right: 0,
                top: from,
                height: length,
            },
            when: [
                ..touches(name, &design.touched.half, None, None),
                on!([is_chosen], { background: chosen, color: ink }),
                ..touches(name, &design.touched.chosen_half, Some(chosen), Some(is_chosen)),
            ],
            text: words,
        }))
    };
    Ok(js!({
        name: "period",
        only: [HALF],
        style: {
            position: "absolute",
            left: toggle.need("x"),
            top: at(top, 0),
            width: toggle.need("width"),
            height: height,
            borderRadius: design.corner,
            overflow: "hidden",
        },
        parts: [
            half("am", "AM", "!variant:pm", 0., start + as_number(thick))?,
            half("pm", "PM", "variant:pm", start, height - start)?,
            {
                name: "line",
                style: {
                    position: "absolute",
                    left: 1,
                    right: 1,
                    top: start,
                    height: thick,
                    background: color,
                },
            },
            {
                name: "outline",
                style: { inset: 0, border: 1, borderColor: color, borderRadius: "inherit" },
            },
        ],
    }))
}

/// The title, the button to the other way to choose and the two buttons of the dialog.
fn around(window: &Window, design: &Design, glyph: &str) -> Outcome {
    let mode = window.named("material_timepicker_mode_button")?;
    let (ink, upper) = design.title;
    let (frame, colors) = (Frame::of(mode), &design.touched.mode);
    let title = js!({ name: "title", text: "Select time" });
    let cancel = "material_timepicker_cancel_button";
    let confirm = "material_timepicker_ok_button";
    Ok(js!([
        window.highlight("toggle", frame, colors, ROUND, Edge::Left),
        window.text("Select time", ink, title, upper)?,
        window.picture("mode", mode, glyph, design.mode, Edge::Left, 0.),
        ..window.action("cancel", cancel, "Cancel", None, None)?,
        ..window.action("confirm", confirm, "OK", None, None)?,
    ]))
}

/// The numbers of a ring where the host has them, from the corner of the dial. `from` numbers
/// come before the first one.
fn ring(window: &Window, from: u32, names: Vec<String>) -> Result<Vec<(String, Spot)>, Js> {
    let dial = window.named("material_clock_face")?;
    let nodes = window.nodes()?;
    nodes.need("findIndex");
    let hand = (0..length(nodes)).find(|&index| is_named(at(nodes, index), "ClockHandView"));
    let start = hand.map_or(0, |index| index + 1) + from;
    let mut out = Vec::new();
    for (index, words) in (start..).zip(names) {
        let frame = at(nodes, index).need("frame");
        let spot = Spot {
            x: number(frame, "x") - number(dial, "x"),
            y: number(frame, "y") - number(dial, "y"),
            width: frame.need("width"),
        };
        out.push((words, spot))
    }
    Ok(out)
}

fn dial_parts(design: &Design, [half, full, minute]: [&Window; 3]) -> Outcome {
    let accent = "$primary";
    let size = half.named("material_clock_face")?.need("width");
    half.facts.run(&half.id, "hand", accent)?;
    let font = half.font("3", "$onSurface", false)?;
    half.ink("9", design.on_hand)?;
    let numbers = |all: &[(String, Spot)], only: &[&str], color: &str| {
        let out = array();
        for (words, spot) in all {
            let one = js!({ name: "label" });
            if !only.is_empty() {
                put(
                    one,
                    "only",
                    list(&only.iter().map(|name| text(name)).collect::<Vec<_>>()),
                )
            }
            let style = js!({
                ..centred(),
                ..font,
                position: "absolute",
                left: spot.x,
                top: spot.y,
                square: spot.width,
                color: color,
            });
            assign(one, js!({ style: style, text: words.as_str() }));
            append(out, one)
        }
        out
    };
    let plain = |all: &[(String, Spot)], only: &[&str]| numbers(all, only, "$onSurface");
    // The hand turns around the middle of the dial, and its disc is where the number above is.
    let hand = |only: Js, all: &[(String, Spot)], rotate| {
        let under = numbers(all, &[], design.on_hand);
        selector(text(accent), only, size, all[0].1, rotate, under)
    };
    let hours = (0..STEPS).map(|at| if at == 0 { STEPS } else { at }.to_string());
    let twelve = ring(half, 0, hours.collect())?;
    let day = |from: u32| {
        ring(
            full,
            from,
            (from..from + STEPS).map(|n| n.to_string()).collect(),
        )
    };
    let (outer, inner) = (day(0)?, day(STEPS)?);
    let steps = ring(
        minute,
        0,
        (0..STEPS).map(|at| format!("{:02}", at * 5)).collect(),
    )?;
    let by_hour = Turn::By("hour", TURN);
    let outside = js!([FULL, HOURS]);
    for (words, _) in &inner {
        append(outside, text(&format!("!is:hour={words}")))
    }
    let parts = js!([
        ..plain(&twelve, &[HALF, HOURS]),
        hand(js!([HALF, HOURS]), &twelve, by_hour),
        ..plain(&outer, &[FULL, HOURS]),
        ..plain(&inner, &[FULL, HOURS]),
        hand(outside, &outer, by_hour),
    ]);
    for (index, (words, _)) in (0..).zip(&inner) {
        let only = js!([FULL, HOURS, format!("is:hour={words}")]);
        append(
            parts,
            hand(only, &inner, Turn::Fixed(f64::from(index) * TURN)),
        )
    }
    extend_array(parts, plain(&steps, &[MINUTES]));
    append(
        parts,
        hand(js!([MINUTES]), &steps, Turn::By("minute", TURN / 5.)),
    );
    Ok(parts)
}

pub(in super::super) fn time_picker(facts: Facts, design: &Design) -> Outcome {
    let half = &Window::new(facts, "time-picker")?;
    let full = &Window::new(facts, "time-picker.twenty-four")?;
    let minutes = &Window::new(facts, "time-picker-minutes")?;
    let hour = half.named("material_hour_tv")?;
    let minute = half.named("material_minute_tv")?;
    let dial = half.named("material_clock_face")?;
    let whole = full.named("material_clock_face")?;
    let row = time(half, design, design.chosen, hour, minute)?;
    let touched = &design.touched;
    let chosen = format!("{} over {}", design.half.ground, design.ground);
    half.touched("toggle", &touched.mode, design.ground)?;
    half.touched("am", &touched.chosen_half, &chosen)?;
    half.touched("pm", &touched.half, design.ground)?;
    let style = js!({
        width: half.frame.need("width"),
        height: half.frame.need("height"),
        ..ground(facts, &half.id, design.ground, None)?,
    });
    let wide = full.named("material_hour_tv")?.need("x");
    Ok(js!({
        source: "measured",
        open: [{ if: ["!has:hour"], what: "The hand of the dial; the hour is not known" }],
        root: {
            name: "picker",
            style: style,
            when: [on!([FULL], { width: full.frame.need("width") })],
            parts: [
                ..around(half, design, "materialKeyboard")?,
                { ..row, when: [on!([FULL], { left: wide })] },
                period(half, design)?,
                {
                    name: "dial",
                    style: {
                        position: "absolute",
                        left: dial.need("x"),
                        top: dial.need("y"),
                        square: dial.need("width"),
                        borderRadius: ROUND,
                        background: design.dial,
                    },
                    when: [on!([FULL], { left: whole.need("x") })],
                    parts: dial_parts(design, [half, full, minutes])?,
                },
            ],
        },
    }))
}

pub(in super::super) fn time_input(facts: Facts, design: &Design) -> Outcome {
    let half = &Window::new(facts, "time-input")?;
    let full = &Window::new(facts, "time-input.twenty-four")?;
    let (hour, minute) = (half.view("Chip", 0)?, half.view("Chip", 1)?);
    let (ink, line) = design.typed;
    let typed = Ground {
        ink,
        ..design.chosen
    };
    let row = time(half, design, typed, hour, minute)?;
    for one in entries(row.need("parts")) {
        if truth(one.need("slot")) {
            let is_chosen = if is_named(one, "minute") {
                MINUTES
            } else {
                HOURS
            };
            append(
                one.need("when"),
                on!([is_chosen], { border: 1, borderColor: line }),
            )
        }
    }
    let caption = |words: &str| {
        let part = js!({ name: "caption", text: words });
        half.text(words, design.caption, part, false)
    };
    let style = js!({
        width: half.frame.need("width"),
        height: half.frame.need("height"),
        ..ground(facts, &half.id, design.ground, None)?,
    });
    Ok(js!({
        source: "measured",
        root: {
            name: "input",
            style: style,
            when: [on!([FULL], { width: full.frame.need("width") })],
            parts: [
                ..around(half, design, "materialClock")?,
                row,
                caption("Hour")?,
                caption("Minute")?,
                period(half, design)?,
            ],
        },
    }))
}
