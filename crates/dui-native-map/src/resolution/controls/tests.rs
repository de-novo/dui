use super::*;
use serde_json::{Value, json};

fn fact(value: Value) -> F {
    serde_json::from_value(value).expect("valid observations")
}
fn read(action: Action, value: Value) -> F {
    action.read(&fact(value)).expect("a plan")
}

#[test]
fn the_last_member_wins_but_a_negative_observation_is_not_another_state() {
    let states = read(
        Action::States,
        json!({
            "members":["state"],"custom":["app"],
            "facts":{"style.isChecked":{"state":"toggle","is":"On"},"style.disabled":{"state":"enabled","not":true}},
            "around":[{"path":"style.isChecked","value":true},{"path":"state","members":[["isChecked",false],["disabled",true]]},
                {"path":"app","members":[["own",false]]}]
        }),
    );
    assert_eq!(states.at("enabled").at("value"), &F::Bool(false));
    assert_eq!(states.at("own").at("value"), &F::Bool(false));
    let check = |target| {
        read(
            Action::Block,
            json!({"rule":{"state":"toggle","is":target},"known":states}),
        )
    };
    assert_eq!(check("On"), F::Bool(false));
    assert!(check("Off").has("problem"));
    assert_eq!(
        read(Action::Block, json!({"active":0,"rule":{"byKey":true}})),
        F::Bool(false)
    );
}

#[test]
fn replacement_precedes_defaults_prepend_and_hide() {
    let slots = read(
        Action::Slots,
        json!({
            "groups":[{"slots":{"title":[1],"content":[2],"hide":[3]}},{"replaced":["title"],"slots":{"title":[],"content":[4]}}],
            "defaults":{"content":[9],"title":[8]},"first":[[5,6],[7]],"hidden":["hide"]
        }),
    );
    assert_eq!(slots.at("content"), &fact(json!([7, 5, 6, 2, 4])));
    assert_eq!(slots.at("title"), &fact(json!([8])));
    assert!(!slots.has("hide"));
    assert_eq!(
        read(Action::SlotOrder, json!(["\u{e000}", "a", "\u{1f30d}"])),
        fact(json!(["a", "\u{1f30d}", "\u{e000}"]))
    );
}

#[test]
fn empty_fields_and_unselected_wrappers_still_have_meaning() {
    assert_eq!(
        read(Action::EmptyText, json!({"kind":"search-view","empty":[]})),
        F::Bool(true)
    );
    assert_eq!(
        read(
            Action::EmptyText,
            json!({"kind":"text-field","empty":[false]})
        ),
        F::Bool(false)
    );
    assert_eq!(
        read(Action::Selection, json!({"array":true,"items":[]})),
        text("flags")
    );
    assert_eq!(
        read(
            Action::Mark,
            json!({"chosen":false,"part":true,"same":false})
        ),
        text("wrap")
    );
    assert!(
        Action::Selection
            .read(&fact(json!({"array":true,"items":["boolean","node"]})))
            .is_none()
    );
}

#[test]
fn open_calendar_arguments_follow_callback_order_without_overwriting_captions() {
    let plan = read(
        Action::CalendarSlots,
        json!({"arguments":{"a":"dates","b":"time","c":"dates"},
        "open":["time","dates"],"filled":["text"],"slots":["text","body"],"selected":true}),
    );
    assert_eq!(plan.at("open"), &fact(json!(["b", "a", "c"])));
    assert_eq!(plan.at("slots"), &fact(json!(["body"])));
    assert_eq!(plan.at("select"), &F::Bool(false));
    assert_eq!(
        read(Action::CalendarDate, json!({"year":2024,"month":0,"day":0})),
        F::object([
            ("year", F::numeric(2024.)),
            ("month", F::numeric(1.)),
            ("day", F::numeric(1.)),
        ])
    );
}

#[test]
fn a_custom_view_counts_only_system_accessories() {
    let out = read(
        Action::Accessories,
        json!({"sides":{"leading":["pin"],"trailing":["check","arrow"]},
        "slots":{"leading":"both","trailing":"both"},
        "items":[{"name":"arrow"},{"custom":"trailing","at":{"label":"after","other":"check"}},
          {"name":"pin"},{"name":"check"},{"custom":"trailing","at":1}]}),
    );
    assert_eq!(out.at("both"), &fact(json!([2, 3, 1, 4, 0])));
}

#[test]
fn a_sheet_can_hide_back_but_a_dialog_still_requests_a_cancel_label() {
    let mut v = fact(
        json!({"bar":{"cancel":{},"below":"prev","leading":"flag"},"sheet":true,
        "route":{"isDialog":true,"isPage":true,"canPop":true},"args":{"prev":false}}),
    );
    let out = routes::bar(&v);
    assert!(flag(out.at("arguments").at("leading"), "cancel"));
    assert!(!out.at("arguments").has("prev"));
    v.put("args", fact(json!({"flag":false})));
    assert!(routes::bar(&v).at("arguments").pairs().is_empty());
}

#[test]
fn hidden_tabs_leave_the_bar_before_pinned_tabs_move_to_the_end() {
    let top = read(
        Action::Top,
        json!({"places":["pinned",null,"sidebarOnly","app.pinned"],"hidden":["sidebarOnly"],"opens":true}),
    );
    assert_eq!(top.at("order"), &fact(json!([1, 0, 3])));
    assert_eq!(top.at("numbers").at("sidebar-button"), &F::numeric(1.));
    assert_eq!(
        read(Action::Listed, json!({"visible":false})),
        F::Bool(false)
    );
    assert!(
        Action::Visibility
            .read(&fact(json!({"sidebarVisibility":{"x":"unknown"}})))
            .is_none()
    );
}

#[test]
fn a_logical_corner_and_a_physical_corner_have_different_names() {
    let v = json!({"keys":["topStart.x","end","width"]});
    let logical = read(Action::Sides, v.clone());
    assert_eq!(
        logical.at("keys"),
        &fact(json!(["topEnd.x", "start", "width"]))
    );
    let mut physical = fact(v);
    physical.put("physical", F::Bool(true));
    physical.put("own", text("rtl"));
    assert_eq!(
        direction::sides(&physical).at("keys"),
        &fact(json!(["topRight.x", "end", "width"]))
    );
}

#[test]
fn unknown_direction_invalidates_a_logical_edge_but_not_a_center() {
    let converted = |value| bindings::converted(&fact(value));
    assert!(converted(json!({"converted":true,"keyword":"start"})).is_none());
    let edge =
        converted(json!({"converted":true,"keyword":"end","direction":"rtl"})).expect("mirrored");
    assert_eq!(edge.string("keyword"), Some("start"));
    let center =
        converted(json!({"converted":true,"keyword":"center","precedence":0})).expect("center");
    assert_eq!(center.at("precedence"), &F::numeric(0.));
    assert!(converted(json!({"partial":true,"listed":true})).is_none());
    assert_eq!(
        converted(json!({"partial":true}))
            .expect("omitted")
            .string("status"),
        Some("omit")
    );
}
