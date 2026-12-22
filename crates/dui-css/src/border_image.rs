//! CSS border images (CSS Backgrounds 3 §5) as one nine-slice value.
//!
//! The five `border-image-*` longhands cascade separately; their winners together are one
//! [`m::StyleValue::NineSlice`]. A source of `none` draws the border lines instead, so the
//! whole value is then the keyword `none`.

use crate::fill::{components, parse_image_paint};
use crate::value::numeric_length;
use dui_core::source_model as m;

/// The longhands in shorthand order, with their initial values (CSS Backgrounds 3 §5.1-§5.5).
pub const LONGHANDS: [(&str, &str); 5] = [
    ("border-image-source", "none"),
    ("border-image-slice", "100%"),
    ("border-image-width", "1"),
    ("border-image-outset", "0"),
    ("border-image-repeat", "stretch"),
];

pub fn longhand(css_property: &str) -> bool {
    LONGHANDS.iter().any(|(name, _)| *name == css_property)
}

fn number(raw: &str) -> Option<f64> {
    raw.parse::<f64>()
        .ok()
        .filter(|n| n.is_finite() && *n >= 0.0)
}

fn amount(raw: &str, percent: bool, absolute: bool, auto: bool) -> Option<m::NineSliceAmount> {
    if let Some(value) = number(raw) {
        return Some(m::NineSliceAmount::Number(value));
    }
    if auto && raw.eq_ignore_ascii_case("auto") {
        return Some(m::NineSliceAmount::Keyword(m::NineSliceKeyword::Auto));
    }
    let length = numeric_length(raw).filter(|length| length.value >= 0.0)?;
    let is_percent = length.unit == m::LengthUnit::Percent;
    (if is_percent { percent } else { absolute }).then_some(m::NineSliceAmount::Length(length))
}

/// One to four amounts, repeated as the box sides are.
fn edges(values: Vec<m::NineSliceAmount>) -> Option<m::NineSliceEdges> {
    let [top, right, bottom, left] = match values.as_slice() {
        [a] => [a, a, a, a],
        [a, b] => [a, b, a, b],
        [a, b, c] => [a, b, c, b],
        [a, b, c, d] => [a, b, c, d],
        _ => return None,
    }
    .map(Clone::clone);
    Some(m::NineSliceEdges {
        top,
        right,
        bottom,
        left,
    })
}

fn amounts(
    words: &[&str],
    parse: impl Fn(&str) -> Option<m::NineSliceAmount>,
) -> Option<m::NineSliceEdges> {
    edges(
        words
            .iter()
            .map(|word| parse(word))
            .collect::<Option<Vec<_>>>()?,
    )
}

/// `border-image-source`: `None` is `none`.
pub fn parse_source(raw: &str) -> Option<Option<m::FillPaint>> {
    if raw.trim().eq_ignore_ascii_case("none") {
        return Some(None);
    }
    let paint = parse_image_paint(raw.trim())?;
    (!matches!(paint, m::FillPaint::Solid { .. })).then_some(Some(paint))
}

/// `border-image-slice`: one to four numbers or percentages, and `fill` before or after them.
pub fn parse_slice(raw: &str) -> Option<(m::NineSliceEdges, bool)> {
    let words = components(raw);
    let fill = |word: &&str| word.eq_ignore_ascii_case("fill");
    let (words, filled) = match (words.first(), words.last()) {
        (Some(first), _) if fill(first) => (&words[1..], true),
        (_, Some(last)) if fill(last) => (&words[..words.len() - 1], true),
        _ => (&words[..], false),
    };
    Some((
        amounts(words, |word| amount(word, true, false, false))?,
        filled,
    ))
}

/// `border-image-width`: lengths, percentages, numbers or `auto`.
pub fn parse_width(raw: &str) -> Option<m::NineSliceEdges> {
    amounts(&components(raw), |word| amount(word, true, true, true))
}

/// `border-image-outset`: lengths or numbers.
pub fn parse_outset(raw: &str) -> Option<m::NineSliceEdges> {
    amounts(&components(raw), |word| amount(word, false, true, false))
}

fn repeat_keyword(word: &str) -> Option<m::NineSliceRepeat> {
    Some(match word.to_ascii_lowercase().as_str() {
        "stretch" => m::NineSliceRepeat::Stretch,
        "repeat" => m::NineSliceRepeat::Repeat,
        "round" => m::NineSliceRepeat::Round,
        "space" => m::NineSliceRepeat::Space,
        _ => return None,
    })
}

