use super::*;

fn run(action: Action, raw: &str) -> Read<F> {
    action.read(&serde_json::from_str(raw).expect("preparation input"))
}

#[test]
fn a_container_move_is_on_every_written_frame() {
    let out=run(Action::Track,r#"{"platform":"Android","rule":{"part":"translate"},"unit":"px","frames":[{},{"value":0},{"previous":true},{"value":[{"container":0.5,"fraction":-0.25},4]}]}"#).expect("track");
    let [missing, zero, same, end] = out.items() else {
        panic!("four frames")
    };
    assert_eq!(missing, &F::Null);
    assert_eq!(zero, same);
    assert_eq!(zero.at("operations").items().len(), 2);
    let [first, last] = end.at("operations").items() else {
        panic!("two translations")
    };
    assert_eq!(get(first.at("translateInContainer"), "x"), Ok(50.));
    assert_eq!(get(last.at("translate").at("x"), "value"), Ok(-25.));
    assert_eq!(last.at("translate").at("y").string("unit"), Some("px"));
}

#[test]
fn direction_and_origin_are_separate() {
    assert_eq!(
        run(
            Action::Point,
            r#"{"value":"Alignment.TopStart","rtl":true}"#
        ),
        Ok(numbers([1., 0.]))
    );
    assert_eq!(
        run(
            Action::Point,
            r#"{"value":{"horizontalBias":0.5,"verticalBias":-1},"rtl":true}"#
        ),
        Ok(numbers([0.25, 0.]))
    );
    let slide=run(Action::Slide,r#"{"side":"start","rtl":true,"alignment":"TopStart","share":{"fraction":0.5},"enter":true}"#).expect("slide");
    assert_eq!(get(&slide.items()[0], "fraction"), Ok(-0.5));
    assert!(
        run(
            Action::Slide,
            r#"{"side":"left","alignment":"center","share":{}}"#
        )
        .is_err()
    );
    assert!(run(Action::Pivot, r#"{"origin":[0,0],"pivot":[1],"frames":[]}"#).is_err());
}

#[test]
fn android_values_keep_the_resource_radix_and_alpha_order() {
    assert_eq!(
        run(Action::Color, r##""#80fe1100""##),
        Ok(numbers([254., 17., 0., 128.]))
    );
    assert_eq!(run(Action::Color, r##""#😄""##), Ok(F::Null));
    let part = run(Action::Resource, r#"{"value":"110%p","moves":true}"#).expect("relative move");
    assert_eq!(get(&part, "container"), Ok(1.0999755859375));
    assert!(run(Action::Resource, r#"{"value":"10%p"}"#).is_err());
    assert!(run(Action::Resource, r#"{"value":"1.2.3dp"}"#).is_err());
    assert!(run(Action::VectorInput, r#"{"node":"path","key":"scaleX"}"#).is_err());
}

#[test]
fn spans_keep_source_order_at_shared_offsets() {
    let plan=run(Action::Offsets,r#"{"spans":true,"frames":[{"relativeStartTime":0.5,"relativeDuration":0.5},{"relativeStartTime":0,"relativeDuration":0.5}]}"#).expect("spans");
    let indices: Vec<_> = plan.items().iter().map(|v| v.at("index").clone()).collect();
    assert_eq!(F::List(indices), numbers([1., 0., 1., 0.]));
    assert!(yes(&plan.items()[1], "previous"));
    assert!(run(Action::Offsets, r#"{"durationMs":0,"frames":[{"at":0}]}"#).is_err());
    assert!(run(Action::Durations, "[0,0]").is_err());
    assert!(run(Action::Durations, "[1,null]").is_err());
    assert!(
        run(
            Action::VectorClock,
            r#"{"reverse":true,"times":[{"iterations":"infinite"}]}"#
        )
        .is_err()
    );
}

#[test]
fn layer_and_body_expansion_rejects_unbounded_or_invalid_inputs() {
    assert_eq!(
        run(Action::Steps, r#"{"seconds":1e40,"step":0.01}"#),
        Err(LIMIT.to_owned())
    );
    assert!(run(Action::Trace, r#"{"places":[[1,2,3],[1,2]],"step":0.01}"#).is_err());
    assert_eq!(
        run(
            Action::Pile,
            r#"{"timing":{"durationMs":1,"iterations":65537},"frames":[{"offset":0,"value":1}]}"#
        ),
        Err(LIMIT.to_owned())
    );
    assert!(
        run(
            Action::Group,
            r#"{"total":0,"timing":{"durationMs":1},"frames":[{"offset":0}]}"#
        )
        .is_err()
    );
    assert!(run(Action::Added, r#"{"scale":true,"frames":[{"value":1},{}]}"#).is_err());
    assert!(run(Action::Ends, r#"{"by":1}"#).is_err());
    assert_eq!(
        run(Action::Ends, r#"{"to":0,"by":2}"#),
        Ok(F::object([("from", number(-2.)), ("to", number(0.))]))
    );
}

#[test]
fn recorded_transition_pivots_keep_their_original_track_values() {
    let mut checked = 0;
    for line in include_str!("../../../tests/motion_preparation.jsonl").lines() {
        let row: F = serde_json::from_str(line).expect("recorded preparation");
        let [name, args, expected] = row.items() else {
            panic!("bad row")
        };
        let part = match name.text() {
            Some("scaleTracks") => "scale",
            Some("rotateTracks") => "rotate",
            _ => continue,
        };
        let [platform, frames, pivot] = args.items() else {
            panic!("missing transform")
        };
        let amounts = Action::Track
            .read(&F::object([
                ("platform", platform.clone()),
                ("rule", F::object([("part", text(part))])),
                ("frames", frames.clone()),
            ]))
            .expect("amounts");
        let tracks = expected.at("ok").items();
        assert_eq!(tracks[0].string("part"), Some(part));
        assert_eq!(
            amounts.items().len(),
            tracks[0].at("keyframes").items().len()
        );
        for (amount, frame) in amounts
            .items()
            .iter()
            .zip(tracks[0].at("keyframes").items())
        {
            assert_eq!(amount, frame.at("value"), "{line}");
        }
        let shifted = Action::Pivot
            .read(&F::object([
                ("pivot", pivot.clone()),
                ("origin", numbers([0.5, 0.5])),
                ("rotate", F::Bool(part == "rotate")),
                ("frames", frames.clone()),
            ]))
            .expect("pivot");
        assert_eq!(shifted == F::Null, tracks.len() == 1, "{line}");
        checked += 1;
    }
    assert_eq!(checked, 4);
}
