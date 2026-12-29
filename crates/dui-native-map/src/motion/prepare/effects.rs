//! Host references stay out of the wire format. A flipped easing can
//! reuse either the input or its child, even when neither serializes.
use super::*;

pub(super) fn flip(kind: &F) -> F {
    text(match kind.text() {
        Some("linear") => "self",
        Some("flipped") => "child",
        _ => "wrap",
    })
}

pub(in crate::motion) fn fade(v: &F) -> Read<F> {
    let color = v.string("color").unwrap_or_default();
    let raw = if yes(v, "opaque") {
        color.get(..7).unwrap_or_default()
    } else {
        color
    };
    let Some(digits) = raw
        .strip_prefix('#')
        .filter(|s| matches!(s.len(), 6 | 8) && s.bytes().all(|b| b.is_ascii_hexdigit()))
    else {
        return Err(gap(
            "A motion value is not known",
            v.string("what").unwrap_or_default(),
        ));
    };
    let rgb = digits[..6].to_ascii_lowercase();
    let alpha = u8::from_str_radix(&digits[6..], 16).unwrap_or(255);
    let Some(share) = v.at("share").number() else {
        return Ok(text(&format!(
            "#{rgb}{}",
            match v.string("share") {
                Some("Infinity") if alpha != 0 => "infinity",
                Some("-Infinity") if alpha != 0 => "-infinity",
                _ => "nan",
            }
        )));
    };
    let a = f64::from(alpha) * share;
    let floor = a.floor();
    let rounded = if a - floor >= 0.5 { floor + 1. } else { floor };
    if rounded == 255. {
        return Ok(text(&format!("#{rgb}")));
    }
    if rounded.abs() < 9_007_199_254_740_992. {
        let magnitude = rounded.abs() as u64;
        return Ok(text(&if rounded < 0. {
            format!("#{rgb}-{magnitude:x}")
        } else {
            format!("#{rgb}{magnitude:02x}")
        }));
    }
    // V8 converts out-of-domain doubles to base 16 without an integer cast.
    Ok(F::object([
        ("prefix", text(&format!("#{rgb}"))),
        ("alpha", number(f64::from(alpha))),
    ]))
}

pub(in crate::motion) fn covering() -> F {
    let mut style = vec![F::object([
        ("property", text("position")),
        (
            "value",
            F::object([("kind", text("keyword")), ("value", text("absolute"))]),
        ),
    ])];
    for edge in ["top", "right", "bottom", "left"] {
        style.push(F::object([
            ("property", text(edge)),
            (
                "value",
                F::object([
                    ("kind", text("length")),
                    ("value", number(0.)),
                    ("unit", text("px")),
                ]),
            ),
        ]));
    }
    F::List(style)
}

fn named<'a>(rule: &'a F, key: &str) -> Read<&'a F> {
    rule.at("names")
        .field(key)
        .filter(|value| **value != F::Null)
        .ok_or_else(|| {
            gap(
                "A motion value is not known",
                rule.string("of").unwrap_or_default(),
            )
        })
}

// The host attaches its one shared covering style to the part.
pub(super) fn veil(v: &F) -> Read<F> {
    let place = if v.has("places") {
        named(v.at("places"), v.string("placeKey").unwrap_or_default())?
            .text()
            .unwrap_or_default()
    } else if v.has("place") {
        v.string("place").unwrap_or_default()
    } else {
        "inside"
    };
    if !matches!(place, "inside" | "before" | "after") {
        return Err(gap("The motion table has an unknown place", place));
    }
    let color = if v.has("veil") {
        named(v.at("veil"), v.string("color").unwrap_or_default())?
    } else {
        v.at("color")
    };
    let defaults = if yes(v, "enter") {
        [number(1.), number(0.)]
    } else {
        [number(0.), number(1.)]
    };
    let shares = match v.field("shares") {
        Some(F::List(shares)) => shares.as_slice(),
        _ => &defaults,
    };
    let mut frames = Vec::with_capacity(shares.len());
    for (index, share) in shares.iter().enumerate() {
        let value = fade(&F::object([
            ("color", color.clone()),
            ("what", text("color")),
            ("share", share.clone()),
        ]))?;
        frames.push(F::object([
            ("offset", number(index as f64)),
            (
                "value",
                F::object([("kind", text("color")), ("value", value)]),
            ),
        ]));
    }
    let part = F::object([
        ("id", text(&format!("veil-{place}"))),
        ("place", text(place)),
    ]);
    let mut effect = F::object([("part", part)]);
    effect.assign("fill", v.field("fill"));
    let track = F::object([
        ("property", text("background")),
        ("keyframes", F::List(frames)),
    ]);
    effect.put("tracks", F::List(vec![track]));
    Ok(effect)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ties_go_toward_positive_infinity_and_opaque_drops_alpha() {
        let fade_at = |color: &str, share: f64, opaque: bool| {
            fade(&F::object([
                ("color", text(color)),
                ("share", number(share)),
                ("opaque", F::Bool(opaque)),
            ]))
        };
        assert_eq!(fade_at("#FefEdD", 0.5, false), Ok(text("#fefedd80")));
        assert_eq!(fade_at("#ffffff01", -0.5, false), Ok(text("#ffffff00")));
        assert_eq!(fade_at("#ffffff01", 1., true), Ok(text("#ffffff")));
        assert!(fade_at("#fffffé", 1., false).is_err());
    }

    #[test]
    fn phase_reverses_the_default_veil_and_place_is_checked_first() {
        let mut v = F::object([("color", text("#11223380")), ("enter", F::Bool(true))]);
        let start = |v: &F| {
            let result = veil(v).expect("veil");
            result.at("tracks").items()[0].at("keyframes").items()[0]
                .at("value")
                .at("value")
                .clone()
        };
        assert_eq!(start(&v), text("#11223380"));
        v.put("enter", F::Bool(false));
        assert_eq!(start(&v), text("#11223300"));
        v.put("color", F::Null);
        v.put("place", text("other"));
        assert_eq!(
            veil(&v),
            Err(gap("The motion table has an unknown place", "other"))
        );
    }
}
