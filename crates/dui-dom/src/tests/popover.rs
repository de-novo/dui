//! Popovers.
use super::*;

const NOTES: u32 = 40;
const SHOWN: &str = r#"<button id="open" popovertarget="list">Contents</button>
    <div id="list" popover><a id="link" href="/a">A</a>
    <button id="more" popovertarget="inner">More</button><p id="inner" popover>Inner</p></div>
    <p id="other" popover="AUTO">Other</p><p id="fixed" popover="manual">Fixed</p>"#;

/// The ids of the open popovers.
fn open() -> String {
    let all = call(DOCUMENT, "querySelectorAll", &[":popover-open".into()]);
    let all = id(all);
    let length = get(all, "length").number() as usize;
    let item = |at: usize| id(call(all, "item", &[at.into()]));
    let ids: Vec<_> = (0..length).map(|at| get(item(at), "id")).collect();
    ids.iter().map(Value::text).collect::<Vec<_>>().join(" ")
}
fn click(selector: &str) {
    call(query(selector), "click", &[]).expect("a click");
}
fn method(selector: &str, name: &str) -> Answer {
    call(query(selector), name, &[Value::Undefined])
}

#[test]
fn a_button_shows_and_hides_its_popover() {
    start(SHOWN);
    assert_eq!(open(), "");
    click("#open");
    assert_eq!(open(), "list");
    click("#more");
    assert_eq!(open(), "list inner");
    // It closes what opened inside of it.
    click("#open");
    assert_eq!(open(), "");
}

#[test]
fn an_automatic_popover_closes_the_others_and_a_manual_one_stays() {
    start(SHOWN);
    method("#fixed", "showPopover").expect("shown");
    method("#list", "showPopover").expect("shown");
    method("#other", "showPopover").expect("shown");
    assert_eq!(open(), "other fixed");
    assert_eq!(get(query("#other"), "popover"), "auto".into());
    let hidden = method("#fixed", "togglePopover").expect("an answer");
    assert_eq!((hidden, open()), (false.into(), "other".into()));
    let error = method("#open", "showPopover").expect_err("an error");
    assert!(error.starts_with("NotSupportedError"), "{error}");
}

#[test]
fn one_event_tells_of_several_changes() {
    start(SHOWN);
    let list = query("#list");
    listen(list, "toggle", NOTES, Value::Undefined);
    calls();
    method("#list", "showPopover").expect("shown");
    method("#list", "hidePopover").expect("hidden");
    let tasks: Vec<_> = calls()
        .split(' ')
        .filter_map(|call| call.strip_prefix("queue:")?.parse().ok())
        .collect();
    for task in tasks {
        window::run(task).expect("a task");
    }
    assert_eq!(calls(), format!("{NOTES}:toggle"));
}

#[test]
fn a_listener_can_keep_a_popover_closed_but_not_open() {
    start(SHOWN);
    listen(query("#other"), "beforetoggle", PREVENTS, Value::Undefined);
    click("#open");
    method("#other", "showPopover").expect("an answer");
    assert_eq!(open(), "list");
    listen(query("#list"), "beforetoggle", PREVENTS, Value::Undefined);
    click("#open");
    assert_eq!(open(), "");
}

#[test]
fn a_removed_popover_is_closed() {
    start(SHOWN);
    click("#open");
    click("#more");
    let list = query("#list");
    call(list, "remove", &[]).expect("removed");
    call(
        id(Ok(get(DOCUMENT, "body"))),
        "append",
        &[Value::Object(list)],
    )
    .expect("added");
    assert_eq!(open(), "");
}

#[test]
fn the_focus_goes_in_and_comes_back() {
    start(SHOWN);
    let (first, link) = (query("#open"), query("#link"));
    call(link, "setAttribute", &["autofocus".into(), "".into()]).expect("set");
    call(first, "focus", &[Value::Undefined]).expect("focus");
    click("#open");
    assert_eq!(get(DOCUMENT, "activeElement"), Value::Object(link));
    method("#list", "hidePopover").expect("hidden");
    assert_eq!(get(DOCUMENT, "activeElement"), Value::Object(first));
}

#[test]
fn a_popover_cannot_open_while_another_one_changes() {
    start(SHOWN);
    let list = query("#list");
    listen(list, "beforetoggle", OPENS, Value::Undefined);
    let busy = "InvalidStateError: A popover is already being shown or hidden.";
    let told = format!("{OPENS}:beforetoggle {busy}");
    for (name, shown) in [("showPopover", "list"), ("hidePopover", "")] {
        calls();
        method("#list", name).expect("an answer");
        let heard = calls();
        assert!(heard.starts_with(&told), "{heard}");
        assert_eq!(heard.matches("beforetoggle").count(), 1);
        assert_eq!(open(), shown);
    }
    method("#other", "showPopover").expect("shown");
    assert_eq!(open(), "other");
}

#[test]
fn a_popover_that_hides_itself_while_it_closes_tells_once() {
    start(SHOWN);
    click("#open");
    listen(query("#list"), "beforetoggle", HIDES, Value::Undefined);
    calls();
    method("#list", "hidePopover").expect("hidden");
    assert_eq!(calls().matches("beforetoggle").count(), 1);
    assert_eq!(open(), "");
}

#[test]
fn a_hint_leaves_the_automatic_popovers_open() {
    start(
        r#"<div id="list" popover><button id="more" popovertarget="tip">?</button>
        <p id="tip" popover="hint">Tip<b id="deep" popover>Deep</b></p></div>
        <p id="second" popover="hint">Second</p><p id="other" popover>Other</p>"#,
    );
    let show = |selector: &str| method(selector, "showPopover").expect("shown");
    show("#list");
    click("#more");
    assert_eq!(open(), "list tip");
    // An automatic one inside of a hint closes like a hint.
    show("#deep");
    assert_eq!(open(), "list tip deep");
    show("#second");
    assert_eq!(open(), "list second");
    // The second hint does not belong to the list.
    method("#list", "hidePopover").expect("hidden");
    assert_eq!(open(), "second");
    show("#other");
    assert_eq!(open(), "other");
    // The hint of the button goes with its list.
    show("#list");
    click("#more");
    method("#list", "hidePopover").expect("hidden");
    assert_eq!(open(), "");
    assert_eq!(get(query("#tip"), "popover"), "hint".into());
}

#[test]
fn a_script_names_the_popover_of_a_button() {
    start(SHOWN);
    let (button, other) = (query("#open"), query("#other"));
    let action = || get(button, "popoverTargetAction");
    assert_eq!(action(), "toggle".into());
    set(button, "popoverTargetAction", "SHOW".into());
    assert_eq!(action(), "show".into());
    set(button, "popoverTargetElement", Value::Object(other));
    assert_eq!(get(button, "popoverTargetElement"), Value::Object(other));
    assert_eq!(
        call(button, "getAttribute", &["popovertarget".into()]),
        Ok("".into())
    );
    click("#open");
    assert_eq!(open(), "other");
    let named = ["popovertarget".into(), "list".into()];
    call(button, "setAttribute", &named).expect("set");
    let list = Value::Object(query("#list"));
    assert_eq!(get(button, "popoverTargetElement"), list);
    // A write that changes no letter ends it as well.
    set(button, "popoverTargetElement", Value::Object(other));
    let named = ["popovertarget".into(), "".into()];
    call(button, "setAttribute", &named).expect("set");
    assert_eq!(get(button, "popoverTargetElement"), Value::Null);
    set(button, "popoverTargetElement", Value::Object(other));
    set(button, "popoverTargetElement", Value::Null);
    assert_eq!(get(button, "popoverTargetElement"), Value::Null);
}