/// `border-image-repeat`: the horizontal keyword, then the vertical one, which repeats it.
pub fn parse_repeat(raw: &str) -> Option<m::NineSliceRepeatAxes> {
    match components(raw).as_slice() {
        [x] => {
            let x = repeat_keyword(x)?;
            Some(m::NineSliceRepeatAxes { x, y: x })
        }
        [x, y] => Some(m::NineSliceRepeatAxes {
            x: repeat_keyword(x)?,
            y: repeat_keyword(y)?,
        }),
        _ => None,
    }
}

fn image_word(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    lower == "none" || lower.starts_with("url(") || lower.contains("gradient(")
}

fn slice_word(word: &str) -> bool {
    word.eq_ignore_ascii_case("fill") || amount(word, true, false, false).is_some()
}

/// The longhand texts the `border-image` shorthand writes, in [`LONGHANDS`] order. An
/// omitted part is `None` and takes its initial value.
pub fn split_shorthand(raw: &str) -> Option<[Option<String>; 5]> {
    let words = components(raw);
    let mut parts: [Option<String>; 5] = Default::default();
    let mut index = 0;
    let join = |words: &[&str]| words.join(" ");
    while index < words.len() {
        let word = words[index];
        if image_word(word) {
            if parts[0].replace(word.to_owned()).is_some() {
                return None;
            }
            index += 1;
        } else if repeat_keyword(word).is_some() {
            let end = (index + 1..words.len())
                .find(|&at| repeat_keyword(words[at]).is_none())
                .unwrap_or(words.len())
                .min(index + 2);
            if parts[4].replace(join(&words[index..end])).is_some() {
                return None;
            }
            index = end;
        } else if slice_word(word) {
            if parts[1].is_some() {
                return None;
            }
            let end = (index..words.len())
                .find(|&at| !slice_word(words[at]))
                .unwrap_or(words.len());
            parts[1] = Some(join(&words[index..end]));
            index = end;
            // `/ width`, `/ width / outset` or `/ / outset`.
            for part in [2, 3] {
                if words.get(index) != Some(&"/") {
                    break;
                }
                index += 1;
                let end = (index..words.len())
                    .find(|&at| {
                        words[at] == "/"
                            || image_word(words[at])
                            || repeat_keyword(words[at]).is_some()
                    })
                    .unwrap_or(words.len());
                if end > index {
                    parts[part] = Some(join(&words[index..end]));
                } else if part == 3 || words.get(end) != Some(&"/") {
                    return None;
                }
                index = end;
            }
        } else {
            return None;
        }
    }
    (!words.is_empty()).then_some(parts)
}

/// The nine-slice value of the five longhand texts, or `None` when one is invalid.
pub fn compose(texts: [&str; 5]) -> Option<m::StyleValue> {
    let [source, slice, width, outset, repeat] = texts;
    let (slice, fill) = parse_slice(slice)?;
    let width = parse_width(width)?;
    let outset = parse_outset(outset)?;
    let repeat = parse_repeat(repeat)?;
    Some(match parse_source(source)? {
        None => m::StyleValue::Keyword {
            value: "none".into(),
        },
        Some(source) => m::StyleValue::NineSlice {
            source,
            slice: Box::new(slice),
            fill,
            width: Box::new(width),
            outset: Box::new(outset),
            repeat,
        },
    })
}

/// Writes one non-source longhand text into a nine-slice value. `None` when the
/// longhand is not a non-source part, the text is invalid, or the value is not a
/// nine slice.
pub fn set_part(value: &mut m::StyleValue, css_property: &str, raw: &str) -> Option<()> {
    let m::StyleValue::NineSlice {
        slice,
        fill,
        width,
        outset,
        repeat,
        ..
    } = value
    else {
        return None;
    };
    match css_property {
        "border-image-slice" => (**slice, *fill) = parse_slice(raw)?,
        "border-image-width" => **width = parse_width(raw)?,
        "border-image-outset" => **outset = parse_outset(raw)?,
        "border-image-repeat" => *repeat = parse_repeat(raw)?,
        _ => return None,
    }
    Some(())
}

/// The initial text of one longhand.
pub fn initial(css_property: &str) -> Option<&'static str> {
    LONGHANDS
        .iter()
        .find(|(name, _)| *name == css_property)
        .map(|(_, initial)| *initial)
}

/// Whether a declaration feeds the composed `borderImage` value.
pub fn input_property(css_property: &str) -> bool {
    css_property == "border-image" || longhand(css_property)
}

