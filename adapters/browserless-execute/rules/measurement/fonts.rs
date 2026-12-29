//! Deterministic text metrics for live SVG and canvas API calls. These
//! estimates do not replace a measured layout box or create a font.
use super::super::protocol::protocol;
use super::{space, utf16};
use std::cell::{Cell, RefCell};

protocol! {
    INVALID=0, PIXELS=1, ROOT=2, INHERIT=3,
    ATTRIBUTE=4, BASE=5, DEFAULT_PX=16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    None,
    Px,
    Em,
    Rem,
    Pt,
    Percent,
}

fn length(input: &str, sign: Option<char>) -> Option<(f64, Unit)> {
    let raw = sign.and_then(|s| input.strip_prefix(s)).unwrap_or(input);
    let end = raw
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(raw.len());
    let (number, suffix) = raw.split_at(end);
    if number.is_empty() || number.ends_with('.') {
        return None;
    }
    let value = number.parse::<f64>().ok()?;
    let unit = match suffix.to_ascii_lowercase().as_str() {
        "" => Unit::None,
        "px" => Unit::Px,
        "rem" => Unit::Rem,
        "em" => Unit::Em,
        "pt" => Unit::Pt,
        "%" => Unit::Percent,
        _ => return None,
    };
    Some((
        if input.starts_with('-') {
            -value
        } else {
            value
        },
        unit,
    ))
}

fn pixels(value: f64, unit: Unit, parent: f64) -> Option<f64> {
    match unit {
        Unit::Px => Some(value),
        Unit::Pt => Some(value * 4. / 3.),
        Unit::Rem => Some(value * f64::from(DEFAULT_PX)),
        Unit::Em => Some(value * parent),
        Unit::None | Unit::Percent => None,
    }
}

fn canvas_font(font: &str) -> Option<f64> {
    for part in font.split(space) {
        let size = match part.split_once('/') {
            Some((_, "")) => continue,
            Some((value, _)) => value,
            None => part,
        };
        let Some((value, unit)) = length(size, None) else {
            continue;
        };
        let Some(px) = pixels(value, unit, f64::from(DEFAULT_PX)) else {
            continue;
        };
        return (value.is_finite() && value > 0.).then_some(px);
    }
    None
}

fn spacing(text: &str, font: f64) -> Option<f64> {
    let value = text.trim_matches(space);
    if value.is_empty() || value == "0" || value.eq_ignore_ascii_case("normal") {
        return Some(0.);
    }
    let (number, unit) = length(value, Some('-'))?;
    if !number.is_finite() {
        return None;
    }
    pixels(number, unit, font)
}

