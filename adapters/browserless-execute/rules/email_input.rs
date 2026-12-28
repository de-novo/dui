//! Email input values are DOM strings. Keep every non-removed UTF-16 unit,
//! including isolated surrogates, when trimming or switching modes.
//! https://html.spec.whatwg.org/multipage/input.html#email-state-(type%3Demail)
//! https://infra.spec.whatwg.org/#split-on-commas

use super::utf16;

const COMMA: u16 = b',' as u16;

fn alphanumeric(unit: u16) -> bool {
    u8::try_from(unit).is_ok_and(|c| c.is_ascii_alphanumeric())
}

fn label(units: &[u16]) -> bool {
    (1..=63).contains(&units.len())
        && alphanumeric(units[0])
        && alphanumeric(units[units.len() - 1])
        && units
            .iter()
            .all(|&c| c == u16::from(b'-') || alphanumeric(c))
}

fn address(units: &[u16]) -> bool {
    let Some(at) = units.iter().position(|&c| c == u16::from(b'@')) else {
        return false;
    };
    // The HTML local part permits dots anywhere. The domain is a list of
    // nonempty ASCII labels with no leading or trailing hyphen.
    at != 0
        && units[..at].iter().all(|&c| {
            alphanumeric(c) || u8::try_from(c).is_ok_and(|b| b".!#$%&'*+/=?^_`{|}~-".contains(&b))
        })
        && units[at + 1..].split(|&c| c == u16::from(b'.')).all(label)
}

fn valid(value: &[u16], multiple: bool) -> bool {
    // Empty controls have a separate required flag. Inside a list, preserve
    // the final empty address seen by browsers even where Infra's loop stops.
    value.is_empty()
        || if multiple {
            value.split(|&c| c == COMMA).all(address)
        } else {
            address(value)
        }
}

// Compact in place. A pending run of ASCII whitespace belongs to the member
// only when a later non-space code unit arrives before its ending comma.
fn sanitize(units: &mut [u16], multiple: bool) -> usize {
    let (mut start, mut written, mut end) = (0, 0, 0);
    for read in 0..units.len() {
        let unit = units[read];
        if matches!(unit, 0x0a | 0x0d) {
            continue;
        }
        if multiple && unit == COMMA {
            units[end] = COMMA;
            end += 1;
            written = end;
            start = end;
            continue;
        }
        let space = matches!(unit, 0x09 | 0x0c | 0x20);
        if !space || written > start {
            units[written] = unit;
            written += 1;
            if !space {
                end = written;
            }
        }
    }
    end
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_email_valid(multiple: bool) -> bool {
    utf16::read(|value| valid(value, multiple))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_email_sanitize(multiple: bool) -> usize {
    utf16::edit(|value| sanitize(value, multiple))
}

// The HTML attribute change steps sanitize the live value without a value
// setter. In particular, the dirty value flag stays false during parsing.
#[unsafe(no_mangle)]
pub extern "C" fn dui_email_resanitize(was_multiple: bool, multiple: bool, email: bool) -> bool {
    email && was_multiple != multiple
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(value: &str, multiple: bool, result: &str, expected: bool) {
        utf16::write(value);
        let length = dui_email_sanitize(multiple);
        utf16::read(|units| {
            assert!(units[..length].iter().copied().eq(result.encode_utf16()));
        });
        utf16::write(result);
        assert_eq!(dui_email_valid(multiple), expected, "{value:?}");
        assert_eq!(dui_email_sanitize(multiple), length);
    }

    #[test]
    fn empty_controls_and_missing_members_have_different_outcomes() {
        for mode in [false, true] {
            check(" \r\n\t\u{c}", mode, "", true);
            check("a@b,", mode, "a@b,", false);
            check(" a\n@\rb ", mode, "a@b", true);
            check("a @b", mode, "a @b", false);
            check("\u{a0}a@b", mode, "\u{a0}a@b", false);
            check(
                "a@b , c@d",
                mode,
                if mode { "a@b,c@d" } else { "a@b , c@d" },
                mode,
            );
        }
        check("  , a@b , \u{c} , c@d ,   ", true, ",a@b,,c@d,", false);
        check("a@b, a@b", true, "a@b,a@b", true);
        check("a@b\u{ff0c}x@y", true, "a@b\u{ff0c}x@y", false);
    }

    #[test]
    fn labels_and_local_part_follow_the_html_grammar() {
        for token in [
            ".@0",
            "..@a-b.C0",
            "a..b.@localhost",
            "!#$%&'*+/=?^_`{|}~-@0.1",
        ] {
            check(token, false, token, true);
        }
        for token in [
            "@", "@b", "a@", "a@@d", "a@-b", "a@c-", "x@a..b", "x@a.", "x@.a", "a@b_c", "a:b@z",
            "a@b\u{b}", "x@é", "é@q",
        ] {
            check(token, false, token, false);
        }
        for n in [62, 63, 64] {
            let label = "z".repeat(n);
            let value = format!("a@{label}.b.{label}");
            check(&value, false, &value, n <= 63);
        }
    }

    #[test]
    fn long_lists_are_not_truncated_or_repaired() {
        let values = "a@b,".repeat(8000);
        check(&values, true, &values, false);
        let ok = format!("{values}c@d");
        check(&ok, true, &ok, true);
        let mut raw = [0xd800, 0x20, COMMA, 0x0a, 0xdc01, 0x09];
        let len = sanitize(&mut raw, true);
        assert_eq!(&raw[..len], &[0xd800, COMMA, 0xdc01]);
        assert!(!valid(&raw[..len], true));
    }

    #[test]
    fn only_email_mode_changes_require_a_sanitization_pass() {
        for before in [false, true] {
            assert!(dui_email_resanitize(before, !before, true));
            assert!(!dui_email_resanitize(before, !before, false));
            assert!(!dui_email_resanitize(before, before, true));
        }
    }
}
