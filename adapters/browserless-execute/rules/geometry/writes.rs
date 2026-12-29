//! A report can associate a write with read order. It cannot prove data flow.
use super::{PROPERTIES, SAVE, SKIP, TRUNCATED, VALUE, WRITES, utf16};

fn space(ch: char) -> bool {
    (ch.is_whitespace() && ch != '\u{85}') || ch == '\u{feff}'
}

fn length(input: &str) -> bool {
    let value = input.strip_prefix(['+', '-']).unwrap_or(input);
    let Some(unit) = value
        .strip_prefix("nan")
        .or_else(|| value.strip_prefix("infinity"))
    else {
        return false;
    };
    ["px", "rem", "em", "vh", "vw", "%"]
        .into_iter()
        .any(|suffix| {
            unit.strip_prefix(suffix).is_some_and(|rest| {
                rest.chars()
                    .next()
                    .is_none_or(|ch| space(ch) || matches!(ch, ',' | ')'))
            })
        })
}

fn has_length(value: &[u16]) -> bool {
    let value = String::from_utf16_lossy(value).to_ascii_lowercase();
    if value.contains(['"', '\'', '\\', '/']) {
        return false;
    }
    let mut boundary = true;
    for (at, ch) in value.char_indices() {
        if boundary && length(&value[at..]) {
            return true;
        }
        boundary = space(ch) || matches!(ch, ',' | '(');
    }
    false
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dimension_candidate(property: u32, value: u32) -> bool {
    (2..=PROPERTIES).contains(&property) && value <= VALUE
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_dimension_write(name_length: usize, count: u32) -> u32 {
    utf16::read(|units| {
        let Some((name, value)) = units.split_at_checked(name_length) else {
            return SKIP;
        };
        if !dui_dimension_candidate(name_length as u32, value.len() as u32)
            || !name.starts_with(&[45, 45])
            || !has_length(value)
        {
            SKIP
        } else if count >= WRITES {
            TRUNCATED
        } else {
            SAVE
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundaries_signs_and_quoted_text() {
        for value in [
            "NaNpx",
            "-infinityem)",
            "calc(+NaNrem, 1px)",
            "0,NaNvh,",
            "\u{feff}NANvw",
            "NaN%\u{a0}",
        ] {
            utf16::write(&format!("--a{value}"));
            assert_eq!(dui_dimension_write(3, 31), SAVE, "{value}");
            assert_eq!(dui_dimension_write(3, 32), TRUNCATED);
        }
        for value in [
            "NaN",
            "'NaNpx'",
            "NaNpx / 2",
            "xy-NaNpx",
            "NaNpx(",
            ")NaNpx",
            "NaNpxz",
            "\u{85}NaN%",
            "nanfr",
            "nanvh\\",
        ] {
            utf16::write(&format!("--a{value}"));
            assert_eq!(dui_dimension_write(3, 0), SKIP, "{value}");
        }
        utf16::write("topNaNpx");
        assert_eq!(dui_dimension_write(3, 0), SKIP);
        assert_eq!(dui_dimension_write(200, 0), SKIP);
        assert!(dui_dimension_candidate(128, 2048));
        assert!(!dui_dimension_candidate(129, 2048));
        assert!(!dui_dimension_candidate(128, 2049));
    }
}
