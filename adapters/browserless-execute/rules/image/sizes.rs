//! Source sizes for width-descriptor image candidates.

fn ascii_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c')
}

// ECMAScript trim and media feature whitespace also include the BOM, but exclude NEL.
fn space(c: char) -> bool {
    c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}')
}

fn strip_comments(mut input: &str) -> String {
    let mut out = String::new();
    while let Some((before, comment)) = input.split_once("/*") {
        let Some((_, rest)) = comment.split_once("*/") else {
            break;
        };
        out.push_str(before);
        out.push(' ');
        input = rest;
    }
    out.push_str(input);
    out
}

fn top_level(separator: fn(char) -> bool) -> impl FnMut(char) -> bool {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    move |c| {
        if let Some(end) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == end {
                quote = None;
            }
            return false;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => return depth == 0 && separator(c),
        }
        false
    }
}

enum Length {
    Invalid,
    Unknown,
    Known(f64),
}

fn length(text: &str, width: f64, height: f64) -> Length {
    use Length::{Invalid, Known, Unknown};
    let text = text.trim_matches(space);
    if let Some((name, body)) = text.split_once('(') {
        return if body.ends_with(')')
            && matches!(
                name.to_ascii_lowercase().as_str(),
                "calc" | "min" | "max" | "clamp" | "round" | "mod" | "rem"
            ) {
            Unknown
        } else {
            Invalid
        };
    }
    let number = text.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let Ok(value) = number.parse::<f64>() else {
        return Invalid;
    };
    if !value.is_finite() || value < 0.0 {
        return Invalid;
    }
    let unit = text[number.len()..].to_ascii_lowercase();
    Known(match unit.as_str() {
        "" if value == 0.0 => 0.0,
        "px" => value,
        "in" => value * 96.0,
        "cm" => value * (96.0 / 2.54),
        "mm" => value * (96.0 / 25.4),
        "q" => value * (96.0 / 101.6),
        "pt" => value * (96.0 / 72.0),
        "pc" => value * 16.0,
        "vw" => value * width / 100.0,
        "vh" => value * height / 100.0,
        "vmin" => value * width.min(height) / 100.0,
        "vmax" => value * width.max(height) / 100.0,
        "cap" | "ch" | "em" | "ex" | "ic" | "lh" | "rem" | "rlh" | "vi" | "vb" | "svw" | "svh"
        | "svi" | "svb" | "svmin" | "svmax" | "lvw" | "lvh" | "lvi" | "lvb" | "lvmin" | "lvmax"
        | "dvw" | "dvh" | "dvi" | "dvb" | "dvmin" | "dvmax" | "cqw" | "cqh" | "cqi" | "cqb"
        | "cqmin" | "cqmax" => return Unknown,
        _ => return Invalid,
    })
}

fn keyword<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let (prefix, rest) = text.split_at_checked(word.len())?;
    (prefix.eq_ignore_ascii_case(word)
        && !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
    .then_some(rest)
}

fn media(mut text: &str, width: f64, height: f64) -> Option<bool> {
    let negate = keyword(text, "not");
    if let Some(rest) = negate {
        text = rest.trim_start_matches(space);
    }
    let mut result = true;
    while !text.is_empty() {
        let (feature, rest) = text.strip_prefix('(')?.split_once(')')?;
        let (name, value) = feature.split_once(':')?;
        let name = name.trim_matches(space).to_ascii_lowercase();
        let axis = name
            .strip_prefix("min-")
            .or_else(|| name.strip_prefix("max-"))
            .unwrap_or(&name);
        let actual = match axis {
            "width" | "device-width" => width,
            "height" | "device-height" => height,
            _ => return None,
        };
        let Length::Known(expected) = length(value, width, height) else {
            return None;
        };
        result &= if name.starts_with("min-") {
            actual >= expected
        } else if name.starts_with("max-") {
            actual <= expected
        } else {
            actual == expected
        };
        text = rest.trim_start_matches(ascii_space);
        if !text.is_empty() {
            text = keyword(text, "and")?.trim_start_matches(ascii_space);
        }
    }
    Some(result ^ negate.is_some())
}

