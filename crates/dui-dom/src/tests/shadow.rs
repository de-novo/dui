//! Shadow trees, their slots and styles, and events across their border.
use super::*;

const OPEN: u32 = 1200;
const CLOSED: u32 = 1201;
/// `flatten`, `composed` and `bubbles`.
const ALL: u32 = 1202;
/// `bubbles` alone.
const INSIDE: u32 = 1203;
/// A listener that notes who it is for.
const HEARS: u32 = 1210;
/// An observer that gives `#x` the slot `a`.
const MOVES: u32 = 1211;

pub fn property(object: u32, name: &str) -> Option<Value> {
    Some(match (object, name) {
        (OPEN, "mode") => "open".into(),
        (CLOSED, "mode") => "closed".into(),
        (ALL, "flatten" | "composed" | "bubbles") | (INSIDE, "bubbles") => true.into(),
        (OPEN..=INSIDE, _) => Value::Undefined,
        _ => return None,
    })
}
fn name(id: u32) -> String {
    if id == WINDOW {
        return "window".into();
    }
    if dom(|dom| dom.host(id)).is_some() {
        return "root".into();
    }
    match get(id, "nodeType") {
        Value::Number(9.0) => "document".into(),
        Value::Number(3.0) => format!("'{}'", get(id, "data").text()),
        _ => get(id, "id").text().to_owned(),
    }
}
pub fn told(function: u32, this: &Value, arguments: &[Value]) -> Option<String> {
    if function == MOVES {
        let given = ["slot".into(), "a".into()];
        call(find("#x"), "setAttribute", &given).expect("set");
        return Some("moved".into());
    }
    if function != HEARS {
        return None;
    }
    let event = arguments[0].object().expect("an event");
    let of = |what: &str| get(event, what).object().map_or("-".into(), name);
    let Ok(Value::Objects(path)) = call(event, "composedPath", &[]) else {
        panic!("a path");
    };
    Some(format!(
        "{}:{}:{}:{}",
        name(this.object().expect("a listener")),
        of("target"),
        get(event, "eventPhase").number(),
        path.len(),
    ))
}

fn find(selector: &str) -> u32 {
    let found = call(DOCUMENT, "querySelector", &[selector.into()]).expect("an answer");
    found.object().expect("an element")
}
fn attach(host: u32, mode: u32, markup: &str) -> u32 {
    let root = call(host, "attachShadow", &[Value::Held(mode)]).expect("a root");
    let root = root.object().expect("a root");
    set(root, "innerHTML", markup.into());
    root
}
fn inside(root: u32, selector: &str) -> u32 {
    let found = call(root, "querySelector", &[selector.into()]).expect("an answer");
    found.object().expect("an element")
}
fn listen(target: u32) {
    let given = ["x".into(), Value::Held(HEARS), Value::Undefined];
    call(target, "addEventListener", &given).expect("a listener");
}
fn send(target: u32, options: u32) {
    let event = new("Event", &["x".into(), Value::Held(options)]);
    call(target, "dispatchEvent", &[Value::Object(event)]).expect("an answer");
    assert_eq!(get(event, "currentTarget"), Value::Null);
}