fn estimate(units: &[u16], font: f64, letter: f64) -> f64 {
    let mut width = 0.;
    for ch in char::decode_utf16(units.iter().copied()) {
        width += match ch {
            Ok(c) if space(c) => font * 0.28,
            Ok(c) if u32::from(c) <= 255 => font * 0.52,
            _ => font,
        };
        width += letter;
    }
    width
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_text_width(font: f64, letter: f64) -> f64 {
    utf16::read(|units| estimate(units, font, letter))
}

/// The current worker estimates a slice by UTF-16 offsets. Preserve the
/// two halves of a split surrogate pair and truncate fractional offsets
/// only after calculating the end of the requested run.
fn offset(index: f64, length: usize) -> usize {
    let index = index.trunc();
    if index < 0. {
        length.saturating_sub(-index as usize)
    } else {
        (index as usize).min(length)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_substring(font: f64, start: f64, length: f64, supplied: bool) -> f64 {
    utf16::read(|text| {
        let end = if supplied {
            let count = if length < 0. { 0. } else { length };
            offset(start + count, text.len())
        } else {
            text.len()
        };
        let from = offset(start, text.len());
        estimate(text.get(from..end).unwrap_or_default(), font, 0.)
    })
}

/// Resolve live styles only after a missing or unusable presentation size.
#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_font_size(computed: bool) -> f64 {
    let value = super::dui_svg_number(f64::NAN);
    if value > 0. {
        value
    } else if computed {
        f64::from(DEFAULT_PX)
    } else {
        f64::NAN
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_measure_canvas_font_size() -> f64 {
    utf16::read(|units| canvas_font(&String::from_utf16_lossy(units)).unwrap_or(f64::NAN))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_spacing(font: f64) -> f64 {
    utf16::read(|units| spacing(&String::from_utf16_lossy(units), font).unwrap_or(f64::NAN))
}

thread_local! {
    static VALUE: Cell<f64> = const { Cell::new(f64::NAN) };
    static CSS: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_cascade(size: bool, resolved: bool, svg: bool) -> bool {
    size && resolved && svg
}

/// A declaration or the SVG boundary supplies the cascade's base. A
/// missing declaration list cannot establish whether inheritance applies.
#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_parent(svg: bool, available: bool, declared: bool, scale: f64) -> u32 {
    if svg && !available {
        INVALID
    } else if svg && !declared {
        ATTRIBUTE
    } else if scale == 1. {
        INVALID
    } else {
        BASE
    }
}

fn pixel_text(value: f64) -> String {
    if !value.is_finite() {
        return String::new();
    }
    if value == 0. {
        return "0px".to_owned();
    }
    // Keep the exponent thresholds used by the JS numeric serializer.
    if value.abs() >= 1e21 {
        format!("{value:e}px").replace('e', "e+")
    } else if value.abs() < 1e-6 {
        format!("{value:e}px")
    } else {
        format!("{value}px")
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_pixels(value: f64) -> usize {
    CSS.with_borrow_mut(|css| {
        css.clear();
        css.extend(pixel_text(value).encode_utf16());
        css.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_pixel_text() -> *const u16 {
    CSS.with_borrow(|css| css.as_ptr())
}

fn presentation(text: &str, scale: f64) -> (u32, f64) {
    let Some((value, unit)) = length(text.trim_matches(space), Some('+')) else {
        return (INVALID, f64::NAN);
    };
    match unit {
        Unit::None | Unit::Px => (PIXELS, value * scale),
        Unit::Rem => (ROOT, value * scale),
        Unit::Em => (INHERIT, scale * value),
        Unit::Percent => (INHERIT, scale * (value / 100.)),
        Unit::Pt => (INVALID, f64::NAN),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_presentation(scale: f64) -> u32 {
    let (kind, value) = utf16::read(|units| presentation(&String::from_utf16_lossy(units), scale));
    VALUE.set(value);
    kind
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_factor() -> f64 {
    VALUE.get()
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_svg_font_base(scale: f64) -> f64 {
    utf16::read(|units| {
        String::from_utf16_lossy(units)
            .strip_suffix("px")
            .and_then(|number| number.trim_matches(space).parse::<f64>().ok())
            .map_or(f64::NAN, |px| px * scale)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn characters_use_unicode_scalars_and_surrogates_have_a_width() {
        utf16::write("A\u{a0}漢🍋");
        assert_eq!(dui_text_width(10., 1.), 32.);
        assert_eq!(estimate(&[0xdfff], 10., 1.), 11.);
        assert_eq!(estimate(&[0x85], 10., 0.), 5.2);
        assert_eq!(estimate(&[0xfeff], 10., 0.), 10. * 0.28);
    }

    #[test]
    fn a_substring_can_start_or_end_inside_a_surrogate_pair() {
        utf16::write("A🍋 B");
        let width = |start, length| dui_svg_substring(10., start, length, true);
        assert_eq!(width(1., 2.), 10.);
        assert_eq!(width(2., 1.), 10.);
        assert_eq!(width(1.5, 0.5), 10.);
        assert_eq!(width(3., 1.), 10. * 0.28);
        assert_eq!(width(0., -1.), 0.);
        assert_eq!(width(1., f64::NAN), 0.);
        assert_eq!(dui_svg_substring(10., -1., 0., false), 5.2);
        assert_eq!(dui_svg_substring(10., f64::INFINITY, 0., false), 0.);
    }

    #[test]
    fn inherited_svg_sizes_keep_the_cascade_when_the_base_is_unknown() {
        assert!(dui_svg_cascade(true, true, true));
        assert!(!dui_svg_cascade(false, true, true));
        assert!(!dui_svg_cascade(true, true, false));
        assert_eq!(dui_svg_parent(true, true, false, 2.), ATTRIBUTE);
        assert_eq!(dui_svg_parent(true, false, false, 2.), INVALID);
        assert_eq!(dui_svg_parent(true, true, true, 2.), BASE);
        assert_eq!(dui_svg_parent(false, false, false, 2.), BASE);
        assert_eq!(dui_svg_parent(false, false, false, 1.), INVALID);
        utf16::write("0");
        assert!(dui_svg_font_size(false).is_nan());
        assert_eq!(dui_svg_font_size(true), 16.);
        utf16::write("12.5px");
        assert_eq!(dui_svg_font_size(false), 12.5);
        for (input, text) in [
            (-0., "0px"),
            (12.5, "12.5px"),
            (1e-6, "0.000001px"),
            (1e-7, "1e-7px"),
            (1e21, "1e+21px"),
            (f64::INFINITY, ""),
        ] {
            assert_eq!(dui_svg_pixels(input), text.len());
            CSS.with_borrow(|css| assert_eq!(String::from_utf16_lossy(css), text));
        }
    }

    #[test]
    fn only_supported_canvas_lengths_are_measured() {
        for (font, expected) in [
            ("italic bold 12pt/1.2 Name", 16.),
            (" .5em/normal a", 8.),
            ("1.25REM Name", 20.),
            ("bold 16px", 16.),
        ] {
            utf16::write(font);
            assert_eq!(dui_measure_canvas_font_size(), expected);
        }
        for font in [
            "0px 13px", "-3pt", "1.px", "12px/", "13%", "foo15px", "1e3px",
        ] {
            assert_eq!(canvas_font(font), None);
        }
        for (letters, expected) in [
            ("normal", 0.),
            ("0", 0.),
            ("-.5em", -7.),
            ("1rem", 16.),
            (" 3PT ", 4.),
        ] {
            utf16::write(letters);
            assert_eq!(dui_canvas_spacing(14.), expected);
        }
        for invalid in ["+1px", "0.0", "1.px", " 1 px", "-2%", "1..2pt"] {
            assert_eq!(spacing(invalid, 14.), None);
        }
    }

    #[test]
    fn relative_attributes_follow_the_inherited_pixel_base() {
        utf16::write(" +125% ");
        assert_eq!(dui_svg_presentation(2.), INHERIT);
        let scale = dui_svg_factor();
        assert_eq!(scale, 2.5);
        assert_eq!(presentation("1rem", scale), (ROOT, 2.5));
        assert_eq!(presentation(".5em", scale), (INHERIT, 1.25));
        assert_eq!(presentation("2.4", scale), (PIXELS, 6.));
        assert_eq!(presentation("2pt", scale).0, INVALID);
        utf16::write("10px");
        assert_eq!(dui_svg_font_base(scale), 25.);
        utf16::write("10%");
        assert!(dui_svg_font_base(scale).is_nan());
        assert!(CODES.contains(&("PIXELS", PIXELS)));
    }
}
