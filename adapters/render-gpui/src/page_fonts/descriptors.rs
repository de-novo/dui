//! The `@font-face` descriptors font matching reads (CSS Fonts 4 §4.4–§4.6, §4.7), parsed from
//! the source text the model keeps. A value that does not parse makes the rule invalid in a
//! browser, so it is an error here too.

/// The weights, widths and slopes one face covers. A single value is a range of one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FaceRanges {
    pub weight: (f64, f64),
    /// `font-stretch` as a percentage of the normal width.
    pub stretch: (f64, f64),
    pub style: FaceStyle,
    /// Code point ranges; the whole of Unicode when the descriptor is absent.
    pub unicode: Vec<(u32, u32)>,
}

/// `font-style`: `normal`, `italic`, or `oblique` with an angle range in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum FaceStyle {
    Normal,
    Italic,
    Oblique(f64, f64),
}

impl FaceRanges {
    pub fn parse(
        weight: Option<&str>,
        stretch: Option<&str>,
        style: Option<&str>,
        unicode: Option<&str>,
    ) -> Result<Self, String> {
        Ok(Self {
            weight: range(weight, "font-weight", 400.0, weight_value)?,
            stretch: range(stretch, "font-stretch", 100.0, stretch_value)?,
            style: style.map_or(Ok(FaceStyle::Normal), style_value)?,
            unicode: unicode.map_or(Ok(vec![(0, 0x10_FFFF)]), unicode_ranges)?,
        })
    }

    pub fn covers(&self, character: char) -> bool {
        let code = u32::from(character);
        self.unicode
            .iter()
            .any(|(start, end)| (*start..=*end).contains(&code))
    }
}

/// One value or two, in either order (CSS Fonts 4 §4.4: a reversed range is swapped).
fn range(
    text: Option<&str>,
    name: &str,
    initial: f64,
    value: fn(&str) -> Option<f64>,
) -> Result<(f64, f64), String> {
    let Some(text) = text.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok((initial, initial));
    };
    if text.eq_ignore_ascii_case("auto") {
        return Ok((initial, initial));
    }
    let parts: Vec<_> = text.split_ascii_whitespace().collect();
    let values: Option<Vec<f64>> = parts.iter().map(|part| value(part)).collect();
    match values.as_deref() {
        Some([single]) => Ok((*single, *single)),
        Some([low, high]) => Ok((low.min(*high), low.max(*high))),
        _ => Err(format!("{name}: \"{text}\" is not a value or a range")),
    }
}

fn weight_value(text: &str) -> Option<f64> {
    match text.to_ascii_lowercase().as_str() {
        "normal" => Some(400.0),
        "bold" => Some(700.0),
        number => number
            .parse::<f64>()
            .ok()
            .filter(|weight| (1.0..=1000.0).contains(weight)),
    }
}

/// The `font-stretch` keywords and their percentages (CSS Fonts 4 §2.4).
pub(crate) fn stretch_value(text: &str) -> Option<f64> {
    Some(match text.to_ascii_lowercase().as_str() {
        "ultra-condensed" => 50.0,
        "extra-condensed" => 62.5,
        "condensed" => 75.0,
        "semi-condensed" => 87.5,
        "normal" => 100.0,
        "semi-expanded" => 112.5,
        "expanded" => 125.0,
        "extra-expanded" => 150.0,
        "ultra-expanded" => 200.0,
        percent => percent
            .strip_suffix('%')?
            .parse::<f64>()
            .ok()
            .filter(|value| *value >= 0.0)?,
    })
}

