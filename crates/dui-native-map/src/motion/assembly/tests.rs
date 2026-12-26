use super::*;

fn read(action: Action, raw: &str) -> Read<F> {
    action.read(&serde_json::from_str(raw).expect("resource"))
}
#[test]
fn empty_children_do_not_consume_a_frame_or_repeat_the_delay() {
    let plan=read(Action::Window,r#"{"attribute":"fragmentEnterTransition","items":{"fragmentEnterTransition":"x"},"root":[0,0,30,30],"views":[{"box":[1,1,10,8]}],"node":[0],"transitions":{"x":{"type":"transitionSet","arguments":{"transitionOrdering":"sequential","startDelay":9},"children":[{"type":"changeBounds"},{"type":"fade"}]}}}"#).expect("one animation");
    let [row] = plan.items() else {
        panic!("one fade")
    };
    assert_eq!(args(row.at("spec")).at("startOffset").number(), Some(0.));
}
#[test]
fn paired_axes_need_a_common_clock() {
    let plan = read(
        Action::Parts,
        r#"{"items":[{"key":"scaleX","node":0,"track":{"part":"scale"},"timing":{"durationMs":1}},{"key":"scaleY","node":0,"track":{"part":"scale"},"timing":{"durationMs":2}}]}"#,
    );
    assert!(plan.expect_err("different clocks").ends_with(": scale"))
}
#[test]
fn an_unbounded_child_cannot_advance_a_sequential_clock() {
    let result = read(
        Action::Vector,
        r#"{"targets":[{"name":"v","animation":{"type":"set","arguments":{"ordering":"sequentially"},"children":[{"type":"objectAnimator","arguments":{"repeatCount":-1}}]}}],"nodes":{"v":{"type":"vector"}}}"#,
    );
    assert!(result.expect_err("no end").contains("repeats without end"))
}
#[test]
fn selector_rejects_an_infinite_clock_before_missing_pictures() {
    let result = read(
        Action::Swap,
        r#"{"times":[{"iterations":"infinite","durationMs":25}]}"#,
    );
    assert!(result.expect_err("no swap").contains("without end"))
}
#[test]
fn an_exclusion_beats_an_inclusion_but_each_row_reads_one_attribute() {
    let data:F=serde_json::from_str(r#"{"children":[{"type":"targets","children":[{"arguments":{"targetId":"@id/a","excludeId":"a"}},{"arguments":{"excludeName":"b"}}]}]}"#).expect("targets");
    let mut view = obj([("id", text("@+id/a"))]);
    assert_eq!(views::takes(&data, &view), Ok(true));
    view.put("transitionName", text("b"));
    assert_eq!(views::takes(&data, &view), Ok(false));
}
#[test]
fn views_with_ambiguous_names_match_in_the_next_pass() {
    let f:F=serde_json::from_str(r#"{"before":[{"transitionName":"x","id":"a","box":[0,0,2,3]},{"transitionName":"x","id":"b","box":[0,0,4,5]}],"after":[{"transitionName":"x","id":"b","box":[0,0,4,5]}]}"#).expect("scenes");
    let list = views::change(&f, &F::Null).expect("matched pair");
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].string("phase"), Some("exit"));
    assert!(yes(&list[1], "stays"));
}

#[test]
fn endpoints_keep_the_first_missing_easing_and_every_interior_frame() {
    let plan = read(
        Action::Endpoints,
        r#"[{"offset":0},{"offset":0},{"offset":0.4},{"offset":1,"defined":true}]"#,
    )
    .expect("frame plan");
    assert!(yes(&plan, "start"));
    assert!(no(&plan, "end"));
    assert_eq!(plan.at("easing"), &n(0.));
    assert_eq!(plan.at("indices"), &numbers([2., 3.]));
}
#[test]
fn resize_distinguishes_explicit_disable_and_suffix_exclusions() {
    for (name, disabled, resize) in [
        ("Slide", false, true),
        ("Slide", true, false),
        ("Fade.None", false, false),
    ] {
        let result = Action::Resize
            .read(&obj([
                ("disabled", F::Bool(disabled)),
                ("rule", obj([("unless", obj([("move", text("none"))]))])),
                ("names", obj([("move", text(name))])),
            ]))
            .expect("resize");
        assert_eq!(result, F::Bool(resize));
    }
}
#[test]
fn stack_order_needs_both_phases_only_when_indices_differ() {
    let mut v = obj([("target", n(0.)), ("phases", F::List(vec![text("enter")]))]);
    assert_eq!(Action::Stack.read(&v), Ok(obj([])));
    v.put("initial", n(3.));
    assert!(
        Action::Stack
            .read(&v)
            .expect_err("missing exit")
            .contains("both")
    );
    v.put(
        "phases",
        F::List(vec![text("enter"), text("enter"), text("exit")]),
    );
    let plan = Action::Stack.read(&v).expect("ordered");
    assert!(plan.has("0") && !plan.has("1") && plan.has("2"));
}

#[test]
fn custom_widgets_select_their_reader_before_generic_argument_validation() {
    let custom = read(
        Action::Widget,
        r#"{"platform":"ios","type":"UITextCursorView","given":{"opaque":false}}"#,
    )
    .expect("cursor");
    assert_eq!(custom.string("handler"), Some("mark"));
    assert!(!custom.has("values"));
    let general = read(
        Action::Widget,
        r#"{"platform":"Compose","type":"AnimatedContent","given":{"opaque":false}}"#,
    )
    .expect_err("unknown argument");
    assert!(general.ends_with(": opaque"));
    let reverse = read(
        Action::Widget,
        r#"{"platform":"Flutter","type":"AnimatedCrossFade","backwards":true,"given":{}}"#,
    )
    .expect("reverse");
    assert_eq!(reverse.string("handler"), Some("phases"));
    assert!(reverse.at("rule").has("enter"));
    assert!(!reverse.at("rule").has("back"));
}
