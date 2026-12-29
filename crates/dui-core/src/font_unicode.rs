//! CSS Syntax Level 3 `<urange>#` with CSS Fonts validation for `unicode-range`.

/// A descriptor in source order, including repeated or overlapping ranges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    /// Original item spellings joined with a comma and a space.
    pub serialized: String,
    /// Inclusive code point bounds for each item.
    pub ranges: Vec<(u32, u32)>,
}

impl Parsed {
    /// The CSSOM getter uses code points. The evidence record retains
    /// descriptor spelling, order and duplicates in `serialized`.
    pub fn css_text(&self) -> String {
        use std::fmt::Write;
        let mut result = String::new();
        for &(start, end) in &self.ranges {
            if !result.is_empty() {
                result.push_str(", ");
            }
            let _ = write!(result, "U+{start:X}");
            if start != end {
                let _ = write!(result, "-{end:X}");
            }
        }
        result
    }
}

fn hex(digits: &str) -> Option<u32> {
    // from_str_radix also accepts a leading plus sign.
    if !(1..=6).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(digits, 16).ok()
}

/// Parse one `<urange>` without trimming any whitespace.
pub fn item(value: &str) -> Option<(u32, u32)> {
    let body = value.strip_prefix(['U', 'u'])?.strip_prefix('+')?;
    let (start, end) = if let Some((low, high)) = body.split_once('-') {
        (hex(low)?, hex(high)?)
    } else if body.ends_with('?') {
        if body.len() > 6 {
            return None;
        }
        let digits = body.trim_end_matches('?');
        let prefix = if digits.is_empty() { 0 } else { hex(digits)? };
        // Each trailing question mark spans one full hexadecimal digit.
        let width = 1_u32 << (4 * (body.len() - digits.len()));
        let start = prefix * width;
        (start, start + width - 1)
    } else {
        let point = hex(body)?;
        (point, point)
    };
    (start <= end && end <= 0x10_FFFF).then_some((start, end))
}