/// The border-image declarations of one style object, which has no declaration order.
#[derive(Default)]
pub struct Input {
    shorthand: Option<String>,
    parts: [Option<String>; 5],
}

impl Input {
    /// Records one declaration; `false` when it is not a border-image input.
    pub fn push(&mut self, css_property: &str, raw: &str) -> bool {
        if css_property == "border-image" {
            self.shorthand = Some(raw.trim().to_owned());
            return true;
        }
        let Some(index) = LONGHANDS.iter().position(|(name, _)| *name == css_property) else {
            return false;
        };
        self.parts[index] = Some(raw.trim().to_owned());
        true
    }

    pub fn present(&self) -> bool {
        self.shorthand.is_some() || self.parts.iter().any(Option::is_some)
    }
}

/// Why a style object with both the shorthand and a longhand is not composed.
pub const UNORDERED_SHORTHAND: &str =
    "a style object gives no order between border-image and its longhands";

/// The composed `borderImage` value of one style object.
pub fn compose_input(input: &Input) -> m::StyleValue {
    let unresolved = |text: String, reason: &str| m::StyleValue::Unresolved {
        text,
        reason: reason.into(),
        refinement: None,
    };
    let mut texts: [String; 5] = LONGHANDS.map(|(_, initial)| initial.to_owned());
    if let Some(shorthand) = &input.shorthand {
        if input.parts.iter().any(Option::is_some) {
            return unresolved(format!("border-image: {shorthand}"), UNORDERED_SHORTHAND);
        }
        let Some(parts) = split_shorthand(shorthand) else {
            return unresolved(
                format!("border-image: {shorthand}"),
                "Unsupported border-image value",
            );
        };
        for (text, part) in texts.iter_mut().zip(parts) {
            if let Some(part) = part {
                *text = part;
            }
        }
    }
    for (text, part) in texts.iter_mut().zip(&input.parts) {
        if let Some(part) = part {
            *text = part.clone();
        }
    }
    let [source, slice, width, outset, repeat] = &texts;
    compose([source, slice, width, outset, repeat]).unwrap_or_else(|| {
        unresolved(
            LONGHANDS
                .iter()
                .zip(&texts)
                .map(|((name, _), text)| format!("{name}: {text}"))
                .collect::<Vec<_>>()
                .join("; "),
            "Unsupported border-image value",
        )
    })
}

