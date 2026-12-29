//! The buttons of a dialog: their order, the default one and the way out.
use super::*;

fn button(label: &str, more: V) -> V {
    let mut given = more;
    given["_"] = json!(label);
    json!({"type":"SwiftUI.Button","arguments":given})
}
fn plain(label: &str) -> V {
    button(label, json!({}))
}
/// The rule of this dialog class, held as `rules`.
fn dialog(platform: &str, kind: &str) -> V {
    call_as("rules", "content.contentRules", json!([platform, kind]))
}
fn slots(given: V, platform: &str) -> V {
    call(
        "actions.widgets.dialog",
        json!([given, reference("rules.exact.$dialog"), platform]),
    )
}
/// The buttons that the dialog shows, `*` after the one that Return presses.
fn shown(reply: &V) -> Vec<String> {
    list(&value(reply)["actions"])
        .iter()
        .map(|button| {
            let given = &button["arguments"];
            assert_eq!(given["controlSize"], "large", "{button}");
            let label = ["_", "title"]
                .iter()
                .find_map(|key| given.get(key).and_then(V::as_str))
                .expect("a label");
            let mark = match given.get("dialogRole").and_then(V::as_str) {
                Some("default") => "*",
                Some("destructive") => "!",
                Some(_) | None => "",
            };
            format!("{label}{mark}")
        })
        .collect()
}
fn check(kind: &str, cases: &[(V, &[&str])]) {
    let mut steps = vec![dialog("macos", kind)];
    steps.extend(
        cases
            .iter()
            .map(|(actions, _)| slots(json!({"actions":actions}), "macos")),
    );
    let rows = run(steps);
    assert!(value(&rows[0])["exact"]["$dialog"].is_object());
    for ((actions, expected), row) in cases.iter().zip(&rows[1..]) {
        assert_eq!(shown(row), *expected, "{actions}");
    }
}

// What SwiftUI put into the panels that the AppKit reference host took from it.
#[test]
fn swiftui_picks_the_default_button_of_an_alert_and_adds_the_way_out() {
    let cancel = button("C", json!({"role":"cancel"}));
    let destroy = button("D", json!({"role":"destructive"}));
    let chosen = button(
        "B",
        json!({"keyboardShortcut":"KeyboardShortcut.defaultAction"}),
    );
    check(
        "SwiftUI.Alert",
        &[
            (json!([]), &["OK*"]),
            (json!([plain("A"), plain("B")]), &["A*", "B"]),
            (json!([plain("A"), destroy]), &["A*", "D!", "Cancel"]),
            (json!([destroy, plain("B")]), &["D!", "B", "Cancel"]),
            (json!([cancel, plain("B")]), &["B*", "C"]),
            (json!([cancel]), &["C"]),
            (json!([destroy, cancel, plain("B")]), &["D!", "B", "C"]),
            (json!([plain("A"), chosen]), &["A", "B*"]),
        ],
    );
}

#[test]
fn a_confirmation_dialog_of_swiftui_always_has_a_way_out() {
    let no = button("No", json!({"role":"cancel"}));
    check(
        "SwiftUI.ActionSheet",
        &[
            (json!([plain("A"), plain("B")]), &["A*", "B", "Cancel"]),
            (json!([plain("A"), no]), &["A*", "No"]),
            (json!([]), &["OK*"]),
        ],
    );
}

#[test]
fn appkit_knows_the_way_out_of_an_alert_by_its_title() {
    check(
        "AppKit.NSAlert",
        &[
            (json!(["A", "Cancel", "B"]), &["A*", "B", "Cancel"]),
            (json!(["Cancel", "A", "B"]), &["A", "B", "Cancel"]),
            (json!([]), &["OK*"]),
        ],
    );
}

#[test]
fn a_text_field_among_the_actions_stands_above_the_buttons() {
    let field = json!({"type":"SwiftUI.TextField","arguments":{}});
    let rows = run(vec![
        dialog("macos", "SwiftUI.Alert"),
        slots(json!({"actions":[field, plain("A")]}), "macos"),
    ]);
    let found = value(&rows[1]);
    assert_eq!(found["content"], json!([field]));
    assert_eq!(list(&found["actions"]).len(), 1);
}

#[test]
fn a_page_that_draws_the_buttons_itself_takes_only_what_they_say() {
    let picture = json!({"type":"SwiftUI.Label","arguments":{"_":"New"}});
    let labelled = json!({"type":"SwiftUI.Button","arguments":{"label":[picture]}});
    let rows = run(vec![
        dialog("ios", "SwiftUI.DocumentLaunchView"),
        slots(json!({"actions":[plain("Open"), labelled]}), "ios"),
        slots(json!({"title":["Notes"]}), "ios"),
    ]);
    assert_eq!(value(&rows[1])["actions"], json!(["Open", picture]));
    assert_eq!(value(&rows[2]), &json!({"title":["Notes"]}));
}
