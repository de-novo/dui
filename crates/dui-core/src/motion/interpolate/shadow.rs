//! Blending shadow lists (CSS Backgrounds 3 §6.1). A list that is shorter goes on with
//! transparent shadows of no size.

use super::Blend;
use super::color;
use super::length::{blend as length, mix};
use crate::source_model::animation::ColorBlend;
use crate::source_model::{Length, LengthUnit, TextShadowLayer};

const INK: &str = "a shadow blends between a color and the text color";

fn blend_colors(a: &str, b: &str, p: f64, how: Option<ColorBlend>) -> Option<String> {
    color::blend(color::parse(a)?, color::parse(b)?, p, how).map(color::print)
}

/// Text shadows are in back-to-front order, so the lists meet at their ends, where the first
/// written shadow is.
pub(super) fn blend_text(
    from: &[TextShadowLayer],
    to: &[TextShadowLayer],
    p: f64,
    how: Option<ColorBlend>,
) -> Blend<Vec<TextShadowLayer>> {
    let count = from.len().max(to.len());
    let layer = |list: &[TextShadowLayer], index: usize| {
        (index + list.len())
            .checked_sub(count)
            .and_then(|at| list.get(at))
            .cloned()
    };
    let mut out = Vec::new();
    for index in 0..count {
        let (a, b) = match (layer(from, index), layer(to, index)) {
            (Some(a), Some(b)) => (a, b),
            (Some(a), None) => (a.clone(), vanished(&a)),
            (None, Some(b)) => (vanished(&b), b),
            (None, None) => continue,
        };
        let ink = match (&a.color, &b.color) {
            (None, None) => None,
            (Some(a), Some(b)) => match blend_colors(a, b, p, how) {
                Some(color) => Some(color),
                None => return Blend::Unsupported("a color space the blend cannot use"),
            },
            _ => return Blend::Unsupported(INK),
        };
        let parts = [(&a.x, &b.x), (&a.y, &b.y), (&a.blur, &b.blur)].map(|(a, b)| length(a, b, p));
        let [Some(x), Some(y), Some(blur)] = parts else {
            return Blend::Unsupported("a shadow blends lengths of two units");
        };
        out.push(TextShadowLayer {
            x,
            y,
            blur: Length {
                value: blur.value.max(0.0),
                unit: blur.unit,
            },
            color: ink,
        });
    }
    Blend::Value(out)
}

fn vanished(like: &TextShadowLayer) -> TextShadowLayer {
    let zero = || Length {
        value: 0.0,
        unit: LengthUnit::Px,
    };
    TextShadowLayer {
        x: zero(),
        y: zero(),
        blur: zero(),
        color: like.color.as_ref().map(|_| "#00000000".into()),
    }
}

/// One box shadow of the canonical list `[inset ]X Y[ BLUR[ SPREAD]] COLOR`, lengths in
/// pixels.
#[derive(Clone, Debug, PartialEq)]
struct BoxShadow {
    inset: bool,
    lengths: [f64; 4],
    color: String,
}

fn parse_box(list: &str) -> Option<Vec<BoxShadow>> {
    if list == "none" {
        return Some(Vec::new());
    }
    list.split(", ").map(parse_one).collect()
}