/// The value of a `border-image` shorthand on its own, with omitted parts initial.
pub fn shorthand_value(raw: &str) -> Option<m::StyleValue> {
    let parts = split_shorthand(raw)?;
    let texts: [&str; 5] =
        std::array::from_fn(|index| parts[index].as_deref().unwrap_or(LONGHANDS[index].1));
    compose(texts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use m::{NineSliceAmount as A, NineSliceRepeat as R};

    fn px(value: f64) -> A {
        A::Length(m::Length {
            value,
            unit: m::LengthUnit::Px,
        })
    }

    fn percent(value: f64) -> A {
        A::Length(m::Length {
            value,
            unit: m::LengthUnit::Percent,
        })
    }

    #[test]
    fn slices_take_numbers_percentages_and_fill() {
        let (edges, fill) = parse_slice("30 10% fill").expect("slice");
        assert!(fill);
        assert_eq!(edges.top, A::Number(30.0));
        assert_eq!(edges.right, percent(10.0));
        assert_eq!(edges.bottom, A::Number(30.0));
        assert_eq!(
            parse_slice("fill 1 2 3 4").map(|(e, f)| (e.left, f)),
            Some((A::Number(4.0), true))
        );
        for invalid in ["10px", "-1", "1 2 3 4 5", "fill", "auto"] {
            assert!(parse_slice(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn widths_and_outsets_follow_their_grammars() {
        let width = parse_width("auto 2 10px 5%").expect("width");
        assert_eq!(width.top, A::Keyword(m::NineSliceKeyword::Auto));
        assert_eq!(width.right, A::Number(2.0));
        assert_eq!(width.bottom, px(10.0));
        assert_eq!(width.left, percent(5.0));
        assert_eq!(parse_outset("1 4px").map(|e| e.left), Some(px(4.0)));
        assert!(parse_outset("5%").is_none());
        assert!(parse_outset("auto").is_none());
        assert!(parse_width("-1px").is_none());
    }

    #[test]
    fn repeat_keywords_name_both_axes() {
        assert_eq!(
            parse_repeat("round").map(|r| (r.x, r.y)),
            Some((R::Round, R::Round))
        );
        assert_eq!(
            parse_repeat("space stretch").map(|r| (r.x, r.y)),
            Some((R::Space, R::Stretch))
        );
        assert!(parse_repeat("round round round").is_none());
        assert!(parse_repeat("fill").is_none());
    }

    #[test]
    fn the_shorthand_splits_into_its_longhands_in_any_order() {
        let parts = split_shorthand("round url(frame.png) 30 fill / 10px / 2").expect("parts");
        assert_eq!(parts[0].as_deref(), Some("url(frame.png)"));
        assert_eq!(parts[1].as_deref(), Some("30 fill"));
        assert_eq!(parts[2].as_deref(), Some("10px"));
        assert_eq!(parts[3].as_deref(), Some("2"));
        assert_eq!(parts[4].as_deref(), Some("round"));
        let outset_only =
            split_shorthand("linear-gradient(red, blue) 10% / / 4px space").expect("parts");
        assert_eq!(outset_only[2], None);
        assert_eq!(outset_only[3].as_deref(), Some("4px"));
        assert_eq!(outset_only[4].as_deref(), Some("space"));
        for invalid in [
            "30 /",
            "url(a.png) url(b.png)",
            "round 30 round",
            "30 / 1 / 2 / 3",
            "red",
        ] {
            assert!(split_shorthand(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn set_part_writes_one_longhand_and_rejects_the_rest() {
        let mut value = shorthand_value("url(frame.png)").expect("value");
        assert_eq!(
            set_part(&mut value, "border-image-slice", "10 fill"),
            Some(())
        );
        assert_eq!(
            set_part(&mut value, "border-image-repeat", "space round"),
            Some(())
        );
        assert_eq!(set_part(&mut value, "border-image-width", "-1"), None);
        assert_eq!(set_part(&mut value, "border-image-source", "none"), None);
        let m::StyleValue::NineSlice {
            slice,
            fill,
            repeat,
            ..
        } = &value
        else {
            panic!("nine slice");
        };
        assert!(*fill);
        assert_eq!(slice.top, A::Number(10.0));
        assert_eq!((repeat.x, repeat.y), (R::Space, R::Round));
        let mut none = m::StyleValue::Keyword {
            value: "none".into(),
        };
        assert_eq!(set_part(&mut none, "border-image-slice", "1"), None);
        assert_eq!(initial("border-image-outset"), Some("0"));
    }

    #[test]
    fn a_style_object_composes_its_parts_once() {
        let mut input = Input::default();
        assert!(input.push("border-image-source", "url(frame.png)"));
        assert!(input.push("border-image-slice", "30"));
        assert!(!input.push("border-width", "1px"));
        let Some(m::StyleValue::NineSlice { slice, .. }) = Some(compose_input(&input)) else {
            panic!("nine slice");
        };
        assert_eq!(slice.top, A::Number(30.0));
        let mut shorthand = Input::default();
        shorthand.push("border-image", "url(frame.png) 30 round");
        assert!(matches!(
            compose_input(&shorthand),
            m::StyleValue::NineSlice { .. }
        ));
        shorthand.push("border-image-width", "2");
        assert!(matches!(
            compose_input(&shorthand),
            m::StyleValue::Unresolved { reason, .. } if reason == UNORDERED_SHORTHAND
        ));
        let mut bad = Input::default();
        bad.push("border-image-source", "url(frame.png)");
        bad.push("border-image-slice", "-1");
        assert!(matches!(
            compose_input(&bad),
            m::StyleValue::Unresolved { .. }
        ));
    }

    #[test]
    fn composed_values_are_nine_slices_or_none() {
        let Some(m::StyleValue::NineSlice {
            slice,
            fill,
            width,
            outset,
            repeat,
            ..
        }) = shorthand_value("url(frame.png) 27 round")
        else {
            panic!("nine slice");
        };
        assert!(!fill);
        assert_eq!(slice.left, A::Number(27.0));
        assert_eq!(width.top, A::Number(1.0));
        assert_eq!(outset.top, A::Number(0.0));
        assert_eq!((repeat.x, repeat.y), (R::Round, R::Round));
        assert_eq!(
            shorthand_value("none 10"),
            Some(m::StyleValue::Keyword {
                value: "none".into()
            })
        );
        // The initial slice is the whole image.
        let Some(m::StyleValue::NineSlice { slice, .. }) = shorthand_value("url(a.png)") else {
            panic!("nine slice");
        };
        assert_eq!(slice.top, percent(100.0));
        assert!(compose(["url(a.png)", "100%", "1", "0", "sideways"]).is_none());
    }
}
