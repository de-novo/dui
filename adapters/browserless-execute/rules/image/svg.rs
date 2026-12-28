//! Bounded SVG header evidence from the first element only.

use super::common::svg as sizing;

const LIMIT: usize = 65_536;

// ECMAScript whitespace includes the BOM and excludes NEXT LINE.
fn space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

fn after_doctype(text: &str) -> Option<&str> {
    let mut quote = None;
    let mut subset = false;
    for (i, c) in text.char_indices() {
        if let Some(end) = quote {
            if c == end {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '[' => subset = true,
                ']' => subset = false,
                '>' if !subset => return Some(&text[i + 1..]),
                _ => {}
            }
        }
    }
    None
}

fn root(mut text: &str) -> Option<(&str, &str)> {
    loop {
        text = text.trim_start_matches(space);
        if let Some(rest) = text.strip_prefix("<?") {
            text = rest.split_once("?>")?.1;
        } else if let Some(rest) = text.strip_prefix("<!--") {
            text = rest.split_once("-->")?.1;
        } else if let Some(rest) = text.strip_prefix("<!DOCTYPE") {
            text = after_doctype(rest)?;
        } else {
            break;
        }
    }
    let name = text.strip_prefix('<')?;
    let end = name.find(|c| space(c) || matches!(c, '/' | '>'))?;
    let tag = &name[..end];
    if tag != "svg" {
        let prefix = tag.strip_suffix(":svg")?;
        if prefix.is_empty()
            || !prefix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        {
            return None;
        }
    }
    Some((tag, &name[end..]))
}

fn attribute(text: &str) -> Option<(&str, &str, &str)> {
    let start = text.strip_prefix(space)?.trim_start_matches(space);
    let end = start.find(|c| space(c) || matches!(c, '=' | '/' | '>' | '"' | '\'' | '<'))?;
    if end == 0 {
        return None;
    }
    let quoted = start[end..]
        .trim_start_matches(space)
        .strip_prefix('=')?
        .trim_start_matches(space);
    let quote = quoted.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let (value, rest) = quoted[1..].split_once(quote)?;
    Some((&start[..end], value, rest))
}