// A comment may surround an item or a separator. Never splice digits
// across a comment, or let a comma inside it create a new item.
fn remove_comments(mut text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains("/*") {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut clean = String::with_capacity(text.len());
    while let Some((head, tail)) = text.split_once("/*") {
        clean.push_str(head);
        clean.push(' ');
        text = tail.split_once("*/").map_or("", |(_, rest)| rest);
    }
    clean.push_str(text);
    std::borrow::Cow::Owned(clean)
}

/// Parse a comma-separated descriptor. Any invalid item invalidates the list.
pub fn parse(text: &str) -> Option<Parsed> {
    let mut serialized = String::new();
    let mut ranges = Vec::new();
    for raw in remove_comments(text).split(',') {
        // Rust's ASCII whitespace set matches CSS, excluding vertical tab.
        let value = raw.trim_ascii();
        ranges.push(item(value)?);
        if !serialized.is_empty() {
            serialized.push_str(", ");
        }
        serialized.push_str(value);
    }
    Some(Parsed { serialized, ranges })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cssom_serializes_values_without_coalescing_source_items() {
        let p = parse("u+0041, U+04?, U+41-41, u+a-f, U+1f600").expect("ranges");
        assert_eq!(p.css_text(), "U+41, U+40-4F, U+41, U+A-F, U+1F600");
        assert_eq!(p.serialized, "u+0041, U+04?, U+41-41, u+a-f, U+1f600");
        assert_eq!(
            parse("U+41/*,*/,/**/u+42").expect("comments").css_text(),
            "U+41, U+42"
        );
        assert!(parse("U+4/**/1").is_none());
    }

    #[test]
    fn points_explicit_ranges_and_wildcards() {
        for (value, start, end) in [
            ("U+2013-2014", 0x2013, 0x2014),
            ("U+20-7e", 0x20, 0x7e),
            ("u+1e00-1eff", 0x1e00, 0x1eff),
            ("U+4??", 0x400, 0x4ff),
            ("U+0-10FFFF", 0, 0x10_ffff),
            ("U+0025-00FF", 0x25, 0xff),
            ("U+416", 0x416, 0x416),
            ("U+A5", 0xa5, 0xa5),
            ("U+26", 0x26, 0x26),
            ("U+590-5ff", 0x590, 0x5ff),
            ("U+4E00-9FFF", 0x4e00, 0x9fff),
            ("U+30??", 0x3000, 0x30ff),
            ("U+FF00-FF9F", 0xff00, 0xff9f),
            ("U+abcd", 0xabcd, 0xabcd),
            ("U+10FFFF", 0x10_ffff, 0x10_ffff),
            ("U+1e5f", 0x1e5f, 0x1e5f),
            ("U+4e00-4e05", 0x4e00, 0x4e05),
            ("u+4??", 0x400, 0x4ff),
            ("U+4?", 0x40, 0x4f),
            ("U+???", 0, 0xfff),
            ("U+0???", 0, 0xfff),
            ("U+?????", 0, 0xf_ffff),
            ("U+ff-FF", 0xff, 0xff),
            ("U+00-10ffff", 0, 0x10_ffff),
            ("U+12345", 0x12345, 0x12345),
            ("U+?", 0, 15),
            ("U+10????", 0x10_0000, 0x10_ffff),
            ("u+000000-000000", 0, 0),
            ("U+D800-DFFF", 0xd800, 0xdfff),
        ] {
            assert_eq!(item(value), Some((start, end)), "{value}");
        }
    }

    #[test]
    fn rejects_overflow_reversed_bounds_and_excess_positions() {
        for value in [
            "U+abcde?",
            "U+??????",
            "U+1?????",
            "U+4?????",
            "U+110000",
            "U+123456",
            "U+110000-120000",
            "U+0-110000",
            "U+30-20",
            "U+10FFFF-0",
            "U+7F-0",
            "U+1234567",
            "U+4??????",
            "U+abcde??",
            "U+0-1234567",
            "U+0000000",
            "U+000000?",
            "U+0-0000000",
        ] {
            assert_eq!(item(value), None, "{value}");
        }
    }

    #[test]
    fn rejects_malformed_items() {
        for value in [
            "",
            "U+",
            "U",
            "U+G",
            "U+1-",
            "U+1-G",
            "U+?4",
            "U+4?5",
            "U+4??-500",
            "U+-123",
            "U+1e+5",
            "U+ 123",
            "U+20 -7e",
            "V+20",
            "+20",
            "20",
            "U+20-",
            "u+",
            "U++20",
            "U+1-+2",
            "U+1-2?",
            "U+1-2-3",
            "U+?4?",
            "U+１",
            "U+1, U+2",
            "U+1\t2",
            "U+1-\n2",
            " U+1",
            "U+1 ",
        ] {
            assert_eq!(item(value), None, "{value:?}");
        }
    }

    #[test]
    fn preserves_spelling_and_order() {
        let parsed = parse("U+20-7e,U+a1-a6,U+a8,U+2013-2014,U+2018-201a").expect("valid list");
        assert_eq!(
            parsed.ranges,
            [
                (0x20, 0x7e),
                (0xa1, 0xa6),
                (0xa8, 0xa8),
                (0x2013, 0x2014),
                (0x2018, 0x201a),
            ]
        );
        assert_eq!(
            parsed.serialized,
            "U+20-7e, U+a1-a6, U+a8, U+2013-2014, U+2018-201a"
        );
        let parsed = parse("\ru+00aF\x0c,U+?,u+00aF").expect("duplicate");
        assert_eq!(parsed.serialized, "u+00aF, U+?, u+00aF");
        assert_eq!(parsed.ranges, [(0xaf, 0xaf), (0, 15), (0xaf, 0xaf)]);
    }

    #[test]
    fn trims_only_css_whitespace_at_item_edges() {
        let parsed = parse("  U+20-7e ,\tU+4??\n").expect("CSS whitespace");
        assert_eq!(parsed.ranges, [(0x20, 0x7e), (0x400, 0x4ff)]);
        assert_eq!(parsed.serialized, "U+20-7e, U+4??");
        for space in ['\x0b', '\u{a0}', '\u{2003}', '\u{2028}', '\u{feff}'] {
            assert_eq!(parse(&format!("{space}U+1")), None);
            assert_eq!(parse(&format!("U+1{space},U+2")), None);
        }
    }

    #[test]
    fn rejects_entire_list_for_empty_or_invalid_items() {
        for text in [
            "",
            " ",
            "U+20,",
            "U+20,,U+30",
            ",U+30",
            "U+20, \r ,U+30",
            "U+20-7e,U+110000",
            "U+30-20,U+20-7e",
            "U+1,U+ 2,U+3",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }
}
