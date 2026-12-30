//! Elements with a class of the page. A class is a number here: its prototype and its callbacks
//! have the numbers after it.
use super::*;

/// Observes `size`.
const CLASS: u32 = 1000;
/// Has no callbacks.
const BARE: u32 = 1010;
/// Its constructor throws.
const BROKEN: u32 = 1020;
/// Its constructor gives the element a child.
const FULL: u32 = 1030;
/// Its constructor and its first callback write `size`.
const WRITES: u32 = 1040;

/// Attaches its internals in its constructor.
const INSIDE: u32 = 1050;
/// The same, but the class does not allow it.
const CLOSED: u32 = 1060;

/// What makes a promise. Its parts have the numbers after it.
pub const PROMISE: u32 = 1100;

pub fn property(object: u32, name: &str) -> Option<Value> {
    if object == PROMISE {
        let at = ["promise", "resolve", "reject"]
            .iter()
            .position(|own| *own == name)?;
        return Some(Value::Held(PROMISE + 1 + at as u32));
    }
    if !(CLASS..CLOSED + 10).contains(&object) {
        return None;
    }
    let class = object - object % 10;
    Some(match name {
        "prototype" => Value::Held(class + 1),
        "observedAttributes" => Value::Texts(vec!["size".into()]),
        "disabledFeatures" if class == CLOSED => Value::Texts(vec!["internals".into()]),
        _ if class == BARE => Value::Undefined,
        "connectedCallback" => Value::Held(class + 2),
        "disconnectedCallback" => Value::Held(class + 3),
        "attributeChangedCallback" => Value::Held(class + 4),
        _ => Value::Undefined,
    })
}
pub fn construct(class: u32) -> Answer {
    note(format!("new:{class}"));
    if class == BROKEN {
        return Err(THROWN.into());
    }
    let index = members::find("HTMLElement", "")?.number() as usize;
    let made = members::invoke(index, NOTHING, &[Value::Held(class)])?;
    let id = made.object().expect("an element");
    if class == FULL {
        call(id, "append", &["text".into()])?;
    }
    if class == INSIDE || class == CLOSED {
        let own = call(id, "attachInternals", &[]);
        note(own.map_or_else(|error| error, |_| "internals".into()));
    }
    if class == WRITES {
        call(id, "setAttribute", &["size".into(), "first".into()])?;
    }
    Ok(made)
}
pub fn told(function: u32, this: &Value, arguments: &[Value]) -> Option<String> {
    if (PROMISE..PROMISE + 10).contains(&function) {
        return Some(format!("{function}"));
    }
    let class = function - function % 10;
    property(function, "prototype")?;
    let this = this.object().expect("an element");
    let id = get(this, "id");
    Some(match function % 10 {
        2 => {
            if class == WRITES {
                call(this, "setAttribute", &["size".into(), "second".into()]).expect("a write");
            }
            format!("in:{}", id.text())
        }
        3 => format!("out:{}", id.text()),
        _ => {
            let text = |value: &Value| {
                if *value == Value::Null {
                    "-".to_owned()
                } else {
                    value.text().to_owned()
                }
            };
            let all: Vec<_> = arguments.iter().map(text).collect();
            format!("{}:{}", id.text(), all.join(","))
        }
    })
}

fn define(name: &str, class: u32) -> Answer {
    let registry = get(WINDOW, "customElements").object().expect("a registry");
    call(
        registry,
        "define",
        &[name.into(), Value::Held(class), Value::Undefined],
    )
}
fn create(name: &str) -> u32 {
    let made = call(DOCUMENT, "createElement", &[name.into(), Value::Undefined]);
    made.expect("an element").object().expect("an element")
}
fn find(selector: &str) -> u32 {
    let found = call(DOCUMENT, "querySelector", &[selector.into()]).expect("an answer");
    found.object().expect("an element")
}
fn error(answer: Answer) -> String {
    let error = answer.expect_err("an error");
    error.split(':').next().unwrap_or_default().to_owned()
}