fn length(value: &str) -> Option<f64> {
    let value = value.trim_matches(space);
    let number = match value.as_bytes() {
        [.., b'p' | b'P', b'x' | b'X'] => value[..value.len() - 2].trim_end_matches(space),
        _ => value,
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((whole, fraction)) = number.split_once('.') {
        if !digits(whole) || !digits(fraction) {
            return None;
        }
    } else if !digits(number) {
        return None;
    }
    number.parse().ok().filter(|n| *n > 0.0)
}

// Number() also accepts unsigned binary, octal and hexadecimal literals.
fn number(s: &str) -> Option<f64> {
    if s.is_empty() {
        return Some(0.0);
    }
    let bits = match s.as_bytes() {
        [b'0', b'x' | b'X', _, ..] => 4,
        [b'0', b'o' | b'O', _, ..] => 3,
        [b'0', b'b' | b'B', _, ..] => 1,
        _ => return s.parse::<f64>().ok().filter(|n| n.is_finite()),
    };
    // Keep guard bits and a sticky low bit for a single rounding to f64.
    let mut mantissa = 0_u64;
    let mut shift = 0;
    for c in s[2..].chars() {
        let digit = c.to_digit(1 << bits)?;
        if mantissa < 1 << 60 {
            mantissa = (mantissa << bits) | u64::from(digit);
        } else {
            mantissa |= u64::from(digit != 0);
            shift += bits;
        }
    }
    let n = mantissa as f64 * 2_f64.powi(shift);
    n.is_finite().then_some(n)
}

fn view_box(value: &str) -> Option<(f64, f64)> {
    let separator = |c| space(c) || c == ',';
    let mut rest = value.trim_matches(space);
    for _ in 0..2 {
        let i = rest.find(separator)?;
        number(&rest[..i])?;
        rest = rest[i..].trim_start_matches(separator);
    }
    let i = rest.find(separator)?;
    let width = number(&rest[..i])?;
    let height = number(rest[i..].trim_start_matches(separator))?;
    (width > 0.0 && height > 0.0).then_some((width, height))
}

/// A percentage or auto has no intrinsic length. Leave relative lengths
/// unresolved when their environment is not available.
fn axis(raw: Option<&str>, density: f64) -> Option<Option<f64>> {
    let Some(raw) = raw.map(str::trim) else {
        return Some(None);
    };
    if raw.eq_ignore_ascii_case("auto")
        || raw
            .strip_suffix('%')
            .is_some_and(|n| n.parse::<f64>().is_ok_and(|v| v.is_finite() && v >= 0.))
    {
        return Some(None);
    }
    let length = sizing::absolute_length_px(raw)? / density;
    length.is_finite().then_some(Some(length))
}

/// Read the first SVG element. Density corrects its natural lengths before
/// resolving a missing side. The default containing rectangle stays in CSS px.
pub fn dimensions(bytes: &[u8], density: f64) -> Option<(f64, f64)> {
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(LIMIT)]);
    let (tag, mut rest) = root(&text)?;
    let (mut width, mut height, mut bounds) = (None, None, None);
    let mut svg_namespace = false;
    while let Some((name, value, tail)) = attribute(rest) {
        match name {
            "width" => width = Some(value),
            "height" => height = Some(value),
            "viewBox" => bounds = Some(value),
            "xmlns" if tag == "svg" => svg_namespace = value == "http://www.w3.org/2000/svg",
            _ if name
                .strip_prefix("xmlns:")
                .is_some_and(|p| Some(p) == tag.strip_suffix(":svg")) =>
            {
                svg_namespace = value == "http://www.w3.org/2000/svg";
            }
            _ => {}
        }
        rest = tail;
    }
    let end = rest.trim_start_matches(space);
    if svg_namespace && (end.starts_with('>') || end.starts_with("/>")) {
        let w = axis(width, density)?;
        let h = axis(height, density)?;
        let ratio = match bounds {
            Some(v) if w.is_none() || h.is_none() => {
                let (x, y) = view_box(v)?;
                Some(x / y)
            }
            _ => None,
        };
        let (w, h) = if let (None, None, Some(r)) = (w, h, ratio) {
            sizing::fit_default(r)?
        } else {
            sizing::intrinsic_size(w, h, ratio)?
        };
        return Some((w.round(), h.round()));
    }
    // Header fragments can provide an explicit pair but cannot establish
    // the default viewport of a complete image.
    width
        .and_then(length)
        .zip(height.and_then(length))
        .or_else(|| bounds.and_then(view_box))
        .map(|(w, h)| (w / density, h / density))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(text: &str) -> Option<(f64, f64)> {
        dimensions(text.as_bytes(), 1.)
    }

    #[test]
    fn root_attributes() {
        for text in [
            r#"<svg width="24px" height="16"></svg>"#,
            r#"<svg aria-label="a > b, width='7'" width='24' height = "16"/>"#,
            r#"<?xml version="1.0"?>
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "svg11.dtd" [<!ENTITY a "b>c">]>
<!-- <svg width="1" height="1"> -->
<svg:svg xmlns:svg="http://www.w3.org/2000/svg" width="24" height="16"/>"#,
            "\u{feff}<!DOCTYPE svg SYSTEM 'a>b' [<!ENTITY a ']>'>]><a-1.b_:svg width='24' height='16'/>",
        ] {
            assert_eq!(size(text), Some((24.0, 16.0)), "{text}");
        }
        assert_eq!(
            size(r#"<svg stroke-width="2" width="24" height="24"></svg>"#),
            Some((24.0, 24.0))
        );
    }

    #[test]
    fn no_nested_or_implied_evidence() {
        for text in [
            "<svg><svg width='10' height='10'/></svg>",
            "<html><svg width='10' height='10'></svg></html>",
            "<svgish width='1' height='2'>",
            "<:svg width='1' height='2'>",
            "<a:b:svg width='1' height='2'>",
            "<SVG width='1' height='2'>",
            "<svg width='1'height='2'>",
            "<svg broken width='1' height='2'>",
            "<svg width=1 height='2'>",
            "<svg x:width='1' data-height='2' viewbox='0 0 1 2'>",
            "<!-- <svg width='1' height='2'>",
            "<?xml <svg width='1' height='2'>",
            "<!DOCTYPE svg [<svg width='1' height='2'>",
            "\u{85}<svg width='1' height='2'>",
        ] {
            assert_eq!(size(text), None, "{text}");
        }
    }

    #[test]
    fn lengths_and_precedence() {
        assert_eq!(
            size("<svg\u{a0}width='1' width = ' 2.5 PX ' height='0.25px' viewBox='0 0 3 4'>"),
            Some((2.5, 0.25))
        );
        for bad in ["0", "-1", "+1", "1.", ".5", "1e2", "1em", "1 px px", "1 2"] {
            assert_eq!(
                size(&format!("<svg width='{bad}' height='2'>")),
                None,
                "{bad}"
            );
        }
    }

    #[test]
    fn fallback_pair() {
        for text in [
            "<svg width='100%' viewBox='0 0 48 32'></svg>",
            "<svg data-height='9' stroke-width='2' viewBox='0 0 48 32'></svg>",
            "<svg width='5' height='0' viewBox=' -1,.5,, 4.8e1\u{2028}+32 '>",
            "<svg viewBox='0b1 0o7 0x30 32'>",
            "<svg viewBox=',0 48 32'>",
        ] {
            assert_eq!(size(text), Some((48.0, 32.0)), "{text}");
        }
        for bad in [
            "0 0 1",
            "0 0 1 2 3",
            "0 0 1 2,",
            "1e999 0 1 2",
            "x 0 1 2",
            "0 0 -1 2",
            "0 0 1 0",
        ] {
            assert_eq!(size(&format!("<svg viewBox='{bad}'>")), None, "{bad}");
        }
    }

    #[test]
    fn only_missing_attributes_use_the_default_object_size() {
        for (attributes, expected) in [
            ("", Some((300., 150.))),
            (" width='50%'", Some((300., 150.))),
            (" style='width:50%'", Some((300., 150.))),
            (" width='34'", Some((34., 150.))),
            (" height='16px'", Some((300., 16.))),
            (" viewBox='0 0 1'", None),
        ] {
            assert_eq!(
                size(&format!(
                    "<svg xmlns='http://www.w3.org/2000/svg'{attributes}/>"
                )),
                expected
            );
        }
    }

    #[test]
    fn embedded_style_and_an_incomplete_root_are_not_dimension_attributes() {
        assert_eq!(
            size(
                r#"<svg xmlns="http://www.w3.org/2000/svg"><style>svg{width:24px;height:16px}</style></svg>"#
            ),
            Some((300., 150.))
        );
        assert_eq!(size("<svg xmlns='http://www.w3.org/2000/svg'/"), None);
    }

    #[test]
    fn rendered_svg_uses_the_ratio_without_scaling_the_default_viewport() {
        for (attr, density, expected) in [
            ("width='200' viewBox='0 0 100 50'", 1., Some((200., 100.))),
            ("width='200' viewBox='0 0 100 50'", 2., Some((100., 50.))),
            ("height='1in' viewBox='0 0 2 1'", 2., Some((96., 48.))),
            (
                "width='192' height='100%' viewBox='0 0 100 50'",
                1.,
                Some((192., 96.)),
            ),
            ("viewBox='0 0 48 32'", 2., Some((225., 150.))),
            (
                "width='100%' height='100%' viewBox='0 0 20 20'",
                1.,
                Some((150., 150.)),
            ),
            ("width='80'", 2., Some((40., 150.))),
            ("width='0' height='20'", 1., Some((0., 20.))),
            ("width='1em' height='2em'", 1., None),
        ] {
            let xml = format!("<svg xmlns='http://www.w3.org/2000/svg' {attr}/>");
            assert_eq!(dimensions(xml.as_bytes(), density), expected, "{attr}");
        }
    }

    #[test]
    fn byte_limit() {
        let tag = "<svg title='é' width='1' height='2'";
        let text = " ".repeat(LIMIT - tag.len()) + tag;
        assert_eq!(size(&text), Some((1.0, 2.0)));
        assert_eq!(size(&format!(" {text}/>")), None);
        assert_eq!(
            dimensions(b"<svg title='\xff' width='1' height='2'>", 1.),
            Some((1.0, 2.0))
        );
    }
}
