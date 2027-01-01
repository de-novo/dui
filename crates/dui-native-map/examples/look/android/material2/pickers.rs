//! The pickers of a date and of a time: the shapes are those of the newer design, in other
//! colors and with a header in the accent color over the choice of a date.
use super::*;

use dates::date_picker;
use material3::{dates, times, windows};
use times::{Ground, Touched};
use windows::{Inks, inks};

const QUIET: &str = "$onSurface/0.6";
const ACCENT: &str = "$primary";

/// The colors under a pointer, a finger and the focus.
fn colors(ink: &str, finger: &str) -> Inks {
    inks(ink, [0.04, 0.1, 0.12], finger)
}

pub(super) fn date(facts: Facts) -> Outcome {
    let design = dates::Design {
        ground: "$picker",
        header: Some(ACCENT),
        title: ("$onPrimary", true),
        quiet: QUIET,
        weekday: "$textPrimary",
        day: "$dialogTitle",
        year: "$dialogTitle",
        this_year: "$dialogTitle",
        bar: "$primary/0.12",
        line: "$onSurface",
        field: None,
        corner: Some(4.),
        arrow: 4.,
        touched: (colors(ACCENT, ACCENT), 4.),
    };
    date_picker(facts, &design)
}

/// The boxes of the hour and the minute are chips and have their colors.
pub(super) fn time() -> times::Design {
    let ink = "$onSurface";
    times::Design {
        ground: "$surface",
        title: (QUIET, true),
        mode: "$pickerMode",
        caption: "$textSecondary",
        box_: Ground {
            ground: "$chip",
            ink: "$onChip",
        },
        corner: 4.,
        chosen: Ground {
            ground: "$chipChosen",
            ink: ACCENT,
        },
        typed: ("$textPrimary", "$onSurface/0.38"),
        half: Ground {
            ground: "$primary/0.24",
            ink: ACCENT,
        },
        half_line: "$textPrimary/0.38",
        dial: "$textPrimary/0.12",
        on_hand: "$onPrimary",
        touched: Touched {
            mode: colors(ink, ink),
            box_: colors(ink, ACCENT),
            chosen: colors(ink, ACCENT),
            half: colors(ACCENT, ACCENT),
            chosen_half: colors(ACCENT, ACCENT),
        },
    }
}
