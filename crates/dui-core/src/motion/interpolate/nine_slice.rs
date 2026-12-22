//! Border images (CSS Backgrounds 3 §5): each group of four edges blends on its own.

use super::Blend;
use super::length::{self, mix};
use crate::source_model::{NineSliceAmount as Amount, NineSliceEdges as Edges, StyleValue as V};

/// `Discrete` when one of the values is no border image.
pub(super) fn blend(from: &V, to: &V, p: f64) -> Blend<V> {
    let (
        V::NineSlice {
            source: a_source,
            slice: a_slice,
            fill: a_fill,
            width: a_width,
            outset: a_outset,
            repeat: a_repeat,
        },
        V::NineSlice {
            source: b_source,
            slice: b_slice,
            fill: b_fill,
            width: b_width,
            outset: b_outset,
            repeat: b_repeat,
        },
    ) = (from, to)
    else {
        return Blend::Discrete;
    };
    if a_source != b_source {
        return Blend::Unsupported("two border images fade over");
    }
    // `fill` and the edges of a slice are one value, which swaps as a whole.
    let slice = if a_fill == b_fill {
        edges(a_slice, b_slice, p)
    } else {
        Some(swap(a_slice, b_slice, p).clone())
    };
    let groups = slice
        .zip(edges(a_width, b_width, p))
        .zip(edges(a_outset, b_outset, p));
    let Some(((slice, width), outset)) = groups else {
        return Blend::Unsupported("the edge of a border image blends lengths of two units");
    };
    Blend::Value(V::NineSlice {
        source: a_source.clone(),
        slice,
        fill: *swap(a_fill, b_fill, p),
        width,
        outset,
        repeat: *swap(a_repeat, b_repeat, p),
    })
}

fn swap<'a, T>(from: &'a T, to: &'a T, p: f64) -> &'a T {
    if p < 0.5 { from } else { to }
}

/// Four edges swap together when some edge has values of two kinds. `None` needs a
/// calculation.
fn edges(from: &Edges, to: &Edges, p: f64) -> Option<Box<Edges>> {
    let same_kind = |(from, to): (&Amount, &Amount)| {
        matches!(
            (from, to),
            (Amount::Number(_), Amount::Number(_))
                | (Amount::Length(_), Amount::Length(_))
                | (Amount::Keyword(_), Amount::Keyword(_))
        )
    };
    if !from.iter().zip(to.iter()).all(same_kind) {
        return Some(Box::new(swap(from, to, p).clone()));
    }
    Some(Box::new(Edges {
        top: amount(&from.top, &to.top, p)?,
        right: amount(&from.right, &to.right, p)?,
        bottom: amount(&from.bottom, &to.bottom, p)?,
        left: amount(&from.left, &to.left, p)?,
    }))
}

/// Edges are never negative, whatever the curve does.
fn amount(from: &Amount, to: &Amount, p: f64) -> Option<Amount> {
    match (from, to) {
        (Amount::Number(a), Amount::Number(b)) => Some(Amount::Number(mix(*a, *b, p).max(0.0))),
        (Amount::Length(a), Amount::Length(b)) => {
            let mut length = length::blend(a, b, p)?;
            length.value = length.value.max(0.0);
            Some(Amount::Length(length))
        }
        _ => Some(swap(from, to, p).clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Blend, blend};
    use crate::source_model::StyleValue;
    use serde_json::{Value, json};

    fn image(slice: &Value, fill: bool, width: &Value, color: &str) -> StyleValue {
        let edges =
            |value: &Value| json!({"top": value, "right": value, "bottom": value, "left": value});
        serde_json::from_value(json!({
            "kind": "nineSlice",
            "source": {"kind": "linearGradient", "angle": 0, "stops": [{"color": color}, {"color": "#0000ff"}]},
            "slice": edges(slice), "fill": fill, "width": edges(width), "outset": edges(&json!(0)),
            "repeat": {"x": "stretch", "y": "stretch"},
        }))
        .expect("a border image")
    }

    fn px(value: i32) -> Value {
        json!({"value": value, "unit": "px"})
    }

    // Computed values of Chromium 161.
    #[test]
    fn groups_of_edges_blend_or_swap_on_their_own() {
        let red = "#ff0000";
        let from = image(&json!(5), false, &px(10), red);
        let to = image(&json!(25), false, &px(30), red);
        let quarter = image(&json!(10), false, &px(15), red);
        assert_eq!(blend(&from, &to, 0.25), Blend::Value(quarter));
        let filled = image(&json!(25), true, &px(30), red);
        let quarter = image(&json!(5), false, &px(15), red);
        assert_eq!(blend(&from, &filled, 0.25), Blend::Value(quarter));
        let numbers = image(&json!(25), false, &json!(3), red);
        let quarter = image(&json!(10), false, &px(10), red);
        assert_eq!(blend(&from, &numbers, 0.25), Blend::Value(quarter));
    }

    #[test]
    fn what_a_border_image_cannot_hold_is_not_guessed() {
        let from = image(&json!(5), false, &px(10), "#ff0000");
        let share = json!({"value": 50, "unit": "percent"});
        for to in [
            image(&json!(5), false, &share, "#ff0000"),
            image(&json!(5), false, &px(10), "#00ff00"),
        ] {
            assert!(matches!(blend(&from, &to, 0.25), Blend::Unsupported(_)));
        }
    }
}
