//! Select host values without serializing their object graphs.
use super::*;

pub(super) fn previous(v: &F) -> Read<F> {
    let mut source = F::Null;
    let mut indices = Vec::new();
    for (index, previous) in v.items().iter().enumerate() {
        if previous != &F::Bool(true) {
            source = number(index as f64);
        }
        indices.push(source.clone());
    }
    Ok(F::List(indices))
}

pub(super) fn mark(v: &F) -> Read<F> {
    let mut frames = Vec::new();
    let blink = yes(v, "blink");
    let hold = F::object([
        ("kind", text("steps")),
        ("count", number(1.)),
        ("position", text("jumpEnd")),
    ]);
    for row in v.at("steps").items() {
        let [offset, share, rest @ ..] = row.items() else {
            return Err(INVALID.into());
        };
        let mut frame = F::object([("offset", offset.clone()), ("share", share.clone())]);
        if blink {
            frame.put("easing", hold.clone());
        } else if let Some(points @ F::List(_)) = rest.first() {
            frame.put(
                "easing",
                F::object([("kind", text("cubicBezier")), ("points", points.clone())]),
            );
        }
        frames.push(frame);
    }
    let mut timing = F::object([("durationMs", v.at("duration").clone())]);
    if blink {
        let first = frames.first().ok_or(INVALID)?.at("share").clone();
        frames.push(F::object([("offset", number(1.)), ("share", first)]));
        timing.put("iterations", text("infinite"));
    }
    Ok(F::object([("timing", timing), ("shares", F::List(frames))]))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(s: &str) -> F {
        serde_json::from_str(s).expect("valid test fact")
    }
    #[test]
    fn missing_previous_stays_unset_until_a_real_value() {
        assert_eq!(
            previous(&input("[true,false,true,true,false]")),
            Ok(input("[null,1,1,1,4]"))
        );
    }
    #[test]
    fn blinking_repeats_the_initial_share_without_a_final_hold() {
        let plan = mark(&input(
            r#"{"duration":500,"steps":[[0,1],[0.5,0]],"blink":true}"#,
        ))
        .expect("mark");
        assert_eq!(plan.at("timing").string("iterations"), Some("infinite"));
        let frames = plan.at("shares").items();
        assert_eq!(frames[0].at("easing").string("position"), Some("jumpEnd"));
        assert_eq!(frames[2], input(r#"{"offset":1,"share":1}"#));
    }
}
