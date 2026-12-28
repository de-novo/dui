//! Overlay geometry uses logical corners only for relative shapes.
//! The parent clip and running timing can contain opaque host handles.
use super::*;

const UNKNOWN: &str = "The shape of the cut is not known";
const RELATIVE: [&str; 4] = ["topStart", "topEnd", "bottomEnd", "bottomStart"];
const PHYSICAL: [&str; 4] = ["topLeft", "topRight", "bottomRight", "bottomLeft"];

fn radius(value: &F) -> Read<F> {
    let (size, unit) = if let Some(n) = value.number() {
        (n, "percent")
    } else {
        let unit = match value.string("unit") {
            Some("dp" | "px") => "px",
            Some("percent") => "percent",
            _ => return Err(UNKNOWN.into()),
        };
        (value.at("value").number().ok_or(UNKNOWN)?, unit)
    };
    Ok(F::object([("value", number(size)), ("unit", text(unit))]))
}

pub(super) fn cut(input: &F) -> Read<F> {
    let name = input
        .string("shape")
        .unwrap_or_default()
        .rsplit('.')
        .next()
        .unwrap_or_default();
    if !yes(input, "node") {
        return if name == "ParentClip" {
            Ok(text("parent"))
        } else {
            Err(gap(UNKNOWN, name))
        };
    }
    let mut out = F::object([("clip", F::Bool(true))]);
    let (keys, relative) = match name {
        "RectangleShape" => return Ok(out),
        "CircleShape" | "RoundedCornerShape" => (RELATIVE, true),
        "AbsoluteRoundedCornerShape" => (PHYSICAL, false),
        _ => return Err(gap(UNKNOWN, name)),
    };
    let corners = input.at("corners");
    let mut radii = Vec::with_capacity(4);
    for key in keys {
        radii.push(if name == "CircleShape" {
            radius(&number(50.))?
        } else if corners.number().is_some() {
            radius(corners)?
        } else {
            radius(corners.at(key))?
        });
    }
    if relative && yes(input, "rtl") {
        radii.swap(0, 1);
        radii.swap(2, 3);
    }
    out.put("clipRadii", F::List(radii));
    Ok(out)
}

fn held(property: &str, kind: &str, value: F) -> F {
    let value = F::object([("kind", text(kind)), ("value", value)]);
    let frames =
        [0., 1.].map(|offset| F::object([("offset", number(offset)), ("value", value.clone())]));
    F::object([
        ("property", text(property)),
        ("keyframes", F::List(frames.into())),
    ])
}

pub(super) fn raised(v: &F) -> F {
    let mut tracks = vec![held("topLayer", "keyword", text("painted"))];
    if let Some(order) = v.field("order") {
        tracks.push(held("zIndex", "number", order.clone()));
    }
    F::List(tracks)
}

pub(super) fn extent(v: &F) -> Read<F> {
    let name = v.string("name").unwrap_or_default();
    let key = match v.string("axis") {
        Some("x") => "width",
        Some("y") => "height",
        _ => return Err(gap("containerSize", name)),
    };
    v.at(key)
        .number()
        .map(number)
        .ok_or_else(|| gap("containerSize", name))
}

// A placed property starts from the previous target as an additive offset.
// Other properties can start from a live value chosen by the caller.
pub(super) fn takeover(v: &F) -> Read<F> {
    let platform = v.string("platform").unwrap_or_default();
    let timing = crate::motion::rule(platform, "timings", v.string("type").unwrap_or_default())?
        .unwrap_or(F::Null);
    let Some(key) = timing.string("takesOver") else {
        return Ok(text("shown"));
    };
    if timing.string("kind") != Some("keyframes")
        && crate::motion::rule(
            platform,
            "properties",
            v.string("input").unwrap_or_default(),
        )?
        .is_some_and(|r| yes(&r, "placed"))
    {
        return Ok(text("additive"));
    }
    Ok(F::object([("option", text(key))]))
}

pub(super) fn current(v: &F) -> F {
    F::Bool(v.items().iter().any(|o| {
        o == &F::Bool(true)
            || o.text().and_then(|s| s.rsplit('.').next()) == Some("beginFromCurrentState")
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rtl_swaps_relative_corners_only() {
        for (shape, keys, first) in [
            ("RoundedCornerShape", RELATIVE, 2.),
            ("AbsoluteRoundedCornerShape", PHYSICAL, 1.),
        ] {
            let corners = F::object([
                (keys[0], number(1.)),
                (keys[1], number(2.)),
                (keys[2], number(3.)),
                (keys[3], number(4.)),
            ]);
            let v = F::object([
                ("shape", text(shape)),
                ("corners", corners),
                ("rtl", F::Bool(true)),
                ("node", F::Bool(true)),
            ]);
            let result = cut(&v).expect("overlay cut");
            assert_eq!(
                result.at("clipRadii").items()[0].at("value").number(),
                Some(first)
            );
        }
    }
    #[test]
    fn top_layer_is_held_without_a_stacking_override() {
        let tracks = raised(&F::object([]));
        assert_eq!(tracks.items().len(), 1);
        assert_eq!(tracks.items()[0].at("keyframes").items().len(), 2);
    }

    #[test]
    fn placed_properties_accumulate_except_in_keyframe_animations() {
        let request = |name| {
            F::object([
                ("platform", text("ios")),
                ("type", text(name)),
                ("input", text("center.x")),
            ])
        };
        assert_eq!(takeover(&request("UIView.animate")), Ok(text("additive")));
        let keys = takeover(&request("UIView.animateKeyframes")).expect("timing");
        assert_eq!(keys.string("option"), Some("options"));
        assert_eq!(
            current(&F::List(vec![
                text("ignored"),
                text("UIView.AnimationOptions.beginFromCurrentState")
            ])),
            F::Bool(true)
        );
        assert_eq!(current(&F::List(vec![text("true")])), F::Bool(false));
    }
}
