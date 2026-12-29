//! Clipping drawable with a level ranging from hidden to full.
use super::*;

fn percent(share: f64) -> F {
    F::object([("value", number(share * 100.)), ("unit", text("percent"))])
}

pub(super) fn clip(v: &F) -> Read<F> {
    let orientation = v.string("orientation").unwrap_or_default();
    let sides = v.at("sides").field(orientation).ok_or_else(|| {
        gap(
            "How the picture follows its level is not known",
            orientation,
        )
    })?;
    let word = v
        .string("gravity")
        .unwrap_or_default()
        .split('|')
        .find(|key| sides.has(key))
        .unwrap_or_default();
    let share = sides.at(word).number().unwrap_or(0.5);
    let before = if yes(v, "rtl") && matches!(word, "start" | "end") {
        1. - share
    } else {
        share
    };
    let at = |level: f64| {
        let first = before * (1. - level);
        let last = (1. - before) * (1. - level);
        let [top, right, bottom, left] = if orientation == "vertical" {
            [first, 0., last, 0.]
        } else {
            [0., last, 0., first]
        };
        let inset = F::object([
            ("top", percent(top)),
            ("right", percent(right)),
            ("bottom", percent(bottom)),
            ("left", percent(left)),
        ]);
        let shape = F::object([("inset", inset)]);
        let clips = F::List(vec![F::object([("shape", shape)])]);
        let value = F::object([("kind", text("clipShape")), ("clips", clips)]);
        F::object([("offset", number(level)), ("value", value)])
    };
    Ok(F::List(vec![F::object([
        ("property", text("clipShape")),
        ("keyframes", F::List(vec![at(0.), at(1.)])),
    ])]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_known_logical_edge_is_mirrored() {
        let input=serde_json::from_str(r#"{"sides":{"horizontal":{"start":0,"end":1}},"orientation":"horizontal","gravity":"unknown|start|end","rtl":true}"#).expect("level rule");
        let cuts = clip(&input).expect("cut");
        let frames = cuts.items()[0].at("keyframes").items();
        for (frame, left) in frames.iter().zip([100., 0.]) {
            let inset = frame.at("value").at("clips").items()[0]
                .at("shape")
                .at("inset");
            assert_eq!(inset.at("left").at("value").number(), Some(left));
            assert_eq!(inset.at("right").at("value").number(), Some(0.));
        }
    }
}
