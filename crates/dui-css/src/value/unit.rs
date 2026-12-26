//! One number with a length unit.

use dui_core::source_model as m;

pub fn numeric_length(s: &str) -> Option<m::Length> {
    let s = s.trim();
    if s == "0" {
        return Some(m::Length {
            value: 0.,
            unit: m::LengthUnit::Px,
        });
    }
    for (suffix, unit) in [
        ("svw", m::LengthUnit::Svw),
        ("svh", m::LengthUnit::Svh),
        ("lvw", m::LengthUnit::Lvw),
        ("lvh", m::LengthUnit::Lvh),
        ("dvw", m::LengthUnit::Dvw),
        ("dvh", m::LengthUnit::Dvh),
        ("vmin", m::LengthUnit::Vmin),
        ("vmax", m::LengthUnit::Vmax),
        ("cqmin", m::LengthUnit::Cqmin),
        ("cqmax", m::LengthUnit::Cqmax),
        ("cqw", m::LengthUnit::Cqw),
        ("cqh", m::LengthUnit::Cqh),
        ("cqi", m::LengthUnit::Cqi),
        ("cqb", m::LengthUnit::Cqb),
        ("vw", m::LengthUnit::Vw),
        ("vh", m::LengthUnit::Vh),
        ("rem", m::LengthUnit::Rem),
        ("rlh", m::LengthUnit::Rlh),
        ("rex", m::LengthUnit::Rex),
        ("rch", m::LengthUnit::Rch),
        ("rcap", m::LengthUnit::Rcap),
        ("ric", m::LengthUnit::Ric),
        ("em", m::LengthUnit::Em),
        ("cap", m::LengthUnit::Cap),
        ("ch", m::LengthUnit::Ch),
        ("ex", m::LengthUnit::Ex),
        ("ic", m::LengthUnit::Ic),
        ("lh", m::LengthUnit::Lh),
        ("px", m::LengthUnit::Px),
        ("pt", m::LengthUnit::Pt),
        ("%", m::LengthUnit::Percent),
    ] {
        if let Some(value) = s
            .strip_suffix(suffix)
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|n| n.is_finite())
        {
            return Some(m::Length { value, unit });
        }
    }
    None
}
