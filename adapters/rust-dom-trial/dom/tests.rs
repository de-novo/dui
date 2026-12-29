use super::value::{Answer, Host, Value};
use super::*;
use api::{INTERFACES, absent, describe, invoke};
use report::report;
use std::cell::RefCell;

const PAGE: &str = r#"<!doctype html><html lang="en"><head><title>T</title></head><body><div id="root"></div></body></html>"#;
const SVG: &str = "http://www.w3.org/2000/svg";

/// JavaScript functions are numbers here. Each call is kept, and some functions act.
struct Page;
/// Returns `false`.
const REFUSES: u32 = 50;
/// Prevents the default action.
const PREVENTS: u32 = 51;
/// Removes the listener 1 from the root element.
const REMOVES: u32 = 52;
/// An options object with `once`, another with `signal`.
const ONCE: u32 = 60;
const SIGNAL: u32 = 61;

thread_local! {
    static CALLS: RefCell<Vec<(u32, u32, u32)>> = const { RefCell::new(Vec::new()) };
}

impl Host for Page {
    fn call(&self, function: u32, this: u32, event: u32) -> bool {
        let phase = number(get(event, "Event", "eventPhase"));
        CALLS.with_borrow_mut(|calls| calls.push((function, this, phase)));
        if function == PREVENTS {
            call(event, "Event", "preventDefault", &[]).expect("an event");
        }
        if function == REMOVES {
            listen("removeEventListener", root(), 1, Value::Undefined);
        }
        function == REFUSES
    }
    fn property(&self, object: u32, name: &str) -> Answer {
        Ok(match (object, name) {
            (ONCE, "once") => Value::Bool(true),
            (SIGNAL, "signal") => Value::Held(70),
            _ => Value::Undefined,
        })
    }
    fn copy(&self, value: u32) -> u32 {
        value + 100
    }
    fn stack(&self) -> String {
        "Error\n    at Object.stack (/dui/entry.mts:4:5)\n    at make (/app/assets/index.js:8:21)\n"
            .into()
    }
}

fn start() {
    use_host(&Page);
    open(PAGE, "https://app.test/start?a=1#top").expect("a page");
}
/// Finds the member as the host does, by its line in `describe`.
fn member(interface: &str, kind: &str, name: &str) -> usize {
    let lines = describe();
    let line = format!("M {interface} {kind} {name}");
    let mut members = lines.lines().filter(|line| line.starts_with("M "));
    members.position(|other| other == line).expect("a member")
}
fn call(this: u32, interface: &str, name: &str, arguments: &[Value]) -> Answer {
    invoke(member(interface, "call", name), this, arguments)
}
fn get(this: u32, interface: &str, name: &str) -> Answer {
    invoke(member(interface, "get", name), this, &[])
}
fn set(this: u32, interface: &str, name: &str, value: Value) {
    invoke(member(interface, "set", name), this, &[value]).expect("a setter");
}
fn text(value: &str) -> Value {
    Value::Text(value.into())
}
fn id(answer: Answer) -> u32 {
    match answer {
        Ok(Value::Object(id)) => id,
        other => panic!("an object expected: {other:?}"),
    }
}
fn number(answer: Answer) -> u32 {
    match answer {
        Ok(Value::Number(number)) => number as u32,
        other => panic!("a number expected: {other:?}"),
    }
}
fn root() -> u32 {
    id(call(
        DOCUMENT,
        "Document",
        "getElementById",
        &[text("root")],
    ))
}
fn create(name: &str) -> u32 {
    id(call(DOCUMENT, "Document", "createElement", &[text(name)]))
}
fn append(parent: u32, child: u32) -> Answer {
    call(parent, "Node", "appendChild", &[Value::Object(child)])
}
fn listen(what: &str, this: u32, function: u32, options: Value) {
    let arguments = [text("click"), Value::Held(function), options];
    call(this, "EventTarget", what, &arguments).expect("a listener");
}
fn calls() -> Vec<(u32, u32, u32)> {
    CALLS.take()
}

