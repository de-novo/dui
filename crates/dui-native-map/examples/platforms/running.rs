//! Animators that the application holds, turns around or lets go on, and transitions that a finger
//! drives, against what UIKit shows: scripts/platforms/uikit-motion.mjs records these in
//! fixtures/native-motion/uikit-running.json.
use super::*;

fn rows() -> &'static V {
    &read("fixtures/native-motion/uikit-running.json")["rows"]
}
fn from() -> V {
    json!({"syntax": "call", "text": "sample", "location": {"file": "a", "line": 1, "column": 1, "start": 0, "end": 6}})
}
fn convert(spec: impl Js) -> V {
    convert_motion(
        json!([{"from": from(), "platform": "iOS", "motion": "change", "inputs": ["UIView.alpha"], "spec": spec}]),
        json!({"target": "card"}),
    )
}
/// UIKit starts what goes on up to this many milliseconds after the call.
const LATE: u32 = 25;
#[test]
fn what_goes_on_is_where_uikit_has_it() {
    for row2 in list(&rows()) {
        let made3 = convert(&row2["facts"][0]["spec"]);
        check(&made3["unresolved"], &json!([]), word(&row2["name"]));
        let best = farthest_at_best(
            &made3["animations"][0],
            &row2["at"],
            LATE,
            f64::NEG_INFINITY,
        );
        assert!(best < 0.001, "{}: {best}", say(&row2["name"]));
    }
}

#[test]
fn an_animator_that_the_application_ends_shows_the_place_it_names() {
    fn animator(final_position: impl Js) -> V {
        json!({"type": "UIViewPropertyAnimator", "arguments": {"duration": 1, "curve": "linear", "fractionComplete": 0.3, "finalPosition": final_position}})
    }
    fn ends(position: impl Js) -> V {
        convert(animator(&position))["animations"][0].clone()
    }
    same!(
        json!([progress_at(ends("end"), 0), progress_at(ends("start"), 0)]),
        [1, 0]
    );
    assert!((progress_at(ends("current"), 400) - 0.3).abs() < 1e-9);
}
