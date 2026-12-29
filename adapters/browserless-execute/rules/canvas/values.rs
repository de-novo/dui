//! State setters receive the result of JavaScript coercion. Unknown values
//! leave the previous drawing state untouched.
use super::super::{TEXT, utf16};

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_length(value: f64, fallback: f64) -> f64 {
    let n = value.trunc();
    if n.is_finite() && n >= 0. {
        n
    } else {
        fallback
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_scalar(length: usize, value: f64) -> bool {
    value.is_finite()
        && TEXT.with_borrow(|buf| match buf.get(..length) {
            Some(b"globalAlpha" | b"colorStop") => (0.0..=1.0).contains(&value),
            Some(b"lineWidth" | b"miterLimit") => value > 0.,
            Some(b"shadowBlur" | b"dash") => value >= 0.,
            Some(b"shadowOffsetX" | b"shadowOffsetY" | b"lineDashOffset") => true,
            _ => false,
        })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_keyword(length: usize) -> bool {
    TEXT.with_borrow(|buf| {
        let Some((field, value)) = buf
            .get(..length)
            .and_then(|b| std::str::from_utf8(b).ok())
            .and_then(|s| s.split_once('\0'))
        else {
            return false;
        };
        match field {
            "globalCompositeOperation" => matches!(
                value,
                "source-over"
                    | "source-in"
                    | "source-out"
                    | "source-atop"
                    | "destination-over"
                    | "destination-in"
                    | "destination-out"
                    | "destination-atop"
                    | "lighter"
                    | "copy"
                    | "xor"
                    | "multiply"
                    | "screen"
                    | "overlay"
                    | "darken"
                    | "lighten"
                    | "color-dodge"
                    | "color-burn"
                    | "hard-light"
                    | "soft-light"
                    | "difference"
                    | "exclusion"
                    | "hue"
                    | "saturation"
                    | "color"
                    | "luminosity"
            ),
            "lineCap" => matches!(value, "butt" | "round" | "square"),
            "lineJoin" => matches!(value, "miter" | "round" | "bevel"),
            "textAlign" => matches!(value, "start" | "end" | "left" | "right" | "center"),
            "textBaseline" => matches!(
                value,
                "top" | "hanging" | "middle" | "alphabetic" | "ideographic" | "bottom"
            ),
            "direction" => matches!(value, "ltr" | "rtl" | "inherit"),
            "imageSmoothingQuality" => matches!(value, "low" | "medium" | "high"),
            "fontKerning" => matches!(value, "auto" | "normal" | "none"),
            "fontStretch" => matches!(
                value,
                "ultra-condensed"
                    | "extra-condensed"
                    | "condensed"
                    | "semi-condensed"
                    | "normal"
                    | "semi-expanded"
                    | "expanded"
                    | "extra-expanded"
                    | "ultra-expanded"
            ),
            "fontVariantCaps" => matches!(
                value,
                "normal"
                    | "small-caps"
                    | "all-small-caps"
                    | "petite-caps"
                    | "all-petite-caps"
                    | "unicase"
                    | "titling-caps"
            ),
            "textRendering" => matches!(
                value,
                "auto" | "optimizeSpeed" | "optimizeLegibility" | "geometricPrecision"
            ),
            "repetition" => matches!(value, "" | "repeat" | "repeat-x" | "repeat-y" | "no-repeat"),
            _ => false,
        }
    })
}

// ECMAScript whitespace includes BOM and excludes NEXT LINE.
fn whitespace(c: &u16) -> bool {
    matches!(c,9..=13|32|160|0x1680|0x2000..=0x200a|0x2028|0x2029|0x202f|0x205f|0x3000|0xfeff)
}
fn one_of(token: &[u16], choices: &[&str]) -> bool {
    choices.iter().any(|s| {
        s.len() == token.len()
            && s.bytes()
                .zip(token)
                .all(|(a, &b)| b < 128 && a.eq_ignore_ascii_case(&(b as u8)))
    })
}
fn size(token: &[u16]) -> bool {
    let mut parts = token.splitn(2, |&c| c == 47);
    let head = parts.next().unwrap_or_default();
    if parts.next().is_some_and(<[u16]>::is_empty) {
        return false;
    }
    if one_of(
        head,
        &[
            "xx-small",
            "x-small",
            "small",
            "medium",
            "large",
            "x-large",
            "xx-large",
            "xxx-large",
            "smaller",
            "larger",
        ],
    ) {
        return true;
    }
    let digit = |v: &&u16| (48..=57).contains(*v);
    let mut n = head.iter().take_while(digit).count();
    if head.get(n) == Some(&46) {
        n += 1;
        let decimals = head[n..].iter().take_while(digit).count();
        if decimals == 0 {
            return false;
        }
        n += decimals;
    }
    n > 0
        && one_of(
            &head[n..],
            &[
                "px", "pt", "pc", "in", "cm", "mm", "q", "rem", "em", "ex", "ch", "lh", "rlh",
                "vw", "vh", "vmin", "vmax", "%",
            ],
        )
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_font() -> bool {
    utf16::read(|units| {
        let mut words = units.split(whitespace).filter(|s| !s.is_empty()).peekable();
        let mut first = true;
        while let Some(word) = words.next() {
            if words.peek().is_none() {
                return first
                    && one_of(
                        word,
                        &[
                            "caption",
                            "icon",
                            "menu",
                            "message-box",
                            "small-caption",
                            "status-bar",
                        ],
                    );
            }
            if size(word) {
                return true;
            }
            first = false;
        }
        false
    })
}
/// An offscreen transfer takes precedence even for an unknown context kind.
/// Codes select throw, unsupported, create and reuse respectively.
#[unsafe(no_mangle)]
pub extern "C" fn dui_canvas_context(transferred: bool, length: usize, empty: bool) -> usize {
    if transferred {
        return 0;
    }
    if !TEXT.with_borrow(|b| b.get(..length) == Some(b"2d")) {
        return 1;
    }
    if empty { 2 } else { 3 }
}
#[test]
fn transfer_precedes_context_selection() {
    TEXT.with_borrow_mut(|v| v[..2].copy_from_slice(b"2d"));
    assert_eq!(dui_canvas_context(true, 0, true), 0);
    assert_eq!(dui_canvas_context(false, 0, true), 1);
    assert_eq!(dui_canvas_context(false, 2, true), 2);
    assert_eq!(dui_canvas_context(false, 2, false), 3);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn font_needs_a_family_except_system_keywords() {
        for (text, valid) in [
            ("MENU", true),
            ("italic .5REM/2\u{feff}serif", true),
            ("12px", false),
            ("12.px serif", false),
            ("px serif", false),
            ("xx-small/ serif", false),
            ("a 1%/b/c x", true),
            ("12px\u{85}x", false),
        ] {
            utf16::write(text);
            assert_eq!(dui_canvas_font(), valid, "{text}");
        }
    }
    #[test]
    fn lengths_truncate_before_fallback() {
        assert!(dui_canvas_length(-0.5, 300.).is_sign_negative());
        assert_eq!(dui_canvas_length(f64::INFINITY, 300.), 300.);
        assert_eq!(dui_canvas_length(1.99, 0.), 1.);
    }
}
