use super::value::{Answer, Host, Value};
use super::*;
use api::{INTERFACES, absent, assign, describe, invoke};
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
    fn call(&self, function: u32, this: Option<u32>, arguments: &[Value]) -> bool {
        let (event, phase) = match arguments {
            [Value::Object(event)] => (*event, number(get(*event, "Event", "eventPhase"))),
            _ => (0, 0),
        };
        CALLS.with_borrow_mut(|calls| calls.push((function, this.unwrap_or_default(), phase)));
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
    fn file(&self, path: &str) -> Option<String> {
        (path == "/a.css").then(|| {
            "/* .no{animation:x} */ @keyframes in{to{animation-name:y}} @layer u{.go,.in{animation:in 1s}}\
             @media (width>1px){.wide{animation:in 1s}} .in:open{animation:none}"
                .into()
        })
    }
}

fn start() {
    use_host(&Page);
    open(PAGE, "https://app.test/start?a=1#top", 1440.0).expect("a page");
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
    assert!(report.starts_with(r##"{"location":{"href":"https://app.test/start?a=1#top","pathname":"/start","search":"?a=1","hash":"#top"},"elementCount":"##));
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
    assert!(report().contains(r#""pathname":"/last","search":"","hash":""},"#));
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

/// The error for an API that is not built.
fn lacks(answer: Answer, name: &str) {
    assert_eq!(answer, Err(format!("the Rust DOM has no {name}")));
}
fn kind(name: &str) -> usize {
    let mut all = INTERFACES.iter();
    all.position(|(other, _)| *other == name)
        .expect("an interface")
}
/// A read of a name that no member has.
fn read(object: u32, name: &str) -> Answer {
    absent(interface_of(object) as usize, Some(object), name)
}

#[test]
fn what_is_not_built_fails_with_its_name() {
    start();
    let of = |interface, name| absent(kind(interface), None, name);
    lacks(of("HTMLDivElement", "animate"), "Element.animate");
    lacks(
        of("CSSStyleDeclaration", "color"),
        "CSSStyleDeclaration.color",
    );
    lacks(call(WINDOW, "Window", "fetch", &[]), "Window.fetch");
    lacks(of("Window", "WebSocket"), "WebSocket");
    // A write that has no rule fails too.
    lacks(
        assign(root(), "title", &text("x")),
        "HTMLElement.title to write",
    );
    // A page finds what a browser has. A name of its own is not among them.
    let lines = describe();
    let listed = |line: &str| lines.lines().any(|other| other == line);
    assert!(listed("U Window WebSocket") && listed("U Element animate"));
    assert!(!listed("U HTMLElement _reactRootContainer"));
    // The parent has this one.
    assert!(!lines.contains("U HTMLDivElement addEventListener"));
    let video = call(DOCUMENT, "Document", "createElement", &[text("video")]);
    lacks(video, "<video> element in http://www.w3.org/1999/xhtml");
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
        "<body><video></video>",
    ] {
        assert!(open(page, "https://app.test/", 1440.0).is_err(), "{page}");
    }
}

#[test]
fn a_selector_finds_the_first_element_in_tree_order() {
    start();
    let (outer, inner) = (create("nav"), create("a"));
    append(root(), outer).expect("a child");
    append(outer, inner).expect("a child");
    let classes = id(get(inner, "Element", "classList"));
    let add = [text("a:b"), text("c"), text("c")];
    call(classes, "DOMTokenList", "add", &add).expect("classes");
    call(classes, "DOMTokenList", "remove", &[text("c")]).expect("classes");
    assert_eq!(
        get(classes, "DOMTokenList", "length"),
        Ok(Value::Number(1.0))
    );
    let find = |selector: &str| call(DOCUMENT, "Document", "querySelector", &[text(selector)]);
    let found = Ok(Value::Object(inner));
    for selector in [
        "a",
        ".a\\:b",
        "nav>a",
        "#root a",
        "b, [class='a:b']",
        "body > div .a\\:b",
    ] {
        assert_eq!(find(selector), found, "{selector}");
    }
    for selector in ["div > a", ".a", "[id=nav]", "b:hover"] {
        assert_eq!(find(selector), Ok(Value::Null), "{selector}");
    }
    // An element could match this one, so the answer would be a guess.
    lacks(find("a:hover"), "selector :hover");
    let closest = call(inner, "Element", "closest", &[text("div")]);
    assert_eq!(closest, Ok(Value::Object(root())));
}

#[test]
fn a_style_writes_its_attribute() {
    start();
    let style = id(get(root(), "HTMLElement", "style"));
    let attribute = || call(root(), "Element", "getAttribute", &[text("style")]);
    for (name, value) in [("zIndex", text("99999999999")), ("top", Value::Number(0.0))] {
        assert_eq!(assign(style, name, &value), Ok(Value::Undefined));
    }
    call(
        style,
        "CSSStyleDeclaration",
        "setProperty",
        &[text("--a"), text("1px")],
    )
    .expect("a value");
    assert_eq!(
        attribute(),
        Ok(text("z-index: 2147483647; top: 0px; --a: 1px;"))
    );
    assert_eq!(read(style, "top"), Ok(text("0px")));
    assign(style, "top", &text("")).expect("a removal");
    assign(style, "margin", &text("1px")).expect("a value");
    assert_eq!(
        attribute(),
        Ok(text("z-index: 2147483647; --a: 1px; margin: 1px;"))
    );
    lacks(
        read(style, "marginTop"),
        "style.margin-top beside its shorthand",
    );
}

#[test]
fn a_compiled_sheet_gives_the_animation() {
    start();
    let link = create("link");
    for (name, value) in [("rel", "stylesheet"), ("href", "/a.css")] {
        call(link, "Element", "setAttribute", &[text(name), text(value)]).expect("an attribute");
    }
    append(root(), link).expect("a child");
    let name = |class: &str| {
        let element = create("div");
        call(
            element,
            "Element",
            "setAttribute",
            &[text("class"), text(class)],
        )
        .expect("a class");
        let computed = call(
            WINDOW,
            "Window",
            "getComputedStyle",
            &[Value::Object(element)],
        );
        read(id(computed), "animationName")
    };
    assert_eq!(name("no"), Ok(text("none")));
    assert_eq!(name("go"), Ok(text("in")));
    let several = "computed animation-name from several or conditional rules";
    lacks(name("wide"), several);
    lacks(name("in"), "selector :open");
}

#[test]
fn timers_move_the_clock_in_their_order() {
    start();
    let later = |name, function, delay| {
        let arguments = [Value::Held(function), Value::Number(delay)];
        number(call(WINDOW, "Window", name, &arguments))
    };
    later("setTimeout", 3, 40.0);
    call(WINDOW, "Window", "requestAnimationFrame", &[Value::Held(2)]).expect("a frame");
    let gone = later("setTimeout", 9, 1.0);
    call(
        WINDOW,
        "Window",
        "clearTimeout",
        &[Value::Number(gone.into())],
    )
    .expect("a timer");
    later("setTimeout", 1, 0.0);
    let mut times = Vec::new();
    while task() == Ok(Value::Bool(true)) {
        times.push(now());
    }
    assert_eq!(times, [0.0, 16.0, 40.0]);
    let ran: Vec<_> = calls().into_iter().map(|(function, ..)| function).collect();
    assert_eq!(ran, [1, 2, 3]);
    later("setInterval", 4, 4000.0);
    assert_eq!(
        [task(), task()],
        [Ok(Value::Bool(true)), Ok(Value::Bool(true))]
    );
    lacks(task(), "timer that goes on after ten seconds");
}

#[test]
fn an_image_that_the_build_lacks_fails_in_its_turn() {
    start();
    let image = create("img");
    let arguments = [text("error"), Value::Held(7)];
    call(image, "EventTarget", "addEventListener", &arguments).expect("a listener");
    set(image, "HTMLImageElement", "src", text("/none.png"));
    let complete = || get(image, "HTMLImageElement", "complete");
    assert_eq!(complete(), Ok(Value::Bool(false)));
    assert_eq!(task(), Ok(Value::Bool(true)));
    assert_eq!(
        (complete(), calls()),
        (Ok(Value::Bool(true)), vec![(7, image, 2)])
    );
    // No image is decoded, so one of the build is refused.
    set(image, "HTMLImageElement", "src", text("/a.css"));
    lacks(task(), "image /a.css, which the build has");
}

#[test]
fn a_fragment_gives_its_children_away() {
    start();
    let fragment = id(invoke(member("DocumentFragment", "new", ""), WINDOW, &[]));
    let (first, second) = (create("option"), create("option"));
    let select = create("select");
    append(fragment, first).expect("a child");
    append(fragment, second).expect("a child");
    let options = id(get(select, "HTMLSelectElement", "options"));
    let count = || get(options, "HTMLCollection", "length");
    assert_eq!(count(), Ok(Value::Number(0.0)));
    append(select, fragment).expect("the children");
    // The list is always as the document is now.
    assert_eq!(count(), Ok(Value::Number(2.0)));
    assert_eq!(read(options, "1"), Ok(Value::Object(second)));
    assert_eq!(read(options, "2"), Ok(Value::Undefined));
    assert_eq!(get(fragment, "Node", "firstChild"), Ok(Value::Null));
}

#[test]
fn an_unknown_size_marks_its_element() {
    start();
    let size = id(call(root(), "Element", "getBoundingClientRect", &[]));
    assert!(matches!(read(size, "width"), Ok(Value::Number(width)) if width.is_nan()));
    let mark = r#""measurement":{"status":"unresolved","reads":["getBoundingClientRect"]}"#;
    assert!(report().contains(mark), "{}", report());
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

#[test]
fn markup_escapes_what_a_parser_would_read_as_something_else() {
    start();
    let link = create("a");
    set(link, "Node", "textContent", text("a < b & c\u{a0}"));
    let value = [text("title"), text("\"<x>&")];
    call(link, "Element", "setAttribute", &value).expect("an attribute");
    append(root(), link).expect("a child");
    append(root(), create("img")).expect("a child");
    let style = create("style");
    set(style, "Node", "textContent", text("a > b {}"));
    append(root(), style).expect("a child");
    assert_eq!(
        get(root(), "Element", "innerHTML"),
        Ok(text(concat!(
            r#"<a title="&quot;&lt;x&gt;&amp;">a &lt; b &amp; c&nbsp;</a><img>"#,
            "<style>a > b {}</style>"
        )))
    );
}
