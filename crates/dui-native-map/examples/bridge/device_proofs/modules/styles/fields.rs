//! The lines of a text field, the places in a `Stepper` and the builders that
//! replace arguments.
use super::*;

fn arguments(kind: &str, args: V) -> V {
    json!([
        {"platform":"flutter","type":kind,"arguments":args,"location":{"file":"app","line":1,"column":1}},
        {"$log":"convert","fresh":{"style":[],"unresolvedStyle":[]}}
    ])
}
fn tree(kind: &str, args: V) -> V {
    call("content-host.controlTree", arguments(kind, args))
}
/// The tree, and its serialized text.
fn tree_text(kind: &str, args: V) -> [V; 2] {
    [
        call_as("tree", "content-host.controlTree", arguments(kind, args)),
        text(reference("tree")),
    ]
}
/// Every reported gap, parents first.
fn gaps(node: &V) -> Vec<&str> {
    nodes(node)
        .into_iter()
        .flat_map(|n| items(n, "unresolvedStyle"))
        .map(|d| d["reason"].as_str().expect("reason"))
        .collect()
}
fn first_gap(node: &V, word: &str) {
    let gaps = gaps(node);
    let first = gaps.first().expect("a gap");
    assert!(first.contains(word), "{first}");
}

#[test]
fn a_text_field_is_one_line_tall_unless_the_app_says_more_or_lets_it_grow() {
    let mut checks = Checks::default();
    for (args, expected) in [
        (json!({}), json!({})),
        (json!({"maxLines":1}), json!({})),
        (
            json!({"maxLines":3}),
            json!({"lines":3,"most-lines":3,"hint-lines":3}),
        ),
        (
            json!({"minLines":2,"maxLines":4}),
            json!({"lines":2,"most-lines":4,"hint-lines":4}),
        ),
        // `null` is the word for "as many as the text needs", not the same as no word.
        (
            json!({"maxLines":null}),
            json!({"most-lines":0,"hint-lines":0}),
        ),
    ] {
        checks.then(vec![tree("material.TextField", args)], move |r| {
            let control = &r[0]["control"];
            let numbers = if absent(control, "numbers") {
                json!({})
            } else {
                control["numbers"].clone()
            };
            assert_eq!(numbers, expected);
        });
    }
    checks.then(
        vec![tree("material.TextField", json!({"maxLines":"many"}))],
        |r| first_gap(&r[0], "maxLines"),
    );
    checks.finish();
}

#[test]
fn a_field_with_an_empty_text_shows_its_placeholder_and_its_label_rests_in_it() {
    let mut checks = Checks::default();
    for (words, keys) in [
        ("", vec!["placeholder"]),
        (" ", vec!["placeholder", "text"]),
    ] {
        let controller = node("widgets.TextEditingController", json!({"text":words}));
        let decoration = node("material.InputDecoration", json!({"hintText":"Hint"}));
        checks.then(
            vec![
                call_as(
                    "field",
                    "content-host.controlTree",
                    arguments(
                        "material.TextField",
                        json!({"controller":controller,"decoration":decoration}),
                    ),
                ),
                text(reference("field.control.slots")),
            ],
            move |r| {
                // The text has exactly these slots, in this order.
                let slots = &r[0]["control"]["slots"];
                let entries: Vec<_> = keys
                    .iter()
                    .map(|key| {
                        assert!(!absent(slots, key), "{key}");
                        format!("\"{key}\":{}", slots[key])
                    })
                    .collect();
                assert_eq!(r[1], format!("{{{}}}", entries.join(",")));
            },
        );
    }
    checks.finish();
}

