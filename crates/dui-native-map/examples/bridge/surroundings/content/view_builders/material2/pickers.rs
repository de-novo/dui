//! The pickers of a date and of a time: the shapes are those of the newer design, in other
//! colors and with a header in the accent color over the choice of a date.
use super::*;

const QUIET: &str = "$onSurface/0.6";

/// The colors under a pointer, a finger and the focus.
fn inks(ink: &str, finger: &str) -> Js {
    js!([
        (format!("{ink}/0.04")),
        (format!("{finger}/0.1")),
        (format!("{ink}/0.12")),
    ])
}

pub(super) fn date(from: Js) -> Outcome {
    let design = js!({
        ground: "$picker",
        header: "$primary",
        title: { ink: "$onPrimary", upper: (boolean(true)) },
        quiet: QUIET,
        weekday: "$textPrimary",
        day: "$dialogTitle",
        year: "$dialogTitle",
        thisYear: "$dialogTitle",
        bar: "$primary/0.12",
        line: "$onSurface",
        corner: 4,
        arrow: 4,
        touched: { colors: (inks("$primary", "$primary")), corner: 4 },
    });
    shared("dates", "datePicker", &[from, design])
}

/// The boxes of the hour and the minute are chips and have their colors.
pub(super) fn time(from: Js, name: &str) -> Outcome {
    let (accent, ink) = ("$primary", "$onSurface");
    let design = js!({
        ground: "$surface",
        title: { ink: QUIET, upper: (boolean(true)) },
        mode: "$pickerMode",
        caption: "$textSecondary",
        box: { ground: "$chip", ink: "$onChip", corner: 4 },
        chosen: { ground: "$chipChosen", ink: "$primary" },
        typed: { ink: "$textPrimary", line: "$onSurface/0.38" },
        half: { ground: "$primary/0.24", ink: "$primary", line: "$textPrimary/0.38" },
        dial: "$textPrimary/0.12",
        onHand: "$onPrimary",
        touched: {
            mode: (inks(ink, ink)),
            box: (inks(ink, accent)),
            chosen: (inks(ink, accent)),
            half: (inks(accent, accent)),
            chosenHalf: (inks(accent, accent)),
        },
    });
    shared("times", name, &[from, design])
}