#[test]
fn the_page_becomes_a_tree_with_the_place_of_each_creation() {
    start();
    let link = create("A");
    call(
        link,
        "Element",
        "setAttribute",
        &[text("HREF"), text("/x\"y")],
    )
    .expect("an attribute");
    append(root(), link).expect("a child");
    set(link, "Node", "textContent", text("Go"));
    let report = report();
    assert!(report.starts_with(r##"{"location":{"href":"https://app.test/start?a=1#top","pathname":"/start","search":"?a=1","hash":"#top"},"historyLength":1,"##));
    let made = r#"{"kind":"element","tag":"a","attributes":{"href":"/x\"y"},"xpath":"/html[1]/body[1]/div[1]/a[1]","provenance":{"label":"generated-module","confidence":"medium","generated":{"file":"/app/assets/index.js","line":8,"column":21}},"children":[{"kind":"text","value":"Go","childIndex":0}],"childIndex":0}"#;
    assert!(report.contains(made), "{report}");
    assert!(report.contains(r#""tag":"title","attributes":{},"xpath":"/html[1]/head[1]/title[1]","provenance":{"label":"html-shell"}"#));
}

#[test]
fn a_node_has_one_parent_and_no_cycle() {
    start();
    let (outer, inner) = (create("div"), create("span"));
    append(root(), inner).expect("a child");
    append(outer, inner).expect("a move");
    assert_eq!(get(root(), "Node", "firstChild"), Ok(Value::Null));
    assert_eq!(get(outer, "Node", "firstChild"), Ok(Value::Object(inner)));
    assert_eq!(
        call(inner, "Node", "getRootNode", &[]),
        Ok(Value::Object(outer))
    );
    assert!(append(inner, outer).is_err());
    assert!(append(outer, outer).is_err());
    let child = [Value::Object(inner)];
    assert!(call(root(), "Node", "removeChild", &child).is_err());
    call(outer, "Node", "removeChild", &child).expect("a removal");
    assert_eq!(get(outer, "Node", "firstChild"), Ok(Value::Null));
}

#[test]
fn names_follow_the_namespace() {
    start();
    let div = create("DIV");
    assert_eq!(get(div, "Element", "tagName"), Ok(text("DIV")));
    assert_eq!(get(div, "Element", "localName"), Ok(text("div")));
    let svg = [text(SVG), text("svg")];
    let svg = id(call(DOCUMENT, "Document", "createElementNS", &svg));
    assert_eq!(get(svg, "Node", "nodeName"), Ok(text("svg")));
    // An SVG attribute keeps its case.
    call(
        svg,
        "Element",
        "setAttribute",
        &[text("viewBox"), text("0 0 1 1")],
    )
    .expect("set");
    assert_eq!(
        call(svg, "Element", "hasAttribute", &[text("viewbox")]),
        Ok(Value::Bool(false))
    );
    assert_eq!(
        call(svg, "Element", "hasAttribute", &[text("viewBox")]),
        Ok(Value::Bool(true))
    );
}

#[test]
fn a_click_goes_down_and_up_through_the_listeners() {
    start();
    let button = create("div");
    append(root(), button).expect("a child");
    listen("addEventListener", root(), 1, Value::Undefined);
    listen("addEventListener", root(), 2, Value::Bool(true));
    // The same listener again changes nothing.
    listen("addEventListener", root(), 2, Value::Bool(true));
    listen("addEventListener", button, 3, Value::Undefined);
    listen("addEventListener", button, 4, Value::Bool(true));
    listen("addEventListener", WINDOW, 5, Value::Held(ONCE));
    let root = root();
    let all = [
        (2, root, 1),
        (4, button, 2),
        (3, button, 2),
        (1, root, 3),
        (5, WINDOW, 3),
    ];
    click("@1.2.1.1").expect("a click");
    assert_eq!(calls(), all);
    // The window's listener was there for one event.
    click("@1.2.1.1").expect("a click");
    assert_eq!(calls(), all[..4]);
    listen("addEventListener", button, REMOVES, Value::Undefined);
    click("@1.2.1.1").expect("a click");
    assert_eq!(calls().last(), Some(&(REMOVES, button, 2)));
}

#[test]
fn a_link_needs_a_listener_that_handles_it() {
    start();
    let link = create("a");
    call(link, "Element", "setAttribute", &[text("href"), text("/x")]).expect("an attribute");
    append(root(), link).expect("a child");
    assert!(click("@1.2.1.1").is_err_and(|error| error.contains("following a link")));
    listen("addEventListener", root(), PREVENTS, Value::Undefined);
    click("@1.2.1.1").expect("a handled link");
    listen("removeEventListener", root(), PREVENTS, Value::Undefined);
    set(link, "HTMLElement", "onclick", Value::Held(REFUSES));
    assert_eq!(
        get(link, "HTMLElement", "onclick"),
        Ok(Value::Held(REFUSES))
    );
    click("@1.2.1.1").expect("a handler that returns false");
}

#[test]
fn the_history_changes_the_address() {
    start();
    let to = |name, address: &str| {
        call(
            HISTORY,
            "History",
            name,
            &[Value::Held(9), text(""), text(address)],
        )
    };
    to("pushState", "/next?b=2").expect("a push");
    assert_eq!(get(LOCATION, "Location", "pathname"), Ok(text("/next")));
    assert_eq!(get(LOCATION, "Location", "hash"), Ok(text("")));
    // The state is a copy.
    assert_eq!(get(HISTORY, "History", "state"), Ok(Value::Held(109)));
    to("replaceState", "/last").expect("a replacement");
    assert!(report().contains(r#""pathname":"/last","search":"","hash":""},"historyLength":2,"#));
    assert!(to("pushState", "https://other.test/").is_err_and(|e| e.starts_with("SecurityError")));
    for unbuilt in ["next", "../up", "/a/../b", "/한", "//host/x"] {
        assert!(to("pushState", unbuilt).is_err(), "{unbuilt}");
    }
    assert_eq!(get(LOCATION, "Location", "pathname"), Ok(text("/last")));
}

#[test]
fn messages_wait_for_their_turn() {
    start();
    let channel = id(invoke(member("MessageChannel", "new", ""), WINDOW, &[]));
    let first = id(get(channel, "MessageChannel", "port1"));
    let second = id(get(channel, "MessageChannel", "port2"));
    set(first, "MessagePort", "onmessage", Value::Held(8));
    call(second, "MessagePort", "postMessage", &[Value::Null]).expect("a message");
    assert_eq!(calls(), []);
    assert_eq!(task(), Ok(Value::Bool(true)));
    assert_eq!(calls(), [(8, first, 2)]);
    assert_eq!(task(), Ok(Value::Bool(false)));
    assert!(call(second, "MessagePort", "postMessage", &[text("data")]).is_err());
}

#[test]
fn what_the_trial_lacks_fails_with_its_name() {
    start();
    let kind = |name: &str| {
        INTERFACES
            .iter()
            .position(|(other, _)| *other == name)
            .expect("one")
    };
    let lacks = |answer: Answer, name: &str| {
        assert_eq!(answer, Err(format!("the Rust DOM trial has no {name}")));
    };
    lacks(
        absent(kind("HTMLDivElement"), "innerHTML", false),
        "Element.innerHTML",
    );
    lacks(
        absent(kind("HTMLDocument"), "querySelector", false),
        "Document.querySelector",
    );
    lacks(
        absent(kind("CSSStyleDeclaration"), "color", false),
        "CSSStyleDeclaration.color",
    );
    lacks(call(WINDOW, "Window", "setTimeout", &[]), "setTimeout");
    // `in` does not say which object it asks.
    lacks(
        absent(kind("EventTarget"), "innerHTML", true),
        "Element.innerHTML",
    );
    assert_eq!(
        absent(kind("Event"), "innerHTML", true),
        Ok(Value::Undefined)
    );
    // A name of the page's own is undefined, as in a browser.
    assert_eq!(
        absent(kind("HTMLDivElement"), "_reactRootContainer", false),
        Ok(Value::Undefined)
    );
    assert!(describe().lines().any(|line| line == "G XMLHttpRequest"));
    let table = call(DOCUMENT, "Document", "createElement", &[text("table")]);
    lacks(table, "<table> element in http://www.w3.org/1999/xhtml");
    let signal = [text("click"), Value::Held(1), Value::Held(SIGNAL)];
    lacks(
        call(WINDOW, "EventTarget", "addEventListener", &signal),
        "addEventListener option signal",
    );
    let load = [text("load"), Value::Held(1)];
    lacks(
        call(WINDOW, "EventTarget", "addEventListener", &load),
        "load event",
    );
    assert!(get(DOCUMENT, "Element", "tagName").is_err_and(|error| error.contains("Illegal")));
    for page in [
        "<body>x<script>1</script>",
        "<body><svg></svg>",
        "<body><table></table>",
    ] {
        assert!(open(page, "https://app.test/").is_err(), "{page}");
    }
}

#[test]
fn a_read_of_the_session_finds_what_the_state_declares() {
    start();
    seed("key", "value").expect("an entry");
    assert_eq!(
        call(SESSION, "Storage", "getItem", &[text("key")]),
        Ok(text("value"))
    );
    assert_eq!(
        call(SESSION, "Storage", "getItem", &[text("none")]),
        Ok(Value::Null)
    );
}