fn step(title: &str, more: V) -> V {
    let mut args = more;
    args["title"] = json!(title);
    args["content"] = json!(format!("{title} content"));
    node("material.Step", args)
}
fn stepper_args(more: V) -> V {
    let mut args = more;
    args["steps"] = json!([
        step("A", json!({"isActive":true})),
        step("B", json!({})),
        step("C", json!({}))
    ]);
    args
}
fn stepper(more: V) -> V {
    tree("material.Stepper", stepper_args(more))
}
fn step_numbers(node: &V) -> Vec<&V> {
    items(node, "children")
        .iter()
        .filter(|c| c["control"]["kind"] == "step")
        .map(|c| &c["control"]["numbers"])
        .collect()
}

#[test]
fn a_step_learns_its_place_from_the_list_and_only_the_current_one_is_open() {
    let mut checks = Checks::default();
    checks.then(
        vec![
            stepper(json!({"currentStep":1,"onStepContinue":true})),
            stepper(json!({})),
        ],
        |r| {
            assert_eq!(
                step_numbers(&r[0]),
                [
                    &json!({"first-step":1}),
                    &json!({"after-active":1,"open":1,"can-continue":1}),
                    &json!({"last-step":1}),
                ]
            );
            let steps = step_numbers(&r[1]);
            assert_eq!(steps.len(), 3);
            assert_eq!(steps[0]["open"], 1);
            assert!(absent(steps[1], "open") && absent(steps[2], "open"));
        },
    );
    checks.finish();
}

#[test]
fn the_current_step_is_not_active_for_being_current() {
    let mut checks = Checks::default();
    checks.then(vec![stepper(json!({"currentStep":1}))], |r| {
        let states: Vec<_> = items(&r[0], "children")
            .iter()
            .take(2)
            .map(|c| items(&c["control"], "state"))
            .collect();
        assert_eq!(states, [&[json!("selected")][..], &[]]);
    });
    checks.finish();
}

#[test]
fn in_a_stepper_that_lies_the_open_content_belongs_to_the_list() {
    let args = stepper_args(json!({"type":"StepperType.horizontal","currentStep":2}));
    let mut checks = Checks::default();
    checks.then(tree_text("material.Stepper", args).into(), |r| {
        assert_eq!(r[0]["control"]["numbers"]["lying"], 1);
        let steps = step_numbers(&r[0]);
        assert_eq!(steps.len(), 3);
        for numbers in steps {
            assert_eq!(numbers["lying"], 1);
            assert!(absent(numbers, "open") || numbers["open"] == 0);
        }
        let text = r[1].as_str().expect("text");
        assert!(text.contains("C content"));
        assert!(!text.contains("A content"));
    });
    checks.finish();
}

#[test]
fn steps_that_are_not_known_stay_open() {
    let mut checks = Checks::default();
    for args in [
        json!({"steps":"stepsOfTheApp()"}),
        json!({"steps":[step("A", json!({}))],"currentStep":"_index"}),
    ] {
        checks.then(vec![tree("material.Stepper", args)], |r| {
            first_gap(&r[0], "steps")
        });
    }
    checks.finish();
}

#[test]
fn the_own_result_of_a_builder_replaces_the_arguments_that_it_makes_useless() {
    let decorated = node("material.InputDecoration", json!({"labelText":"Built"}));
    let menu = |builder: Option<V>| {
        let mut args = json!({"label":"Usual"});
        if let Some(builder) = builder {
            args["decorationBuilder"] = builder;
        }
        Vec::from(tree_text("material.DropdownMenu", args))
    };
    let has = |row: &V, word: &str| row.as_str().expect("text").contains(word);
    let mut checks = Checks::default();
    checks.then(menu(None), move |r| assert!(has(&r[1], "Usual")));
    checks.then(menu(Some(decorated)), move |r| {
        assert!(has(&r[1], "Built"));
        assert!(!has(&r[1], "Usual"));
    });
    // Without its result the builder is reported, and nothing is dropped for it.
    checks.then(menu(Some(json!("_decorate"))), move |r| {
        first_gap(&r[0], "decorationBuilder");
        assert!(has(&r[1], "Usual"));
    });
    checks.finish();
}
