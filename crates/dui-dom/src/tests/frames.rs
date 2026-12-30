//! `<iframe>`, a box without a document.
use super::*;

const NOTES: u32 = 40;

/// Runs what waits.
fn turn() {
    let own = calls();
    for task in own
        .split(' ')
        .filter_map(|call| call.strip_prefix("queue:"))
    {
        window::run(task.parse().expect("a number")).expect("a task");
    }
}

#[test]
fn a_frame_loads_when_it_enters_the_document() {
    start(r#"<div id="root"></div><div id="host"></div>"#);
    let part = id(call(DOCUMENT, "createElement", &["div".into()]));
    set(
        part,
        "innerHTML",
        r#"<iframe src="https://video.test/1"></iframe>"#.into(),
    );
    let frame = get(part, "firstChild").object().expect("a frame");
    listen(frame, "load", NOTES, Value::Undefined);
    turn();
    assert_eq!(calls(), "");
    call(query("#root"), "append", &[Value::Object(part)]).expect("a video");
    turn();
    assert_eq!(calls(), format!("{NOTES}:load"));
    set(query("#root"), "title", "Video".into());
    turn();
    assert_eq!(calls(), "");
    // Chrome 159 loads it again when it moves.
    call(query("#host"), "append", &[Value::Object(part)]).expect("a move");
    turn();
    assert_eq!(calls(), format!("{NOTES}:load"));
    assert_eq!(get(frame, "src").text(), "https://video.test/1");
}

#[test]
fn a_frame_in_a_shadow_tree_loads_too() {
    start(r#"<div id="host"></div>"#);
    let frame = id(call(DOCUMENT, "createElement", &["iframe".into()]));
    listen(frame, "load", NOTES, Value::Undefined);
    let options = Value::Held(shadow::OPEN);
    let root = id(call(query("#host"), "attachShadow", &[options]));
    call(root, "append", &[Value::Object(frame)]).expect("a video");
    turn();
    assert_eq!(calls(), format!("{NOTES}:load"));
}

#[test]
fn a_page_cannot_count_the_windows_of_its_frames() {
    start("<iframe></iframe>");
    let length = members::invoke(member(WINDOW, "length", "G", 3), WINDOW, &[]);
    let own = "the Rust DOM has no Window.length with a frame";
    assert_eq!(length.expect_err("no count"), own);
}
