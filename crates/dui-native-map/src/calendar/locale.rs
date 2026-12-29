//! Unicode CLDR 47 supplemental/weekData/minDays and the short time
//! patterns from main/*.xml. Keep the recorded data independent of the
//! host's Intl version. https://github.com/unicode-org/cldr/tree/release-47/common
use super::*;
const FOUR: &[&str] = &[
    "AD", "AT", "AX", "BE", "BG", "CH", "CZ", "DE", "DK", "EE", "ES", "FI", "FJ", "FO", "FR", "GB",
    "GF", "GG", "GI", "GP", "GR", "HU", "IE", "IM", "IS", "IT", "JE", "LI", "LT", "LU", "MC", "MQ",
    "NL", "NO", "PL", "PT", "RE", "RU", "SE", "SJ", "SK", "SM", "VA",
];
const NARROW: &[&str] = &[
    "af", "agq", "ak", "asa", "ast", "az", "bas", "be", "bem", "bez", "blo", "br", "bs", "ca",
    "ceb", "cgg", "cs", "csw", "cv", "cy", "da", "dav", "de", "dje", "dsb", "dua", "dyo", "ebu",
    "el", "en", "es", "et", "eu", "ewo", "fi", "fil", "fo", "fr", "fy", "ga", "gaa", "gl", "guz",
    "ha", "haw", "hr", "hsb", "hu", "ia", "id", "is", "it", "jmc", "jv", "kab", "kam", "kde",
    "kea", "kgp", "ki", "kk", "kln", "ksb", "ksf", "ksh", "kxv", "ky", "lag", "lb", "lg", "lkt",
    "ln", "lt", "lu", "luo", "luy", "lv", "mas", "mer", "mg", "mgh", "mi", "mk", "mn", "ms", "mt",
    "mua", "naq", "nb", "nd", "nds", "nmg", "nn", "no", "nso", "nus", "nyn", "oc", "om", "os",
    "pcm", "pl", "prg", "pt", "qu", "rm", "rn", "ro", "rof", "ru", "rw", "rwk", "sah", "saq",
    "sbp", "se", "sk", "sl", "smn", "sn", "so", "sq", "sr", "st", "su", "sv", "sw", "teo", "tg",
    "tk", "tn", "to", "tok", "tr", "tt", "twq", "tzm", "uk", "uz", "vi", "vun", "wae", "wo", "xh",
    "xog", "yav", "yo", "yrl", "za", "zu",
];

pub(super) fn minimum(region: &str) -> f64 {
    if FOUR.contains(&region) { 4. } else { 1. }
}

fn js_space(c: char) -> bool {
    c == '\u{feff}' || c != '\u{85}' && c.is_whitespace()
}
fn space(part: Option<&F>) -> bool {
    part.is_some_and(|p| {
        p.string("type") == Some("literal")
            && p.string("value").is_some_and(|v| v.chars().all(js_space))
    })
}

pub(super) fn normalized(parts: &[F], language: &str) -> Vec<F> {
    if !NARROW.contains(&language) {
        return parts.to_vec();
    }
    let period = |i| parts.get(i).and_then(|v: &F| v.string("type")) == Some("dayPeriod");
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut copy = p.clone();
            if space(Some(p))
                && (period(i + 1)
                    || i > 0
                        && period(i - 1)
                        && !space(i.checked_sub(2).and_then(|j| parts.get(j))))
            {
                copy.put("value", text("\u{202f}"));
            }
            copy
        })
        .collect()
}

pub(super) fn written(v: &F) -> Option<F> {
    if let Some(join) = v.string("join") {
        let mut s = v
            .field("parts")?
            .items()
            .iter()
            .filter(|item| item.string("type") != Some("literal"))
            .filter_map(|item| item.string("value"))
            .collect::<Vec<_>>()
            .join(join);
        if !yes(v, "narrow") {
            s = s.replace('\u{202f}', " ");
        }
        return Some(text(&s));
    }
    let parts = normalized(v.field("parts")?.items(), v.string("language")?);
    let mut out = String::new();
    for part in parts {
        out.push_str(part.string("value")?);
    }
    if !yes(v, "narrow") {
        out = out.replace('\u{202f}', " ");
    }
    Some(text(&out))
}

// Thursday was the epoch weekday. The fourth day is the first Sunday.
pub(super) fn weekdays(v: &F) -> Option<F> {
    let start = n(v, "start")?;
    let count = v
        .at("letters")
        .field(v.string("language")?)
        .and_then(F::number);
    let form = if count.is_some_and(|value| value != 0.) {
        "short"
    } else {
        v.string("weekday").unwrap_or("narrow")
    };
    let dates = (0..7)
        .map(|day| num((3. + start + f64::from(day)) * DAY))
        .collect();
    let mut out = F::object([("weekday", text(form)), ("dates", F::List(dates))]);
    put(&mut out, "count", count);
    Some(out)
}

// Check the literal separators supplied by Intl and consume ASCII digits
// in the order it supplied. Date.UTC would map years below 100 into 1900.
pub(super) fn entered(v: &F) -> Option<F> {
    let mut s = v.string("text")?.trim_matches(js_space);
    let mut fields = F::object([]);
    for part in v.field("parts")?.items() {
        let key = part.string("type")?;
        if key == "literal" {
            s = s.strip_prefix(part.string("value")?)?;
        } else {
            let size = s.bytes().take_while(u8::is_ascii_digit).count();
            let (digits, rest) = s.split_at(size);
            fields.put(key, num(digits.parse().ok()?));
            s = rest;
        }
    }
    let year = n(&fields, "year")?;
    let month = n(&fields, "month")?;
    let day = n(&fields, "day")?;
    if !s.is_empty() || !(1. ..=275760.).contains(&year) || !(1. ..=12.).contains(&month) {
        return None;
    }
    let leap = year % 4. == 0. && (year % 100. != 0. || year % 400. == 0.);
    let limit = if month == 2. {
        if leap { 29. } else { 28. }
    } else if [4., 6., 9., 11.].contains(&month) {
        30.
    } else {
        31.
    };
    if !(1. ..=limit).contains(&day) || year == 275760. && (month > 9. || month == 9. && day > 13.)
    {
        return None;
    }
    Some(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regional_weeks() {
        assert_eq!(["US", "DE", "KR", "GB"].map(minimum), [1., 4., 1., 4.]);
    }
    #[test]
    fn period_can_precede_or_follow_the_time() {
        let literal = |v| F::object([("type", text("literal")), ("value", text(v))]);
        let am = F::object([("type", text("dayPeriod")), ("value", text("AM"))]);
        let parts = [literal("12:00"), literal(" "), am.clone()];
        assert_eq!(
            normalized(&parts, "en")[1].string("value"),
            Some("\u{202f}")
        );
        assert_eq!(normalized(&parts, "hi"), parts);
        let tr = [am.clone(), literal(" "), literal("12:00")];
        assert_eq!(normalized(&tr, "tr")[1].string("value"), Some("\u{202f}"));
        let range = [literal(" "), am, literal(" ")];
        assert_eq!(normalized(&range, "en")[2].string("value"), Some(" "));
    }
}
