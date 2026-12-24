//! SMIL clock values and offsets (SMIL 3.0 Timing and Synchronization §5.4.1, SVG Animations 2
//! §2.4): `02:30:03`, `50:00.10`, `3.2h`, `45min`, `30s`, `5ms`, and a plain number of seconds.

/// The milliseconds of a clock value.
pub(super) fn clock_ms(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.contains(':') {
        let parts: Vec<&str> = text.split(':').collect();
        let (hours, minutes, seconds) = match parts.as_slice() {
            [hours, minutes, seconds] => (whole(hours)?, sixty(minutes)?, seconds_of(seconds)?),
            [minutes, seconds] => (0.0, sixty(minutes)?, seconds_of(seconds)?),
            _ => return None,
        };
        return Some(((hours * 60.0 + minutes) * 60.0 + seconds) * 1000.0);
    }
    const UNITS: [(&str, f64); 4] = [
        ("ms", 1.0),
        ("min", 60_000.0),
        ("h", 3_600_000.0),
        ("s", 1000.0),
    ];
    for (unit, scale) in UNITS {
        if let Some(number) = text.strip_suffix(unit) {
            return decimal(number).map(|value| value * scale);
        }
    }
    decimal(text).map(|value| value * 1000.0)
}

/// The milliseconds of an offset value: a clock value with an optional sign.
pub(super) fn offset_ms(text: &str) -> Option<f64> {
    let text = text.trim();
    if let Some(rest) = text.strip_prefix('-') {
        return clock_ms(rest).map(|ms| -ms);
    }
    clock_ms(text.strip_prefix('+').unwrap_or(text))
}

/// Digits with an optional fraction.
fn decimal(text: &str) -> Option<f64> {
    let (whole_part, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    (digits(whole_part) && digits(fraction))
        .then(|| text.parse().ok())
        .flatten()
}

fn whole(text: &str) -> Option<f64> {
    (!text.contains('.')).then(|| decimal(text)).flatten()
}

/// Two digits below 60, as minutes are in a clock value.
fn sixty(text: &str) -> Option<f64> {
    (text.len() == 2)
        .then(|| whole(text))
        .flatten()
        .filter(|value| *value < 60.0)
}

/// Seconds of a clock value: two digits below 60 and an optional fraction.
fn seconds_of(text: &str) -> Option<f64> {
    let (head, _) = text.split_once('.').unwrap_or((text, ""));
    (head.len() == 2)
        .then(|| decimal(text))
        .flatten()
        .filter(|value| *value < 60.0)
}

#[cfg(test)]
mod tests {
    use super::{clock_ms, offset_ms};

    #[test]
    fn clock_values_have_their_milliseconds() {
        assert_eq!(clock_ms("02:30:03"), Some(9_003_000.0));
        assert_eq!(clock_ms("50:00.10"), Some(3_000_100.0));
        assert_eq!(clock_ms("3.2h"), Some(11_520_000.0));
        assert_eq!(clock_ms("45min"), Some(2_700_000.0));
        assert_eq!(clock_ms("30s"), Some(30_000.0));
        assert_eq!(clock_ms("5ms"), Some(5.0));
        assert_eq!(clock_ms("12.467"), Some(12_467.0));
        assert_eq!(offset_ms("-1.5s"), Some(-1500.0));
        assert_eq!(offset_ms("+2s"), Some(2000.0));
    }

    #[test]
    fn other_texts_are_no_clock_values() {
        for text in [
            "",
            "1x",
            "60:00",
            "1:2",
            "-1s",
            ".5s",
            "indefinite",
            "click",
        ] {
            assert_eq!(clock_ms(text), None, "{text}");
        }
    }
}