#[test]
fn a_shadow_tree_is_apart_from_the_document() {
    start(r#"<div id="host"><i id="light"></i></div><a id="a"></a>"#);
    let host = find("#host");
    let root = attach(host, OPEN, r#"<b id="b">text</b>"#);
    assert_eq!(get(host, "shadowRoot"), Value::Object(root));
    assert_eq!(get(root, "host"), Value::Object(host));
    assert_eq!(get(root, "nodeType"), Value::Number(11.0));
    assert_eq!(get(root, "innerHTML"), r#"<b id="b">text</b>"#.into());
    assert_eq!(get(host, "innerHTML"), r#"<i id="light"></i>"#.into());
    let own = inside(root, "b");
    let found = call(DOCUMENT, "querySelector", &["b".into()]);
    assert_eq!(found, Ok(Value::Null));
    assert_eq!(get(root, "parentNode"), Value::Null);
    assert_eq!(get(own, "isConnected"), true.into());
    let root_of = |options| call(own, "getRootNode", &[options]).expect("a root");
    assert_eq!(root_of(Value::Undefined), Value::Object(root));
    assert_eq!(root_of(Value::Held(ALL)), Value::Object(DOCUMENT));
    // The host cannot go into its own tree, and has only one.
    let into = call(own, "appendChild", &[Value::Object(host)]);
    assert!(into.is_err_and(|error| error.starts_with("HierarchyRequestError")));
    let again = call(host, "attachShadow", &[Value::Held(OPEN)]);
    assert!(again.is_err_and(|error| error.starts_with("NotSupportedError")));
    let wrong = call(find("a"), "attachShadow", &[Value::Held(OPEN)]);
    assert!(wrong.is_err_and(|error| error.starts_with("NotSupportedError")));
    call(host, "remove", &[]).expect("a change");
    assert_eq!(get(own, "isConnected"), false.into());
    let reached = dom(|dom| dom.reach(&[host]));
    assert!(reached.objects.contains(&own));
}

#[test]
fn a_closed_tree_stays_hidden() {
    start(r#"<div id="host"><i id="light"></i></div>"#);
    let host = find("#host");
    let root = attach(host, CLOSED, r#"<slot id="slot"></slot>"#);
    assert_eq!(get(host, "shadowRoot"), Value::Null);
    assert_eq!(get(root, "mode"), "closed".into());
    assert_eq!(get(find("#light"), "assignedSlot"), Value::Null);
    for target in [inside(root, "slot"), DOCUMENT] {
        listen(target);
    }
    send(find("#light"), ALL);
    // The document sees the light element, its host and what is around it.
    assert_eq!(calls(), "slot:light:3:8 document:light:3:6");
}

#[test]
fn a_slot_shows_the_nodes_with_its_name() {
    start(r#"<div id="host"><i id="a" slot="one"></i>text<i id="b"></i><!-- c --></div>"#);
    let host = find("#host");
    let markup = r#"<slot id="one" name="one"></slot><slot id="rest"><b id="own"></b></slot><slot id="late"></slot>"#;
    let root = attach(host, OPEN, markup);
    let assigned = |slot: &str, options, what: &str| {
        let Ok(Value::Objects(all)) = call(inside(root, slot), what, &[options]) else {
            panic!("a list");
        };
        all.into_iter().map(name).collect::<Vec<_>>().join(" ")
    };
    let plain = Value::Undefined;
    assert_eq!(assigned("#one", plain.clone(), "assignedNodes"), "a");
    assert_eq!(
        assigned("#rest", plain.clone(), "assignedNodes"),
        "'text' b"
    );
    assert_eq!(assigned("#rest", plain.clone(), "assignedElements"), "b");
    assert_eq!(assigned("#late", plain.clone(), "assignedNodes"), "");
    let slot = get(find("#a"), "assignedSlot").object().expect("a slot");
    assert_eq!(name(slot), "one");
    set(host, "textContent", "".into());
    assert_eq!(assigned("#rest", plain, "assignedNodes"), "");
    assert_eq!(assigned("#rest", Value::Held(ALL), "assignedNodes"), "own");
}

#[test]
fn an_event_leaves_a_shadow_tree_only_if_it_is_composed() {
    start(r#"<div id="host"></div>"#);
    let host = find("#host");
    let root = attach(host, OPEN, r#"<b id="b"><i id="i"></i></b>"#);
    let own = inside(root, "i");
    for target in [own, root, host, DOCUMENT, WINDOW] {
        listen(target);
    }
    send(own, ALL);
    assert_eq!(
        calls(),
        "i:i:2:8 root:i:3:8 host:host:2:8 document:host:3:8 window:host:3:8"
    );
    send(own, INSIDE);
    assert_eq!(calls(), "i:i:2:3 root:i:3:3");
}

#[test]
fn the_focus_is_seen_at_the_host() {
    start(r#"<div id="host"></div><input id="other">"#);
    let host = find("#host");
    let root = attach(host, OPEN, r#"<input id="one"><input id="two">"#);
    let [one, two] = ["#one", "#two"].map(|own| inside(root, own));
    call(one, "focus", &[Value::Undefined]).expect("the focus");
    assert_eq!(get(DOCUMENT, "activeElement"), Value::Object(host));
    assert_eq!(get(root, "activeElement"), Value::Object(one));
    for target in [root, host] {
        let given = ["focusin".into(), Value::Held(HEARS), Value::Undefined];
        call(target, "addEventListener", &given).expect("a listener");
    }
    calls();
    // The host does not hear of a move inside of its tree.
    call(two, "focus", &[Value::Undefined]).expect("the focus");
    assert_eq!(calls(), "root:two:3:2");
    call(find("#other"), "focus", &[Value::Undefined]).expect("the focus");
    assert_eq!(get(root, "activeElement"), Value::Null);
}

#[test]
fn the_styles_of_a_tree_stay_in_it() {
    start(
        r#"<style>p, i { color: red } #host { opacity: 0.5; left: 1px } b { color: lime }</style>
        <div id="host" class="on"><b id="light">text</b></div>"#,
    );
    let host = find("#host");
    let root = attach(
        host,
        OPEN,
        r#"<style>
            :host { color: blue; opacity: 0.2; left: 2px !important }
            :host(.on) p { top: 3px } :host(.off) p { top: 4px }
            :host > p { bottom: 5px } div { opacity: 0.1 } b { opacity: 0.3 }
        </style><p id="p"><slot></slot></p>"#,
    );
    let style = |id: u32, name: &str| {
        let given = [Value::Object(id), Value::Undefined];
        let style = call(WINDOW, "getComputedStyle", &given).expect("a style");
        let style = style.object().expect("a style");
        let value = call(style, "getPropertyValue", &[name.into()]);
        value.expect("a value").text().to_owned()
    };
    // The outer tree wins, but not over what is important inside.
    assert_eq!(style(host, "color"), "rgb(0, 0, 255)");
    assert_eq!(style(host, "opacity"), "0.5");
    assert_eq!(style(host, "left"), "2px");
    let own = inside(root, "p");
    assert_eq!(style(own, "color"), "rgb(0, 0, 255)");
    assert_eq!(style(own, "top"), "3px");
    assert_eq!(style(own, "bottom"), "5px");
    let light = find("#light");
    assert_eq!(style(light, "color"), "rgb(0, 255, 0)");
    assert_eq!(style(light, "opacity"), "1");
}

#[test]
fn an_animation_is_found_in_the_trees_that_it_can_name() {
    start(r#"<style>@keyframes page { to { top: 1px } }</style><div id="host"></div>"#);
    let host = find("#host");
    let root = attach(
        host,
        OPEN,
        "<style>@keyframes own { to { opacity: 0 } }
            :host { animation: own 1s } p { animation: page 1s }</style><p></p>",
    );
    for (id, name, animation) in [(host, "opacity", "own"), (inside(root, "p"), "top", "page")] {
        let given = [Value::Object(id), Value::Undefined];
        let style = call(WINDOW, "getComputedStyle", &given).expect("a style");
        let style = style.object().expect("a style");
        let error = call(style, "getPropertyValue", &[name.into()]);
        let why = format!("the Rust DOM has no computed {name} (the animation {animation})");
        assert_eq!(error, Err(why));
    }
}

#[test]
fn a_slot_tells_that_it_shows_other_nodes() {
    start(r#"<div id="host"><b id="x" slot="b"></b></div>"#);
    let (host, x) = (find("#host"), find("#x"));
    let root = attach(
        host,
        OPEN,
        r#"<slot id="a" name="a"></slot><slot id="b" name="b"></slot>"#,
    );
    let given = ["slotchange".into(), Value::Held(HEARS), Value::Undefined];
    call(root, "addEventListener", &given).expect("a listener");
    // The slots that told of a change, in their order. The first call is for the new slots.
    let told = || {
        calls();
        observers::notify(false).expect("told");
        let all = calls();
        let slots = all.split(' ').filter_map(|call| call.split(':').nth(1));
        slots.collect::<Vec<_>>().join(" ")
    };
    assert_eq!(told(), "b");
    let attribute = |id: u32, name: &str, value: &str| {
        call(id, "setAttribute", &[name.into(), value.into()]).expect("set");
    };
    attribute(x, "slot", "a");
    assert_eq!(told(), "b a");
    // The same name again changes nothing.
    attribute(x, "slot", "a");
    assert_eq!(told(), "");
    call(x, "removeAttribute", &["slot".into()]).expect("removed");
    assert_eq!(told(), "a");
    attribute(inside(root, "#a"), "name", "");
    assert_eq!(told(), "a");
    call(x, "remove", &[]).expect("removed");
    assert_eq!(told(), "a");
    // Its own content is shown while nothing else is.
    set(inside(root, "#a"), "textContent", "none".into());
    assert_eq!(told(), "a");
    call(host, "append", &["text".into()]).expect("added");
    assert_eq!(told(), "a");
    set(inside(root, "#a"), "textContent", "hidden".into());
    assert_eq!(told(), "");
    // A slot that goes shows nothing any more, and the next one with the name takes over.
    attribute(inside(root, "#b"), "name", "");
    assert_eq!(told(), "");
    call(inside(root, "#a"), "remove", &[]).expect("removed");
    assert_eq!(told(), "b");
    // A comment is in no slot.
    let comment = id(call(DOCUMENT, "createComment", &["c".into()]));
    call(host, "append", &[Value::Object(comment)]).expect("added");
    assert_eq!(told(), "");
}

#[test]
fn a_slot_that_an_observer_changes_is_told_in_the_next_round() {
    start(r#"<div id="host"><b id="x"></b></div>"#);
    let root = attach(
        find("#host"),
        OPEN,
        r#"<slot id="a" name="a"></slot><slot id="b"></slot>"#,
    );
    let given = ["slotchange".into(), Value::Held(HEARS), Value::Undefined];
    call(root, "addEventListener", &given).expect("a listener");
    observers::notify(false).expect("told");
    calls();
    // Nobody observes the page here, and one microtask is enough for several changes.
    let text = |text: &str| call(find("#host"), "append", &[text.into()]).expect("added");
    text("one");
    text("two");
    assert_eq!(calls(), "microtask:false");
    observers::notify(false).expect("told");
    assert_eq!(calls(), "root:b:3:2");

    let observer = new("MutationObserver", &[Value::Held(MOVES)]);
    let given = [Value::Object(find("#host")), Value::Held(ATTRIBUTES)];
    call(observer, "observe", &given).expect("observed");
    text("three");
    let given = ["title".into(), "new".into()];
    call(find("#host"), "setAttribute", &given).expect("set");
    assert_eq!(calls(), "microtask:false");
    observers::notify(false).expect("told");
    let told = calls();
    // It moves `#x` first, so the slots ask for another round, and then the first round ends.
    assert_eq!(told, "microtask:false moved root:b:3:2");
    observers::notify(false).expect("told");
    assert_eq!(calls(), "root:b:3:2 root:a:3:2");
}