#[test]
fn a_definition_upgrades_the_parsed_elements_in_their_order() {
    start(r#"<x-a id="1" size="s" other="o"><x-a id="2"></x-a></x-a><x-b id="3"></x-b>"#);
    let before = find("x-a");
    define("x-a", CLASS).expect("a definition");
    assert_eq!(calls(), "new:1000 1:size,-,s,- in:1 new:1000 in:2");
    assert_eq!(find("x-a"), before);
    let registry = get(WINDOW, "customElements").object().expect("a registry");
    let class = |name: &str| call(registry, "get", &[name.into()]).expect("an answer");
    assert_eq!(class("x-a"), Value::Held(CLASS));
    assert_eq!(class("x-b"), Value::Undefined);
    let defined = |id: u32| call(id, "matches", &[":defined".into()]);
    assert_eq!(defined(before), Ok(true.into()));
    assert_eq!(defined(find("x-b")), Ok(false.into()));
}

#[test]
fn a_definition_needs_a_free_name_and_a_free_class() {
    start("");
    for name in ["a", "X-a", "1-a", "font-face", "x-a b"] {
        assert_eq!(error(define(name, CLASS)), "SyntaxError", "{name}");
    }
    define("x-a", CLASS).expect("a definition");
    assert_eq!(error(define("x-a", BARE)), "NotSupportedError");
    assert_eq!(error(define("x-b", CLASS)), "NotSupportedError");
    let index = members::find("HTMLElement", "").expect("a constructor");
    let made = members::invoke(index.number() as usize, NOTHING, &[Value::Held(BARE)]);
    assert_eq!(error(made), "TypeError");
}

#[test]
fn an_element_hears_when_it_comes_goes_and_changes() {
    start("<main></main>");
    define("x-a", CLASS).expect("a definition");
    let own = create("X-A");
    assert_eq!(calls(), "new:1000");
    set(own, "id", "a".into());
    let write = |name: &str, value: &str| {
        call(own, "setAttribute", &[name.into(), value.into()]).expect("a write");
        calls()
    };
    assert_eq!(write("size", "1"), "a:size,-,1,-");
    assert_eq!(write("size", "1"), "a:size,1,1,-");
    assert_eq!(write("other", "1"), "");
    // Not in the document yet.
    let outer = create("div");
    call(outer, "appendChild", &[Value::Object(own)]).expect("a child");
    assert_eq!(calls(), "");
    let main = find("main");
    call(main, "appendChild", &[Value::Object(outer)]).expect("a child");
    assert_eq!(calls(), "in:a");
    // A move is both.
    call(main, "appendChild", &[Value::Object(own)]).expect("a child");
    assert_eq!(calls(), "out:a in:a");
    set(main, "textContent", "".into());
    assert_eq!(calls(), "out:a");
    call(own, "removeAttribute", &["size".into()]).expect("a change");
    assert_eq!(calls(), "a:size,1,-,-");
}

#[test]
fn markup_and_copies_are_upgraded() {
    start("<main></main>");
    define("x-a", CLASS).expect("a definition");
    let main = find("main");
    set(main, "innerHTML", r#"<x-a id="a"></x-a>"#.into());
    assert_eq!(calls(), "new:1000 in:a");
    // Markup outside of the document waits until it is inserted.
    let loose = create("div");
    set(loose, "innerHTML", r#"<x-a id="b" size="1"></x-a>"#.into());
    assert_eq!(calls(), "");
    call(main, "append", &[Value::Object(loose)]).expect("a child");
    assert_eq!(calls(), "new:1000 b:size,-,1,- in:b");
    // A copy does not wait.
    let copy = call(loose, "cloneNode", &[true.into()]).expect("a copy");
    assert_eq!(calls(), "new:1000 b:size,-,1,-");
    call(main, "append", &[copy]).expect("a child");
    assert_eq!(calls(), "in:b");
}

#[test]
fn what_a_constructor_changes_is_not_told_and_a_callback_can_change_more() {
    start(r#"<x-a id="a"></x-a>"#);
    define("x-a", WRITES).expect("a definition");
    assert_eq!(calls(), "new:1040 a:size,first,second,- in:a");
    assert_eq!(
        call(find("x-a"), "getAttribute", &["size".into()]),
        Ok("second".into())
    );
}

#[test]
fn a_constructor_that_fails_is_reported() {
    start(r#"<x-a id="a" size="1"></x-a>"#);
    define("x-a", BROKEN).expect("a definition");
    assert_eq!(calls(), "new:1020 reported");
    call(find("x-a"), "remove", &[]).expect("a change");
    assert_eq!(calls(), "");
    define("x-b", FULL).expect("a definition");
    for name in ["x-a", "x-b"] {
        let made = create(name);
        assert!(calls().ends_with("reported"), "{name}");
        assert_eq!(dom(|dom| dom.interface(made)), "HTMLUnknownElement");
        assert_eq!(
            get(made, "childNodes").object().map(lists::length),
            Some(Ok(0))
        );
    }
}

#[test]
fn a_page_waits_for_a_definition() {
    start("");
    let registry = get(WINDOW, "customElements").object().expect("a registry");
    let wait = |name: &str| call(registry, "whenDefined", &[name.into()]);
    assert_eq!(wait("x-a"), Ok(Value::Held(PROMISE + 1)));
    assert_eq!(wait("x-a"), Ok(Value::Held(PROMISE + 1)));
    assert_eq!(calls(), "");
    define("x-a", CLASS).expect("a definition");
    assert_eq!(calls(), "1102");
    wait("x-a").expect("a promise");
    assert_eq!(calls(), "1102");
    wait("a").expect("a promise");
    assert_eq!(calls(), "1103");
}

#[test]
fn a_class_and_its_callbacks_stay_without_the_page() {
    start("");
    define("x-a", CLASS).expect("a definition");
    let reached = dom(|dom| dom.reach(&[]));
    for own in [CLASS, CLASS + 2, CLASS + 3, CLASS + 4] {
        assert!(reached.held.contains(&own), "{own}");
    }
}

#[test]
fn elements_in_a_shadow_tree_hear_with_their_host() {
    start(r#"<div id="host"></div>"#);
    define("x-a", CLASS).expect("a definition");
    let host = find("#host");
    call(host, "remove", &[]).expect("a change");
    let root = call(host, "attachShadow", &[Value::Held(1200)]).expect("a root");
    let root = root.object().expect("a root");
    set(root, "innerHTML", r#"<x-a id="a"></x-a>"#.into());
    assert_eq!(calls(), "");
    let body = find("body");
    call(body, "append", &[Value::Object(host)]).expect("a change");
    assert_eq!(calls(), "new:1000 in:a");
    call(host, "remove", &[]).expect("a change");
    assert_eq!(calls(), "out:a");
}

#[test]
fn a_class_gets_the_internals_of_its_element_once() {
    start(r#"<x-a></x-a><x-b></x-b><p></p>"#);
    define("x-a", INSIDE).expect("a definition");
    assert_eq!(calls(), "new:1050 internals in:");
    define("x-b", CLOSED).expect("a definition");
    let refused = calls();
    assert!(refused.contains("NotSupportedError"), "{refused}");
    for name in ["x-a", "p"] {
        let answer = call(find(name), "attachInternals", &[]);
        assert_eq!(error(answer), "NotSupportedError", "{name}");
    }
}

#[test]
fn internals_know_a_closed_tree_and_words_without_attributes() {
    start("<x-a></x-a>");
    define("x-a", BARE).expect("a definition");
    let own = find("x-a");
    let inside = call(own, "attachInternals", &[]).expect("internals");
    let inside = inside.object().expect("internals");
    assert_eq!(get(inside, "shadowRoot"), Value::Null);
    let root = call(own, "attachShadow", &[Value::Held(1200)]).expect("a root");
    assert_eq!(get(inside, "shadowRoot"), root);
    set(inside, "ariaLabel", "Label".into());
    set(inside, "role", "note".into());
    set(inside, "role", Value::Null);
    let words = [get(inside, "ariaLabel"), get(inside, "role")];
    assert_eq!(words, ["Label".into(), Value::Null]);
    assert_eq!(get(own, "ariaLabel"), Value::Null);
}

#[test]
fn the_registry_names_a_class_and_upgrades_a_detached_tree() {
    start("");
    let made = create("div");
    set(made, "innerHTML", r#"<x-a id="a"></x-a>"#.into());
    define("x-a", BARE).expect("a definition");
    let registry = get(WINDOW, "customElements").object().expect("a registry");
    let name = |class| call(registry, "getName", &[Value::Held(class)]).expect("an answer");
    assert_eq!([name(BARE), name(CLASS)], ["x-a".into(), Value::Null]);
    assert_eq!(calls(), "");
    call(registry, "upgrade", &[Value::Object(made)]).expect("an upgrade");
    assert_eq!(calls(), "new:1010");
}
