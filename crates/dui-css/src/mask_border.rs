//! Mask borders (CSS Masking 1 §6) as one nine-slice value, read from the
//! `-webkit-mask-box-image` longhands.
//!
//! The reference engine parses only the prefixed family; it does not parse `mask-border`.
//! Its initial values differ from the `mask-border-*` initials of the specification: the
//! slice is `0 fill` and the width `auto`, so a source on its own masks the whole border
//! box. The shorthand always keeps the middle slice: a slice it sets gets `fill`. These are
//! the computed values the reference engine reports.

use crate::border_image::{
    parse_outset, parse_repeat, parse_slice, parse_source, parse_width, split_shorthand,
};
use dui_core::source_model as m;

/// The longhands in shorthand order, with the reference engine's initial values.
pub const LONGHANDS: [(&str, &str); 5] = [
    ("-webkit-mask-box-image-source", "none"),
    ("-webkit-mask-box-image-slice", "0 fill"),
    ("-webkit-mask-box-image-width", "auto"),
    ("-webkit-mask-box-image-outset", "0"),
    ("-webkit-mask-box-image-repeat", "stretch"),
];

pub fn longhand(css_property: &str) -> bool {
    LONGHANDS.iter().any(|(name, _)| *name == css_property)
}

/// The initial text of one longhand.
pub fn initial(css_property: &str) -> Option<&'static str> {
    LONGHANDS
        .iter()
        .find(|(name, _)| *name == css_property)
        .map(|(_, initial)| *initial)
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

/// Writes one non-source longhand text into a nine-slice value.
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
        "-webkit-mask-box-image-slice" => (**slice, *fill) = parse_slice(raw)?,
        "-webkit-mask-box-image-width" => **width = parse_width(raw)?,
        "-webkit-mask-box-image-outset" => **outset = parse_outset(raw)?,
        "-webkit-mask-box-image-repeat" => *repeat = parse_repeat(raw)?,
        _ => return None,
    }
    Some(())
}

/// The longhand texts of a `-webkit-mask-box-image` shorthand, omitted parts initial and
/// the slice with `fill`.
pub fn shorthand_texts(raw: &str) -> Option<[String; 5]> {
    let parts = split_shorthand(raw)?;
    Some(std::array::from_fn(|index| match &parts[index] {
        Some(text) if index == 1 && !text.to_ascii_lowercase().contains("fill") => {
            format!("{text} fill")
        }
        Some(text) => text.clone(),
        None => LONGHANDS[index].1.to_owned(),
    }))
}

/// The value of a `-webkit-mask-box-image` shorthand on its own.
pub fn shorthand_value(raw: &str) -> Option<m::StyleValue> {
    let texts = shorthand_texts(raw)?;
    compose(std::array::from_fn(|index| texts[index].as_str()))
}

/// Whether a declaration feeds the composed `maskBorder` value.
pub fn input_property(css_property: &str) -> bool {
    css_property == "-webkit-mask-box-image" || longhand(css_property)
}

#[cfg(test)]
mod tests {
    use super::*;
    use m::{NineSliceAmount as A, NineSliceKeyword as K, NineSliceRepeat as R};

    #[test]
    fn the_shorthand_keeps_the_middle_and_the_reference_initials() {
        let Some(m::StyleValue::NineSlice {
            slice,
            fill,
            width,
            outset,
            repeat,
            ..
        }) = shorthand_value("url(frame.svg) 10 / 4px round")
        else {
            panic!("nine slice");
        };
        assert!(fill);
        assert_eq!(slice.top, A::Number(10.0));
        assert_eq!(
            width.left,
            A::Length(
                m::Length {
                    value: 4.0,
                    unit: m::LengthUnit::Px
                }
                .into()
            )
        );
        assert_eq!(outset.top, A::Number(0.0));
        assert_eq!((repeat.x, repeat.y), (R::Round, R::Round));
        let Some(m::StyleValue::NineSlice {
            slice, fill, width, ..
        }) = shorthand_value("url(frame.svg)")
        else {
            panic!("nine slice");
        };
        assert!(fill);
        assert_eq!(slice.right, A::Number(0.0));
        assert_eq!(width.bottom, A::Keyword(K::Auto));
        assert_eq!(
            shorthand_value("none"),
            Some(m::StyleValue::Keyword {
                value: "none".into()
            })
        );
        // `alpha` and `luminance` are `mask-border-mode` words, which the prefixed
        // shorthand does not take.
        assert_eq!(shorthand_value("url(frame.svg) alpha"), None);
    }

    #[test]
    fn longhands_replace_their_part() {
        let mut value = shorthand_value("url(frame.svg)").expect("value");
        set_part(&mut value, "-webkit-mask-box-image-slice", "10").expect("slice");
        let m::StyleValue::NineSlice { fill, slice, .. } = &value else {
            panic!("nine slice");
        };
        assert!(!fill);
        assert_eq!(slice.top, A::Number(10.0));
        assert_eq!(set_part(&mut value, "border-image-slice", "10"), None);
    }
}
