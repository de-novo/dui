//! One number with a CSS length unit.

use dui_core::source_model::{Length, LengthUnit};

/// CSS Values 4 §6.2. The fixed ratios use the CSS reference pixel,
/// independently of the output device's scale.
pub fn absolute_unit_px(unit: &str) -> Option<f64> {
    Some(match unit {
        "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 96.0 / 6.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "q" => 96.0 / 101.6,
        _ => return None,
    })
}

/// Keep the model's own units, including points. Only units with a fixed
/// ratio that the model does not name are folded into pixels.
pub(crate) fn dimension(value: f64, unit: &str) -> Option<Length> {
    let unit = match unit {
        "svw" => LengthUnit::Svw,
        "svh" => LengthUnit::Svh,
        "lvw" => LengthUnit::Lvw,
        "lvh" => LengthUnit::Lvh,
        "dvw" => LengthUnit::Dvw,
        "dvh" => LengthUnit::Dvh,
        "vmin" => LengthUnit::Vmin,
        "vmax" => LengthUnit::Vmax,
        "cqmin" => LengthUnit::Cqmin,
        "cqmax" => LengthUnit::Cqmax,
        "cqw" => LengthUnit::Cqw,
        "cqh" => LengthUnit::Cqh,
        "cqi" => LengthUnit::Cqi,
        "cqb" => LengthUnit::Cqb,
        "vw" => LengthUnit::Vw,
        "vh" => LengthUnit::Vh,
        "rem" => LengthUnit::Rem,
        "rlh" => LengthUnit::Rlh,
        "rex" => LengthUnit::Rex,
        "rch" => LengthUnit::Rch,
        "rcap" => LengthUnit::Rcap,
        "ric" => LengthUnit::Ric,
        "em" => LengthUnit::Em,
        "cap" => LengthUnit::Cap,
        "ch" => LengthUnit::Ch,
        "ex" => LengthUnit::Ex,
        "ic" => LengthUnit::Ic,
        "lh" => LengthUnit::Lh,
        "pt" => LengthUnit::Pt,
        "px" => LengthUnit::Px,
        _ => {
            let value = value * absolute_unit_px(unit)?;
            return value.is_finite().then_some(Length {
                value,
                unit: LengthUnit::Px,
            });
        }
    };
    Some(Length { value, unit })
}

pub fn numeric_length(s: &str) -> Option<Length> {
    let text = s.trim();
    let mut at = 0;
    let value = crate::css_text::scan_number(text, &mut at)?;
    match &text[at..] {
        "" if value == 0.0 => Some(Length {
            value: 0.0,
            unit: LengthUnit::Px,
        }),
        "%" => Some(Length {
            value,
            unit: LengthUnit::Percent,
        }),
        unit if unit.bytes().any(|b| b.is_ascii_uppercase()) => {
            dimension(value, &unit.to_ascii_lowercase())
        }
        unit => dimension(value, unit),
    }
}