/// Invalid entries fall through. An unresolved condition or selected length returns None.
pub fn resolve(sizes: &str, width: f64, height: f64, connected: bool) -> Option<f64> {
    let list = strip_comments(sizes);
    for (index, raw) in list.split(top_level(|c| c == ',')).enumerate() {
        let entry = raw.trim_matches(space);
        if entry.is_empty() {
            continue;
        }
        if entry.eq_ignore_ascii_case("auto") {
            if index == 0 && !connected {
                continue;
            }
            return None;
        }
        // Scan forward so escapes, quoted strings and nested functions
        // update the tokenizer before it sees a possible separator.
        let mut start = 0;
        for (index, _) in entry.match_indices(top_level(ascii_space)) {
            start = index + 1;
        }
        let (condition, value) = entry.split_at(start);
        let size = match length(value, width, height) {
            Length::Invalid => continue,
            Length::Unknown => None,
            Length::Known(px) => Some(px),
        };
        let condition = condition.trim_matches(space);
        if condition.is_empty() || media(condition, width, height)? {
            return size;
        }
    }
    Some(width)
}

#[cfg(test)]
mod tests {
    use super::resolve;

    fn size(text: &str) -> Option<f64> {
        resolve(text, 800.0, 600.0, true)
    }

    #[test]
    fn defaults_and_auto() {
        for text in ["", " , , ", "bad, 10%, 3", "/* missing */"] {
            assert_eq!(size(text), Some(800.0));
        }
        assert_eq!(size("AUTO, 2px"), None);
        assert_eq!(resolve("auto, 2px", 8.0, 6.0, false), Some(2.0));
        assert_eq!(resolve(",auto, 2px", 8.0, 6.0, false), None);
    }

    #[test]
    fn numeric_forms_and_units() {
        for (text, px) in [
            ("+.5e2PX", 50.0),
            ("1.E+1px", 10.0),
            ("-0", 0.0),
            ("1in", 96.0),
            ("2.54cm", 96.0),
            ("25.4mm", 96.0),
            ("101.6Q", 96.0),
            ("72pt", 96.0),
            ("6pc", 96.0),
            ("10vw", 80.0),
            ("10vh", 60.0),
            ("10vmin", 60.0),
            ("10vmax", 80.0),
        ] {
            assert!(size(text).is_some_and(|n| (n - px).abs() < 1e-10), "{text}");
        }
        assert_eq!(size("1e999px, -2px, 1e+px, 1_0px, .px, 4px"), Some(4.0));
        for text in ["1em, 2px", "0cqi", "2lvmax", "1dvw", "MIN(1px, 2px)"] {
            assert_eq!(size(text), None);
        }
    }

    #[test]
    fn list_boundaries() {
        assert_eq!(size("(width: 800px) calc(1px + 2px), 3px"), None);
        assert_eq!(size("calc(1px + 2px), 3px"), None);
        assert_eq!(size(r#""a\", 1px, b", 'x, y', 3px"#), Some(3.0));
        assert_eq!(size("x((a), 1px, b)), 4px"), Some(4.0));
        assert_eq!(size("(width:800px)/*,*/5px"), Some(5.0));
        assert_eq!(size("/* open, 6px"), Some(6.0));
        assert_eq!(size("\u{feff}7px\u{a0}"), Some(7.0));
    }

    #[test]
    fn media_and_fallback_order() {
        assert_eq!(
            size("NOT(min-device-width:801px) AND (height:600px) 3px"),
            Some(3.0)
        );
        assert_eq!(size("(max-height:599px) calc(1px + 2px), 4px"), Some(4.0));
        assert_eq!(size("(orientation:portrait) invalid, 5px"), Some(5.0));
        assert_eq!(size("(width:1px) and (height:2em) 6px, 7px"), None);
        assert_eq!(size("(width:800px) or (height:1px) 8px"), None);
        assert_eq!(size("(width:800px) and 9px"), Some(9.0));
    }
}