fn style_value(text: &str) -> Result<FaceStyle, String> {
    let lower = text.trim().to_ascii_lowercase();
    let mut parts = lower.split_ascii_whitespace();
    let invalid = || format!("font-style: \"{text}\" is not a style");
    let style = match parts.next() {
        Some("normal") => FaceStyle::Normal,
        Some("italic") => FaceStyle::Italic,
        Some("oblique") => {
            let angles: Option<Vec<f64>> = parts.by_ref().map(angle).collect();
            match angles.ok_or_else(invalid)?.as_slice() {
                [] => FaceStyle::Oblique(14.0, 14.0),
                [one] => FaceStyle::Oblique(*one, *one),
                [low, high] => FaceStyle::Oblique(low.min(*high), low.max(*high)),
                _ => return Err(invalid()),
            }
        }
        _ => return Err(invalid()),
    };
    if parts.next().is_some() {
        return Err(invalid());
    }
    Ok(style)
}

/// An `<angle>` in degrees between -90 and 90.
fn angle(text: &str) -> Option<f64> {
    let (number, unit) = text
        .find(|ch: char| ch.is_ascii_alphabetic())
        .map_or((text, ""), |at| text.split_at(at));
    let number: f64 = number.parse().ok()?;
    let degrees = match unit {
        "deg" => number,
        "rad" => number.to_degrees(),
        "grad" => number * 0.9,
        "turn" => number * 360.0,
        _ => return None,
    };
    (-90.0..=90.0).contains(&degrees).then_some(degrees)
}

/// `unicode-range` (CSS Fonts 4 §4.5): `U+26`, `U+0-7F`, `U+4??`, separated by commas.
fn unicode_ranges(text: &str) -> Result<Vec<(u32, u32)>, String> {
    text.split(',')
        .map(|part| {
            let invalid = || format!("unicode-range: \"{}\" is not a range", part.trim());
            let body = part
                .trim()
                .strip_prefix(['U', 'u'])
                .and_then(|rest| rest.strip_prefix('+'))
                .ok_or_else(invalid)?;
            let hex = |digits: &str| {
                (!digits.is_empty() && digits.len() <= 6)
                    .then(|| u32::from_str_radix(digits, 16).ok())
                    .flatten()
            };
            let (start, end) = if let Some((low, high)) = body.split_once('-') {
                (
                    hex(low).ok_or_else(invalid)?,
                    hex(high).ok_or_else(invalid)?,
                )
            } else if body.contains('?') {
                let low = hex(&body.replace('?', "0")).ok_or_else(invalid)?;
                let high = hex(&body.replace('?', "F")).ok_or_else(invalid)?;
                (low, high)
            } else {
                let one = hex(body).ok_or_else(invalid)?;
                (one, one)
            };
            if start > end || end > 0x10_FFFF {
                return Err(invalid());
            }
            Ok((start, end))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_ranges_and_keywords() {
        let face = FaceRanges::parse(
            Some("700 300"),
            Some("condensed 100%"),
            Some("oblique 20deg 10deg"),
            Some("U+0-7F, U+4??, u+20AC"),
        )
        .expect("face");
        assert_eq!(face.weight, (300.0, 700.0));
        assert_eq!(face.stretch, (75.0, 100.0));
        assert_eq!(face.style, FaceStyle::Oblique(10.0, 20.0));
        assert_eq!(
            face.unicode,
            vec![(0, 0x7F), (0x400, 0x4FF), (0x20AC, 0x20AC)]
        );
        assert!(face.covers('€') && !face.covers('é'));
        let initial = FaceRanges::parse(None, None, None, None).expect("initial");
        assert_eq!(
            (initial.weight, initial.stretch, initial.style),
            ((400.0, 400.0), (100.0, 100.0), FaceStyle::Normal)
        );
        assert_eq!(
            FaceRanges::parse(Some("bold"), None, Some("oblique"), None)
                .map(|face| (face.weight, face.style)),
            Ok(((700.0, 700.0), FaceStyle::Oblique(14.0, 14.0)))
        );
    }

    #[test]
    fn a_value_a_browser_rejects_is_an_error() {
        assert!(FaceRanges::parse(Some("heavy"), None, None, None).is_err());
        assert!(FaceRanges::parse(None, None, Some("slanted"), None).is_err());
        assert!(FaceRanges::parse(None, None, None, Some("U+7F-0")).is_err());
    }
}
