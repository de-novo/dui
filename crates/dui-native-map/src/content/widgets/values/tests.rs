use super::{Action, F, index, text};

#[test]
fn marks_keep_partial_state_and_the_last_variant() {
    let input: F=serde_json::from_str(r#"{
        "rule":{"marks":{"a":["state checked","variant first"],"b":["number depth=2","variant last"]}},
        "value":["Class.a","b","missing"]
    }"#).expect("marks input");
    let writes = Action::Marks.read(&input);
    assert_eq!(writes.answer, Some(F::Bool(false)));
    assert_eq!(writes.states, [text("checked")]);
    assert_eq!(writes.fields.at("variant"), &text("last"));
    assert_eq!(writes.numbers.at("depth"), &index(2));
}

#[test]
fn an_unavailable_callback_is_distinct_from_an_explicit_null_result() {
    let rule = F::object([("through", text("result"))]);
    let run = |value| {
        Action::Through.read(&F::object([
            ("rule", rule.clone()),
            ("arguments", F::object([("result", value)])),
        ]))
    };
    assert_eq!(
        run(F::object([("\0undefined", F::Bool(true))])).answer,
        Some(F::Bool(false))
    );
    assert_eq!(run(F::Null).answer, None);
}

#[test]
fn a_bad_fit_still_replaces_the_previous_picture() {
    let input: F = serde_json::from_str(
        r#"{
        "rule":{"slot":"image","over":true,"fitted":"fit"},
        "value":{"type":"Image"},"arguments":{"fit":"unknown"}
    }"#,
    )
    .expect("slot input");
    let writes = Action::Slot.read(&input);
    assert_eq!(writes.answer, Some(F::Bool(false)));
    assert_eq!(writes.replaced.as_deref(), Some("image"));
    assert_eq!(writes.reset_slot.as_deref(), Some("image"));
    assert!(writes.slots.is_empty());
}

#[test]
fn counted_slots_are_bounded_before_any_write() {
    let read = |n| {
        Action::Length.read(&F::object([
            (
                "rule",
                F::object([("length", text("content")), ("item", text("segment"))]),
            ),
            ("prior", F::List(vec![text("first")])),
            ("value", F::numeric(n)),
        ]))
    };
    let limit = super::MAX_SLOT_ITEMS as f64;
    for n in [limit + 1., f64::from(u32::MAX), -1., 1.5] {
        let writes = read(n);
        assert_eq!(writes.answer, Some(F::Bool(false)));
        assert!(writes.slots.is_empty() && writes.reset_slot.is_none());
    }
    let full = read(limit);
    assert_eq!(full.slots[0].1.len(), super::MAX_SLOT_ITEMS);
    assert_eq!(full.slots[0].1[0], text("first"));
    assert!(read(0.).slots[0].1.is_empty());
}