fn parse_one(text: &str) -> Option<BoxShadow> {
    let (inset, rest) = match text.strip_prefix("inset ") {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (sizes, color) = rest.rsplit_once(' ')?;
    color::parse(color)?;
    let px = |word: &str| word.strip_suffix("px")?.parse::<f64>().ok();
    let sizes: Vec<f64> = sizes.split(' ').map(px).collect::<Option<_>>()?;
    if !(2..=4).contains(&sizes.len()) {
        return None;
    }
    let mut lengths = [0.0; 4];
    lengths[..sizes.len()].copy_from_slice(&sizes);
    Some(BoxShadow {
        inset,
        lengths,
        color: color.to_owned(),
    })
}

fn print_box(list: &[BoxShadow]) -> String {
    if list.is_empty() {
        return "none".into();
    }
    let one = |shadow: &BoxShadow| {
        let [x, y, blur, spread] = shadow.lengths;
        let inset = if shadow.inset { "inset " } else { "" };
        format!("{inset}{x}px {y}px {blur}px {spread}px {}", shadow.color)
    };
    list.iter().map(one).collect::<Vec<_>>().join(", ")
}

pub(super) fn blend_box(from: &str, to: &str, p: f64, how: Option<ColorBlend>) -> Blend<String> {
    let (Some(from), Some(to)) = (parse_box(from), parse_box(to)) else {
        return Blend::Unsupported("a shadow list this blend cannot read");
    };
    let empty = |like: &BoxShadow| BoxShadow {
        inset: like.inset,
        lengths: [0.0; 4],
        color: "#00000000".into(),
    };
    let mut out = Vec::new();
    for index in 0..from.len().max(to.len()) {
        let (a, b) = match (from.get(index), to.get(index)) {
            (Some(a), Some(b)) => (a.clone(), b.clone()),
            (Some(a), None) => (a.clone(), empty(a)),
            (None, Some(b)) => (empty(b), b.clone()),
            (None, None) => continue,
        };
        if a.inset != b.inset {
            return Blend::Discrete;
        }
        let Some(color) = blend_colors(&a.color, &b.color, p, how) else {
            return Blend::Unsupported("a color space the blend cannot use");
        };
        let mut lengths: [f64; 4] = std::array::from_fn(|i| mix(a.lengths[i], b.lengths[i], p));
        lengths[2] = lengths[2].max(0.0);
        out.push(BoxShadow {
            inset: a.inset,
            lengths,
            color,
        });
    }
    Blend::Value(print_box(&out))
}

/// `add`: the shadows over the ones below.
pub(super) fn add_box(under: &str, over: &str) -> Option<String> {
    let mut list = parse_box(over)?;
    list.extend(parse_box(under)?);
    Some(print_box(&list))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_shadows_blend_pairwise_and_fade_in_from_nothing() {
        let one = "0px 4px 8px 0px #000000";
        let Blend::Value(half) = blend_box("none", one, 0.5, None) else {
            panic!("a list");
        };
        assert_eq!(half, "0px 2px 4px 0px #00000080");
        let Blend::Value(half) = blend_box("4px 0px #000000", "none", 0.5, None) else {
            panic!("a list");
        };
        assert_eq!(half, "2px 0px 0px 0px #00000080");
        let inset = format!("inset {one}");
        assert!(matches!(blend_box(one, &inset, 0.5, None), Blend::Discrete));
        assert_eq!(add_box(one, "none").as_deref(), Some(one));
    }

    #[test]
    fn text_shadows_meet_at_the_first_written_one() {
        let shadow = |x: f64, color: Option<&str>| TextShadowLayer {
            x: Length {
                value: x,
                unit: LengthUnit::Px,
            },
            y: Length {
                value: 0.0,
                unit: LengthUnit::Px,
            },
            blur: Length {
                value: 0.0,
                unit: LengthUnit::Px,
            },
            color: color.map(str::to_owned),
        };
        let back = shadow(8.0, Some("#ff0000"));
        let front = shadow(2.0, Some("#0000ff"));
        let Blend::Value(half) = blend_text(
            &[back, front.clone()],
            std::slice::from_ref(&front),
            0.5,
            None,
        ) else {
            panic!("a list");
        };
        assert_eq!(half[1], front);
        assert_eq!(half[0].x.value, 4.0);
        assert_eq!(half[0].color.as_deref(), Some("#ff000080"));
        let ink = shadow(1.0, None);
        assert!(matches!(
            blend_text(&[ink], &[front], 0.5, None),
            Blend::Unsupported(_)
        ));
    }
}
