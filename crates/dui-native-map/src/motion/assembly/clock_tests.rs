//! Independent expectations for resource clocks and selection failures.
use super::*;
use serde_json::{Value, json};

fn plan(action: Action, input: Value) -> Read<F> {
    action.read(&serde_json::from_value(input).expect("assembly facts"))
}

fn side(transition: Value) -> Value {
    json!({"attribute":"windowEnterTransition","theme":"Theme.Material",
      "items":{"windowEnterTransition":"side"},"density":2,"root":[0,0,40,60],
      "node":[0],"views":[{"box":[0,0,40,60]}],"transitions":{"side":transition}})
}

#[test]
fn sequential_children_start_one_frame_after_the_last_drawn_frame() {
    let sequence = |child: Value| {
        side(
            json!({"type":"transitionSet","arguments":{"transitionOrdering":"sequential"},"children":[child,{"type":"fade","arguments":{"duration":7}}]}),
        )
    };
    let fade = |duration: f64| json!({"type":"fade","arguments":{"duration":duration}});
    for (duration, end) in [
        (0., 27.),
        (19.999, 47.),
        (20., 47.),
        (20.001, 67.),
        (40., 67.),
    ] {
        let mut f = sequence(fade(duration));
        f["refreshRate"] = json!(50);
        assert_eq!(plan(Action::Length, f), Ok(n(end)));
    }
    assert_eq!(
        plan(Action::Length, sequence(json!({"type":"changeBounds"}))),
        Ok(n(7.))
    );
    assert!(
        plan(Action::Length, sequence(fade(0.)))
            .expect_err("unknown rate")
            .contains("refresh rate")
    );
}

#[test]
fn popup_distinguishes_unknown_and_explicitly_empty_anchors() {
    let mut f = json!({"attribute":"popupEnterTransition","items":{"popupEnterTransition":"fade"},"transitions":{"fade":{"type":"fade","arguments":{"duration":12}}},"size":[12,20],"density":2});
    assert!(
        plan(Action::Popup, f.clone())
            .expect_err("missing anchor")
            .contains("anchor")
    );
    f["epicenter"] = Value::Null;
    assert_eq!(
        plan(Action::Popup, f).expect("empty anchor").items().len(),
        1
    );
}

#[test]
fn only_the_selected_explode_target_requires_a_direction() {
    let mut f = side(json!({"type":"explode"}));
    f["views"] = json!([{"box":[0,0,40,60]},{"box":[1,1,6,6]}]);
    assert!(
        plan(Action::Window, f.clone())
            .expect_err("centred")
            .contains("random direction")
    );
    f["node"] = json!([1]);
    assert_eq!(plan(Action::Window, f).expect("offset").items().len(), 2);
}

#[test]
fn list_and_single_column_grid_delays_match_at_either_end() {
    for i in [0, 1, 7] {
        for (order, index) in [("normal", i), ("reverse", 7 - i)] {
            for (kind, place) in [
                ("layoutAnimation", json!({"index":i,"count":8})),
                (
                    "gridLayoutAnimation",
                    json!({"row":i,"column":0,"rows":8,"columns":1}),
                ),
            ] {
                let f = json!({"platform":"Android","controller":{"type":kind,"arguments":{"delay":0.25,"rowDelay":0.25,"animationOrder":order}},"place":place,"animation":{"arguments":{"duration":100}}});
                assert_eq!(plan(Action::Delay, f), Ok(n(f64::from(index * 25))));
            }
        }
    }
}

#[test]
fn unknown_slide_edge_has_no_length_and_identifies_the_selected_failure() {
    let f = side(json!({"type":"slide","arguments":{"slideEdge":"missing"}}));
    assert_eq!(plan(Action::Length, f.clone()), Ok(text("NaN")));
    assert!(
        plan(Action::Window, f)
            .expect_err("bad edge")
            .contains("edge of the slide is not known: missing")
    );
}

#[test]
fn overlap_offsets_apply_once_and_only_when_requested() {
    let mut f = side(json!({"type":"slide","arguments":{"slideEdge":"start"}}));
    f["waitsMs"] = json!(12);
    for (overlap, delay) in [(true, 0.), (false, 12.)] {
        f["items"]["windowAllowEnterTransitionOverlap"] = json!(overlap);
        let rows = plan(Action::Window, f.clone()).expect("slide");
        let [row] = rows.items() else {
            panic!("one slide")
        };
        assert_eq!(args(row.at("spec")).at("startOffset").number(), Some(delay));
        assert!(!row.has("wait"));
    }
}

#[test]
fn android_host_layout_offsets_include_the_set_start_only_once() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/native-motion/android.json"
    ))
    .expect("recorded offsets");
    let mut count = 0;
    for (name, take) in data["takes"]
        .as_object()
        .expect("takes")
        .iter()
        .filter(|(k, _)| k.starts_with("layout-"))
    {
        count += 1;
        let grid = name.starts_with("layout-grid");
        let mut controller = json!({"type":"layoutAnimation","arguments":take["given"]});
        if grid {
            controller["type"] = json!("gridLayoutAnimation");
            controller["arguments"]["columnDelay"] = json!("50%");
            controller["arguments"]["rowDelay"] = json!("25%");
        }
        let (animation, offset) = if name == "layout-set" {
            (
                json!({"type":"set","children":[{"arguments":{"duration":200}},{"arguments":{"duration":400,"startOffset":100}}]}),
                50,
            )
        } else {
            (json!({"type":"alpha","arguments":{"duration":300}}), 0)
        };
        let frames = take["frames"].as_array().expect("frames");
        for frame in frames {
            let i = frame[0].as_u64().expect("index");
            let place = if grid {
                json!({"row":i/3,"column":i%3,"columns":3,"rows":2})
            } else {
                json!({"index":i,"count":frames.len()})
            };
            let input = json!({"platform":"Android","controller":controller,"animation":animation,"place":place,"offset":offset});
            let result = plan(Action::LayoutStart, input).expect("child start");
            assert_eq!(
                result.at("start").number(),
                frame[1].as_f64(),
                "{name} child {i}"
            );
        }
    }
    assert_eq!(count, 8);
}

#[test]
fn selector_prefers_a_later_direct_transition_over_a_reversible_one() {
    let mut f = json!({"fromId":"b","toId":"a","transitions":[{"fromId":"a","toId":"b","reversible":"true"},{"fromId":"c","toId":"a"}]});
    assert_eq!(
        plan(Action::Choose, f.clone()),
        Ok(obj([("index", n(0.)), ("reversed", F::Bool(true))]))
    );
    f["transitions"]
        .as_array_mut()
        .expect("rules")
        .push(json!({"fromId":"b","toId":"a"}));
    assert_eq!(
        plan(Action::Choose, f),
        Ok(obj([("index", n(2.)), ("reversed", F::Bool(false))]))
    );
}
