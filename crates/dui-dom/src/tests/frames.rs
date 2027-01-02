//! `<iframe>`, initial documents and load tasks.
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
fn frame_documents_share_nodes_but_keep_their_own_windows() {
    use_host(&Page);
    for (width, height) in [(390., 844.), (1440., 920.)] {
        open(
            "<!doctype html><section><iframe></iframe></section><iframe id=b></iframe>",
            "https://app.test/",
            width,
            height,
        )
        .expect("a page");
        let frame = query("iframe");
        let window = id(lists::named(WINDOW, "0"));
        let document = id(Ok(get(frame, "contentDocument")));
        assert_eq!(get(WINDOW, "length"), Value::Number(2.));
        assert_eq!(get(frame, "contentWindow"), Value::Object(window));
        assert_eq!(get(window, "document"), Value::Object(document));
        assert_eq!(get(document, "defaultView"), Value::Object(window));
        assert_eq!(get(window, "frameElement"), Value::Object(frame));
        assert_eq!(get(window, "parent"), Value::Object(WINDOW));
        let body = id(Ok(get(document, "body")));
        set(body, "innerHTML", "<b>text</b><iframe></iframe>".into());
        let bold = id(call(document, "querySelector", &["b".into()]));
        assert_eq!(get(bold, "textContent").text(), "text");
        let nested = id(lists::named(window, "0"));
        assert_eq!(get(nested, "parent"), Value::Object(window));
        assert_eq!(get(nested, "top"), Value::Object(WINDOW));
        let outer = id(Ok(get(DOCUMENT, "body")));
        call(outer, "append", &[Value::Object(bold)]).expect("move out");
        assert_eq!(query("b"), bold);
        assert_eq!(get(bold, "ownerDocument"), Value::Object(DOCUMENT));
        call(body, "append", &[Value::Object(bold)]).expect("move back");
        assert_eq!(get(bold, "ownerDocument"), Value::Object(document));
        let section = query("section");
        call(section, "remove", &[]).expect("remove");
        assert_eq!(get(frame, "contentWindow"), Value::Null);
        assert_eq!(get(document, "defaultView"), Value::Null);
        assert_eq!(get(nested, "frameElement"), Value::Null);
        assert_eq!(
            lists::named(WINDOW, "0"),
            Ok(get(query("#b"), "contentWindow"))
        );
        assert_eq!(lists::named(WINDOW, "1"), Ok(Value::Undefined));
        call(outer, "append", &[Value::Object(section)]).expect("reinsert");
        assert_ne!(get(frame, "contentDocument"), Value::Object(document));
    }
}

#[test]
fn navigation_does_not_expose_a_blank_document() {
    start("<iframe></iframe>");
    let frame = query("iframe");
    let document = id(Ok(get(frame, "contentDocument")));
    set(frame, "src", "https://video.test/1".into());
    assert_eq!(get(document, "defaultView"), Value::Null);
    let read = members::invoke(member(frame, "contentDocument", "G", 3), frame, &[]);
    assert_eq!(
        read.expect_err("unsupported"),
        "the Rust DOM has no frame navigation or sandbox"
    );
    assert!(lists::named(WINDOW, "0").is_err());
}

#[test]
fn only_page_getters_name_the_refused_frame_api() {
    start("<iframe></iframe>");
    let frame = query("iframe");
    let window = member(frame, "contentWindow", "G", 3);
    let document = member(frame, "contentDocument", "G", 3);
    for getter in [window, document] {
        assert_eq!(
            members::invoke_page(getter, frame, &[]),
            members::invoke(getter, frame, &[])
        );
    }
    set(frame, "src", "https://video.test/1".into());
    let reason = "the Rust DOM has no frame navigation or sandbox";
    for (getter, name) in [(window, "contentWindow"), (document, "contentDocument")] {
        assert_eq!(members::invoke(getter, frame, &[]), Err(reason.into()));
        assert_eq!(
            members::invoke_page(getter, frame, &[]),
            Err(format!("the Rust DOM has no HTMLIFrameElement.{name}"))
        );
        assert_eq!(
            members::invoke_page(getter, DOCUMENT, &[]),
            Err("TypeError: Illegal invocation".into())
        );
    }
    assert_eq!(lists::named(WINDOW, "0"), Err(reason.into()));
}

#[test]
fn the_window_and_document_live_with_the_frame() {
    start("<iframe></iframe>");
    let frame = query("iframe");
    let window = id(lists::named(WINDOW, "0"));
    let document = id(Ok(get(window, "document")));
    let body = id(Ok(get(document, "body")));
    let all = [frame, window, document, body];
    turn();
    assert_eq!(left(&[], &all), all);
    call(frame, "remove", &[]).expect("remove");
    assert_eq!(left(&[body], &all), [document, body]);
    assert!(left(&[], &all).is_empty());
}
