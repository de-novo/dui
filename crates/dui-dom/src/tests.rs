use super::value::{Host, THROWN};
use super::*;
use std::cell::{Cell, RefCell};

mod blob;
mod custom;
mod frames;
mod popover;
mod reader;
mod shadow;
mod style_digits;
mod worker;

const PAGE: &str = r#"<!doctype html><html lang="en"><head><title>T</title></head><body><div id="root"></div></body></html>"#;
const NOTHING: u32 = u32::MAX;

/// JavaScript functions are numbers here. Each call is kept, and some functions act.
struct Page;
/// Prevents the default action.
const PREVENTS: u32 = 51;
/// Throws.
const THROWS: u32 = 52;
/// Shows the popover `#other` and notes the error.
const OPENS: u32 = 53;
/// Hides the popover that hears it.
const HIDES: u32 = 54;
/// Options with `once`, `subtree`, `childList` and `cancelable`.
const OPTIONS: u32 = 60;
const ATTRIBUTES: u32 = 61;

thread_local! {
    static MEASURE: Cell<Option<f64>> = const { Cell::new(None) };
    static DATE: Cell<f64> = const { Cell::new(0.0) };
    static SCROLL: Cell<[f64; 2]> = const { Cell::new([0.0; 2]) };
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}
fn note(text: String) {
    CALLS.with_borrow_mut(|calls| calls.push(text));
}
fn calls() -> String {
    CALLS.take().join(" ")
}

impl Host for Page {
    fn compile_handler(&self, _: &str) -> Answer {
        missing("onformdata attribute")
    }
    fn call(&self, function: u32, this: Value, arguments: &[Value]) -> Answer {
        let told = custom::told(function, &this, arguments);
        if let Some(told) = told.or_else(|| shadow::told(function, &this, arguments)) {
            note(told);
            return Ok(Value::Undefined);
        }
        let event = arguments.first().and_then(Value::object);
        let kind = event.map(|event| get(event, "type"));
        note(format!(
            "{function}:{}",
            kind.as_ref().map_or("", Value::text)
        ));
        if function == PREVENTS {
            call(event.expect("an event"), "preventDefault", &[]).expect("an event");
        }
        if function == OPENS {
            let answer = call(query("#other"), "showPopover", &[Value::Undefined]);
            note(answer.map_or_else(|error| error, |_| "shown".into()));
        }
        if function == HIDES {
            let target = id(Ok(get(event.expect("an event"), "target")));
            call(target, "hidePopover", &[])?;
        }
        if function == THROWS {
            Err(THROWN.into())
        } else {
            Ok(Value::Undefined)
        }
    }
    fn construct(&self, class: u32) -> Answer {
        custom::construct(class)
    }
    fn promise(&self) -> Answer {
        Ok(Value::Held(custom::PROMISE))
    }
    fn property(&self, object: u32, name: &str, _: char) -> Answer {
        if let Some(value) =
            custom::property(object, name).or_else(|| shadow::property(object, name))
        {
            return Ok(value);
        }
        if object == 8000 {
            return Ok(match name {
                "disabled" => true.into(),
                "media" => "print".into(),
                _ => Value::Undefined,
            });
        }
        let known = object == OPTIONS
            && ["once", "subtree", "childList", "cancelable"].contains(&name)
            || object == ATTRIBUTES && name == "attributes";
        Ok(if known {
            Value::Bool(true)
        } else {
            Value::Undefined
        })
    }
    fn flags(&self, object: u32, names: &[&str]) -> Answer<Vec<Option<bool>>> {
        let read = |name: &&str| match self.property(object, name, 'B')? {
            Value::Undefined => Ok(None),
            value => Ok(Some(value.is_true())),
        };
        names.iter().map(read).collect()
    }
    fn report(&self) {
        note("reported".into());
    }
    fn microtask(&self, own: bool) {
        note(format!("microtask:{own}"));
    }
    fn leave(&self, address: &str, _: bool) -> Answer<()> {
        note(format!("leave:{address}"));
        Ok(())
    }
    fn reload(&self) -> Answer<()> {
        Ok(())
    }
    fn traverse(&self, _: i32) -> Answer<()> {
        Ok(())
    }
    fn queue(&self, task: usize, _: f64) {
        note(format!("queue:{task}"));
    }
    fn throw(&self, _: &Value) {}
    fn not_implemented(&self, what: &str) {
        note(what.into());
    }
    fn lose_focus(&self) {
        note("lost".into());
    }
    fn now(&self) -> f64 {
        7.0
    }
    fn scroll(&self, axis: u32) -> f64 {
        SCROLL.get()[axis as usize]
    }
    fn date(&self) -> f64 {
        DATE.get()
    }
    fn activate(&self, element: u32, event: u32) -> Answer<()> {
        events::activate(element, event).map(drop)
    }
    fn matches_pattern(&self, _: &str, _: &str) -> bool {
        panic!("pattern requires V8")
    }
    fn buffer(&self, _: std::rc::Rc<[u8]>) -> Answer {
        Ok(Value::Held(78))
    }
    fn decode(&self, bytes: &[u8], label: &str) -> Answer<Option<Value>> {
        Ok((label == "utf-8").then(|| String::from_utf8_lossy(bytes).into_owned().into()))
    }
    fn used_size(&self, element: u32, name: &str, border_box: bool) -> Answer<Option<f64>> {
        // A real measurement can reenter the document.
        let tag = dom(|dom| dom.element(element).expect("element").name.clone());
        note(format!("{tag}:{name}:{border_box}"));
        Ok(MEASURE.get())
    }
    fn supports(&self, _: u32, _: &str, _: &str) -> Answer {
        Ok(Value::Bool(true))
    }
    /// Good enough for the addresses of these tests.
    fn address(&self, text: &str, base: &str, _: Option<(&str, &str)>) -> Option<Vec<String>> {
        let origin = "https://app.test";
        let href = match text.chars().next() {
            Some('#') => format!("{}{text}", base.split('#').next()?),
            Some('/') => format!("{origin}{text}"),
            _ => text.to_owned(),
        };
        let path = href.strip_prefix(origin)?;
        let (path, hash) = path.split_once('#').unwrap_or((path, ""));
        let hash = if hash.is_empty() {
            String::new()
        } else {
            format!("#{hash}")
        };
        let parts = [
            &href, "https:", "", "", "app.test", "app.test", "", path, "", &hash, origin,
        ];
        Some(parts.map(str::to_owned).to_vec())
    }
}

fn start(body: &str) {
    use_host(&Page);
    let page = PAGE.replace("<div id=\"root\"></div>", body);
    open(&page, "https://app.test/start", 390.0, 844.0).expect("a page");
    calls();
}
/// The number of a member, which the host reads in its line.
fn member(this: u32, name: &str, kind: &str, column: usize) -> usize {
    let own = members::known(dom(|dom| dom.interface(this))).expect("an interface");
    let lines = members::describe();
    let found = lines.lines().find_map(|line| {
        let line: Vec<_> = line.split('\t').collect();
        let fits = line[0] == kind && line[2] == name && members::inherits(own, line[1]);
        fits.then(|| line[column].parse().expect("a number that is built"))
    });
    found.unwrap_or_else(|| panic!("no {name}"))
}
fn call(this: u32, name: &str, arguments: &[Value]) -> Answer {
    members::invoke(member(this, name, "F", 3), this, arguments)
}
fn get(this: u32, name: &str) -> Value {
    members::invoke(member(this, name, "G", 3), this, &[]).expect("a value")
}
fn set(this: u32, name: &str, value: Value) {
    members::invoke(member(this, name, "G", 4), this, &[value]).expect("a setter");
}
fn new(interface: &str, arguments: &[Value]) -> u32 {
    let Ok(Value::Number(index)) = members::find(interface, "") else {
        panic!("no {interface}")
    };
    id(members::invoke(index as usize, NOTHING, arguments))
}
fn id(answer: Answer) -> u32 {
    answer.expect("an object").object().expect("an object")
}
fn query(selector: &str) -> u32 {
    id(call(DOCUMENT, "querySelector", &[selector.into()]))
}
fn listen(this: u32, event: &str, function: u32, options: Value) {
    let arguments = [event.into(), Value::Held(function), options];
    call(this, "addEventListener", &arguments).expect("a listener");
}
fn html(this: u32) -> String {
    get(this, "innerHTML").text().to_owned()
}

#[test]
fn a_mouse_event_keeps_its_place_on_the_page() {
    start("");
    SCROLL.set([3.0, 400.0]);
    let event = new("MouseEvent", &["click".into(), Value::Undefined]);
    events::set_field(event, "MouseEvent", "clientY", 20.0.into()).expect("a place");
    // The page scrolls on.
    SCROLL.set([0.0; 2]);
    let read = |name| get(event, name);
    assert_eq!([read("pageX"), read("pageY")], [3.0.into(), 420.0.into()]);
}

#[test]
fn an_event_passes_the_window_and_comes_back() {
    start(r#"<p><button>go</button></p>"#);
    let (button, body) = (query("button"), query("body"));
    listen(WINDOW, "click", 1, Value::Bool(true));
    listen(body, "click", THROWS, Value::Undefined);
    listen(body, "click", 2, Value::Held(OPTIONS));
    listen(button, "click", 3, Value::Undefined);
    call(button, "click", &[]).expect("a click");
    assert_eq!(calls(), "1:click 3:click 52:click reported 2:click");
    // `once` was for one click only.
    call(button, "click", &[]).expect("a click");
    assert_eq!(calls(), "1:click 3:click 52:click reported");
}

#[test]
fn a_prevented_click_leaves_a_box_as_it_was() {
    start(r#"<input type="checkbox">"#);
    let field = query("input");
    call(field, "click", &[]).expect("a click");
    assert_eq!(get(field, "checked"), Value::Bool(true));
    listen(field, "click", PREVENTS, Value::Undefined);
    call(field, "click", &[]).expect("a click");
    assert_eq!(get(field, "checked"), Value::Bool(true));
}

#[test]
fn an_observer_of_the_worker_hears_only_between_its_start_and_its_end() {
    start("<p><i><b></b></i></p>");
    let [p, i, b] = ["p", "i", "b"].map(query);
    let [own, other] = [70, 71].map(|run| new("MutationObserver", &[Value::Held(run)]));
    observers::own(own).expect("an observer");
    let all = Value::Undefined;
    let watch = || observers::watch(own, crate::DOCUMENT, 1 | 2 | 4 | 8, &all).expect("options");
    let heard = || {
        let heard = observers::heard(own).expect("an observer of the worker");
        let end = heard
            .iter()
            .map(|record| (record[1].clone(), record[4].clone()));
        end.collect::<Vec<_>>()
    };
    let name = |id: u32, name: &str| (Value::Object(id), Value::from(name));
    call(other, "observe", &[Value::Object(p), Value::Held(OPTIONS)]).expect("options");
    set(b, "id", "before".into());
    watch();
    set(b, "id", "inside".into());
    call(i, "remove", &[]).expect("a removal");
    set(b, "title", "in a removed tree".into());
    let removal = (Value::Object(p), Value::Null);
    assert_eq!(heard(), [name(b, "id"), removal, name(b, "title")]);
    set(b, "lang", "nobody takes it".into());
    call(own, "disconnect", &[]).expect("an end");
    set(p, "id", "between".into());
    assert_eq!(heard(), []);
    // The tree that was removed the last time is not in the document.
    watch();
    set(b, "id", "removed before".into());
    set(p, "id", "inside".into());
    assert_eq!(heard(), [name(p, "id")]);
    // Two starts are one.
    watch();
    set(p, "id", "once".into());
    assert_eq!(heard(), [name(p, "id")]);
    let page = call(other, "takeRecords", &[]).expect("records");
    assert!(matches!(page, Value::Objects(all) if all.len() == 1));
    // Only some attributes, and nothing below.
    let names = Value::Texts(vec!["id".into()]);
    observers::watch(own, p, 1 | 16, &names).expect("options");
    call(own, "disconnect", &[]).expect("an end");
    observers::watch(own, p, 1 | 16, &names).expect("options");
    for (node, attribute) in [(p, "title"), (p, "id"), (b, "id")] {
        set(node, attribute, "some".into());
    }
    assert_eq!(heard(), [name(p, "id")]);
    observers::watch(own, p, 8, &all).expect_err("nothing to observe");
}

#[test]
fn observers_of_the_worker_wait_apart_from_those_of_the_page() {
    start("");
    let body = query("body");
    let [own, other] = [70, 71].map(|run| new("MutationObserver", &[Value::Held(run)]));
    observers::own(own).expect("an observer");
    for observer in [own, other] {
        let arguments = [Value::Object(body), Value::Held(OPTIONS)];
        call(observer, "observe", &arguments).expect("options");
    }
    set(body, "innerHTML", "<i></i><b></b>".into());
    assert_eq!(calls(), "microtask:true microtask:false");
    observers::notify(false).expect("records");
    assert_eq!(calls().split(' ').next(), Some("71:"));
    observers::notify(true).expect("records");
    assert_eq!(calls(), "70:");
    let heard = observers::heard(own).expect("an observer of the worker");
    let nodes = |at: usize| heard[0][at].clone();
    let children = ["i", "b"].map(query).to_vec();
    assert_eq!(heard.len(), 1);
    assert_eq!(
        [nodes(1), nodes(2)],
        [Value::Object(body), Value::Objects(children)]
    );
    let arguments = [Value::Object(body), Value::Held(ATTRIBUTES)];
    call(own, "observe", &arguments).expect("options");
    set(body, "id", "a".into());
    let width = [Value::from("urn:test"), "p:width".into(), "1".into()];
    call(body, "setAttributeNS", &width).expect("an attribute");
    let heard = observers::heard(own).expect("an observer of the worker");
    let names = |at: usize| [heard[at][4].clone(), heard[at][5].clone()];
    assert_eq!(names(0), ["id".into(), Value::Null]);
    assert_eq!(names(1), ["width".into(), "urn:test".into()]);
    calls();
    call(own, "observe", &[Value::Object(body), Value::Held(OPTIONS)]).expect("options");
    call(body, "replaceChildren", &[]).expect("no children");
    assert!(!calls().is_empty());
    call(body, "replaceChildren", &[]).expect("no children");
    assert_eq!(calls(), "");
}

fn children_of(node: u32) -> usize {
    lists::length(id(Ok(get(node, "childNodes")))).expect("children")
}

#[test]
fn markup_goes_in_and_comes_out() {
    start("");
    let body = query("body");
    let text =
        r#"<ul><li a="&quot;">1 &lt; 2</li><!--c--><li>3</li></ul><template><p>x</p></template>"#;
    set(body, "innerHTML", text.into());
    assert_eq!(html(body), text);
    assert_eq!(
        get(query("template"), "childNodes")
            .object()
            .map(lists::length),
        Some(Ok(0))
    );
    set(body, "innerHTML", "<style></style>".into());
    for sheet in ["a > b {}", "", "i {}"] {
        set(query("style"), "innerHTML", sheet.into());
        assert_eq!(html(query("style")), sheet);
    }
    set(body, "innerHTML", text.into());
    let made = id(call(
        DOCUMENT,
        "createElement",
        &["template".into(), Value::Undefined],
    ));
    set(made, "innerHTML", "<b></b>".into());
    let content = id(Ok(get(made, "content")));
    let copy = id(call(content, "cloneNode", &[true.into()]));
    assert_eq!([made, content, copy].map(children_of), [0, 1, 1]);
    let rows = call(
        DOCUMENT,
        "querySelectorAll",
        &["ul > li:not([a]), li:first-child".into()],
    );
    assert_eq!(lists::length(id(rows)), Ok(2));
    call(
        query("li"),
        "insertAdjacentHTML",
        &["afterend".into(), "<li>2</li>".into()],
    )
    .expect("markup");
    assert_eq!(get(query("ul"), "textContent"), "1 < 223".into());
}

#[test]
fn markup_in_an_element_with_raw_text_is_its_text() {
    start("");
    for name in ["noscript", "style", "script"] {
        let made = call(DOCUMENT, "createElement", &[name.into(), Value::Undefined]);
        let made = id(made);
        set(made, "innerHTML", "<b>1 & 2</b>\r\n".into());
        assert_eq!(get(made, "textContent"), "<b>1 & 2</b>\n".into(), "{name}");
        assert_eq!(
            (children_of(made), html(made)),
            (1, "<b>1 & 2</b>\n".into())
        );
    }
}
#[test]
fn a_parsed_element_knows_its_place() {
    start("é<style>a{}</style>");
    let page = PAGE.replace("<div id=\"root\"></div>", "é<style>a{}</style>");
    let at = page.find("<style").expect("a style");
    let own = [at, at + 7, at + 10].map(|end| end.to_string()).to_vec();
    assert_eq!(place(query("style")), Ok(Value::Texts(own)));
    let made = id(call(
        DOCUMENT,
        "createElement",
        &["style".into(), Value::Undefined],
    ));
    assert_eq!(place(made), Ok(Value::Null));
}

#[test]
fn an_unrelated_change_requests_no_focus_frame() {
    start("<div><input></div><section><p>status</p></section>");
    call(query("input"), "focus", &[]).expect("focus");
    set(query("p"), "className", "active".into());
    set(query("p"), "textContent", "ready".into());
    assert_eq!(calls(), "");
    set(query("section"), "className", "next".into());
    assert_eq!(calls(), "lost");
}

#[test]
fn the_frame_checks_the_final_style_of_the_focused_field() {
    for (target, name, value, loses_focus) in [
        ("input", "style", "display:none", true),
        ("div", "class", "gone", true),
        ("div", "data-state", "closed", true),
        ("div", "hidden", "", true),
        ("input", "style", "visibility:hidden", true),
        ("div", "style", "visibility:hidden", true),
        ("div", "style", "opacity:0", false),
        ("div", "style", "display:block", false),
    ] {
        start("<style>.gone, [data-state=closed] { display:none }</style><div><input></div>");
        let field = query("input");
        call(field, "focus", &[]).expect("focus");
        listen(field, "blur", 1, Value::Undefined);
        listen(field, "focusout", 2, Value::Undefined);
        let parent = query("div");
        let write = |id, key: &str, text: &str| {
            call(id, "setAttribute", &[key.into(), text.into()]).expect("write");
        };
        write(parent, "style", "display:none");
        write(parent, "style", "");
        write(query(target), name, value);
        assert_eq!(get(DOCUMENT, "activeElement"), Value::Object(field));
        calls();
        focus::fix().expect("frame");
        focus::fix().expect("later frame");
        let expected = if loses_focus { query("body") } else { field };
        assert_eq!(
            get(DOCUMENT, "activeElement"),
            Value::Object(expected),
            "{name}={value}"
        );
        assert_eq!(calls(), if loses_focus { "1:blur 2:focusout" } else { "" });
    }
}

#[test]
fn a_field_that_gets_disabled_loses_the_focus_later() {
    start("<input>");
    let field = query("input");
    call(field, "focus", &[Value::Undefined]).expect("focus");
    listen(field, "blur", 1, Value::Undefined);
    set(field, "disabled", true.into());
    assert_eq!(calls(), "lost");
    assert_eq!(get(DOCUMENT, "activeElement"), Value::Object(field));
    focus::fix().expect("a blur");
    assert_eq!(calls(), "1:blur");
    assert_eq!(get(DOCUMENT, "activeElement"), Value::Object(query("body")));
}

#[test]
fn a_form_and_a_select_have_the_indexes_and_names_of_their_controls() {
    start(
        "<form><input id=mail><p><button name=send></button></p></form><select name=size form=x><optgroup><option>S<option>M</optgroup></select><input type=radio name=a form=f><input type=radio name=a form=f><form id=f></form>",
    );
    let (form, select) = (query("form"), query("select"));
    assert_eq!(lists::length(form), Ok(2));
    assert_eq!(lists::at(form, 1), Ok(Value::Object(query("button"))));
    assert_eq!(lists::at(form, 2), Ok(Value::Undefined));
    assert_eq!(
        lists::named(form, "mail"),
        Ok(Value::Object(query("input")))
    );
    assert_eq!(lists::named(form, "size"), Ok(Value::Undefined));
    assert_eq!(
        lists::names(form),
        Ok(Value::Texts(vec!["mail".into(), "send".into()]))
    );
    assert_eq!(lists::length(select), Ok(2));
    assert_eq!(lists::at(select, 0), Ok(Value::Object(query("option"))));
}
#[test]
fn the_window_finds_an_element_by_the_name_that_it_has_now() {
    start(
        "<p id=parsed></p><form name=f></form><p name=g></p><template><i id=inert></i></template>",
    );
    let window = |name: &str| lists::named(super::WINDOW, name).expect("an answer");
    let (p, none) = (query("p"), Value::Undefined);
    assert_eq!(window("parsed"), Value::Object(p));
    assert_eq!(window("f"), Value::Object(query("form")));
    for name in ["g", "inert", "absent", "", "0"] {
        assert_eq!(window(name), none, "{name}");
    }
    let make = |tag: &str| id(call(DOCUMENT, "createElement", &[tag.into()]));
    let (outer, image) = (make("div"), make("img"));
    set(outer, "id", "outer".into());
    call(image, "setAttribute", &["name".into(), "image".into()]).expect("a name");
    call(outer, "appendChild", &[Value::Object(image)]).expect("a child");
    assert_eq!(
        (window("outer"), window("image")),
        (none.clone(), none.clone())
    );
    call(query("body"), "appendChild", &[Value::Object(outer)]).expect("a child");
    assert_eq!(window("outer"), Value::Object(outer));
    assert_eq!(window("image"), Value::Object(image));
    set(outer, "id", "renamed".into());
    assert_eq!(
        (window("outer"), window("renamed")),
        (none.clone(), Value::Object(outer))
    );
    let own = id(call(outer, "getAttributeNode", &["id".into()]));
    set(own, "value", "again".into());
    assert_eq!(
        (window("renamed"), window("again")),
        (none.clone(), Value::Object(outer))
    );
    call(outer, "removeAttribute", &["id".into()]).expect("no id");
    assert_eq!(window("again"), none);
    call(outer, "setAttributeNode", &[Value::Object(own)]).expect("an id");
    assert_eq!(window("again"), Value::Object(outer));
    call(outer, "remove", &[]).expect("no parent");
    assert_eq!((window("again"), window("image")), (none.clone(), none));
    let copy = id(call(outer, "cloneNode", &[true.into()]));
    call(query("body"), "appendChild", &[Value::Object(copy)]).expect("a child");
    assert_eq!(window("again"), Value::Object(copy));
    set(copy, "innerHTML", "<img name=late>".into());
    assert_eq!(window("late"), Value::Object(query("img[name=late]")));
}
#[test]
fn controls_with_one_name_are_a_live_group() {
    start(
        "<form><input type=radio name=a value=1 checked><input type=radio name=a value=2><input type=radio name=a></form>",
    );
    let form = query("form");
    let Ok(Value::Object(group)) = lists::named(form, "a") else {
        panic!("no group")
    };
    assert_eq!(lists::named(form, "a"), Ok(Value::Object(group)));
    assert_eq!(lists::names(form), Ok(Value::Texts(vec!["a".into()])));
    assert_eq!(
        (get(group, "value"), get(group, "length")),
        ("1".into(), Value::Number(3.0))
    );
    set(group, "value", "2".into());
    assert_eq!(get(query("[value='2']"), "checked"), true.into());
    set(group, "value", "none".into());
    assert_eq!(get(group, "value"), "2".into());
    call(query("[value='2']"), "remove", &[]).expect("remove");
    assert_eq!(
        (get(group, "value"), get(group, "length")),
        ("".into(), Value::Number(2.0))
    );
}
#[test]
fn the_history_keeps_its_states() {
    start("");
    let state = Value::Held(9);
    let to = [state.clone(), "".into(), "/two".into()];
    call(HISTORY, "pushState", &to).expect("a state");
    assert_eq!(get(LOCATION, "pathname"), "/two".into());
    assert_eq!(get(HISTORY, "state"), state);
    window::traverse(-1).expect("a move");
    assert_eq!(calls(), "queue:0");
    listen(WINDOW, "popstate", 1, Value::Undefined);
    window::run(0).expect("a task");
    assert_eq!(
        (calls(), get(LOCATION, "pathname")),
        ("1:popstate".into(), "/start".into())
    );
    set(LOCATION, "href", "/three".into());
    assert_eq!(calls(), "leave:https://app.test/three");
    window::navigate("https://app.test/three", false).expect("another page");
    assert_eq!(calls(), "navigation to another Document");
}

#[test]
fn an_api_that_is_not_built_has_no_number() {
    start("");
    assert!(members::describe().contains("F\tDocument\tcreateExpression\t-1\t"));
    let number = |name| members::find("Element", name).map(|at| format!("{at:?}"));
    assert_ne!(number("innerHTML"), number("innerHTML="));
    assert!(members::find("Element", "localName=").is_err());
    let error = members::find("Document", "createExpression").expect_err("no function");
    assert_eq!(error, "the Rust DOM has no Document.createExpression");
}

/// The answers of Chrome 159 for the same steps.
#[test]
fn a_dialog_is_modal_from_show_modal_until_it_closes_or_leaves() {
    start("<main><dialog></dialog></main><dialog open></dialog>");
    let dialog = query("main dialog");
    let is_modal =
        || call(dialog, "matches", &[":modal".into()]).expect("an answer") == true.into();
    let mark = |on| dom(|dom| dom.mark_modal(dialog, on));
    let open = |on: bool| set(dialog, "open", on.into());
    assert!(!is_modal());
    // `show()` and the attribute alone.
    open(true);
    assert!(!is_modal());
    mark(true);
    assert!(is_modal());
    assert_eq!(query("dialog:modal"), dialog);
    open(false);
    assert!(is_modal());
    open(true);
    mark(false);
    assert!(!is_modal());
    mark(true);
    let copy = id(call(dialog, "cloneNode", &[false.into()]));
    assert_eq!(call(copy, "matches", &[":modal".into()]), Ok(false.into()));
    let parent = query("main");
    call(parent, "remove", &[]).expect("removed");
    assert!(!is_modal());
    call(query("body"), "append", &[Value::Object(parent)]).expect("back");
    assert!(!is_modal());
    mark(true);
    call(query("body"), "append", &[Value::Object(dialog)]).expect("moved");
    assert!(!is_modal());
}

#[test]
fn a_rule_for_a_modal_dialog_counts_as_soon_as_it_is_modal() {
    start("<style>dialog:modal{position:fixed}</style><dialog open></dialog>");
    let dialog = query("dialog");
    let style = id(call(
        WINDOW,
        "getComputedStyle",
        &[Value::Object(dialog), Value::Undefined],
    ));
    assert_eq!(get(style, "position"), "absolute".into());
    dom(|dom| dom.mark_modal(dialog, true));
    assert_eq!(get(style, "position"), "fixed".into());
}

#[test]
fn media_queries_follow_the_screen_and_the_reader() {
    let chosen = [
        ("prefers-color-scheme".into(), "dark".into(), true),
        ("hover".into(), "none".into(), false),
    ];
    let screen = media::Screen {
        width: 390.0,
        height: 844.0,
        chosen: &chosen,
    };
    let ask = |text: &str| media::matches(text, &screen).expect("a query");
    for (query, normal, matches) in [
        ("", "", true),
        (
            "screen and (MIN-width:390px)",
            "screen and (min-width: 390px)",
            true,
        ),
        ("(min-width: 24.375em)", "(min-width: 24.375em)", true),
        ("(max-width: 389.9px)", "(max-width: 389.9px)", false),
        ("(300px<width<=390px)", "(300px < width <= 390px)", true),
        (
            "(300px < width >= 390px)",
            "(300px < width >= 390px)",
            false,
        ),
        (
            "print, (orientation:portrait)",
            "print, (orientation: portrait)",
            true,
        ),
        ("not screen", "not screen", false),
        ("not (hover)", "not (hover)", true),
        (
            "(prefers-color-scheme: dark) and (hover: none)",
            "(prefers-color-scheme: dark) and (hover: none)",
            true,
        ),
        (
            "((width < 1px) or (color)) and (grid: 0)",
            "((width < 1px) or (color)) and (grid: 0)",
            true,
        ),
        (
            "(min-aspect-ratio: 1/2)",
            "(min-aspect-ratio: 1 / 2)",
            false,
        ),
        (
            "(-webkit-min-device-pixel-ratio: 1.5)",
            "(-webkit-min-device-pixel-ratio: 1.5)",
            false,
        ),
        ("(min-resolution: 96dpi)", "(min-resolution: 96dpi)", true),
        (
            "(min-width: calc(300px + 5.625rem))",
            "(min-width: calc(300px + 5.625rem))",
            true,
        ),
        (
            "(width < calc(2 * (200px - 5px)))",
            "(width < calc(2 * (200px - 5px)))",
            false,
        ),
        (
            "(width = min(1in * 9, 390px))",
            "(width = min(1in * 9, 390px))",
            true,
        ),
        (
            "(max-width: clamp(1px, 50vw, 3px))",
            "(max-width: clamp(1px, 50vw, 3px))",
            false,
        ),
        (
            "(min-resolution: calc(48dpi * 2))",
            "(min-resolution: calc(48dpi * 2))",
            true,
        ),
        // Neither a number nor an area is a length.
        (
            "not (width > calc(1px * 1px))",
            "not (width > calc(1px * 1px))",
            false,
        ),
        (
            "not (width > calc(1px + 1))",
            "not (width > calc(1px + 1))",
            false,
        ),
        // An unknown feature is neither true nor false.
        ("not (made-up)", "not (made-up)", false),
        ("(width: 1px) and", "not all", false),
        ("(width: 1px) and (color) or (color)", "not all", false),
    ] {
        assert_eq!(ask(query), (normal.to_owned(), matches), "{query}");
    }
    let error = media::matches("(width > round(1px, 2px))", &screen).expect_err("round");
    assert_eq!(error, "the Rust DOM has no round() in a media query");
}

#[test]
fn a_page_sees_its_cookies_in_order_until_they_end() {
    start("");
    let write = |text: &str| set(DOCUMENT, "cookie", text.into());
    for text in [
        "a=1; path=/",
        "b=2; max-age=60",
        "c=3; path=/start",
        "d=4; path=/other",
    ] {
        write(text);
    }
    write("a=5; path=/");
    assert_eq!(get(DOCUMENT, "cookie"), "c=3; a=5; b=2".into());
    DATE.set(60_000.0);
    assert_eq!(get(DOCUMENT, "cookie"), "c=3; a=5".into());
    write("a=; path=/; expires=Thu, 01 Jan 1970 00:00:00 GMT");
    assert_eq!(get(DOCUMENT, "cookie"), "c=3".into());
}

#[test]
fn a_repeated_html_or_body_tag_adds_what_is_missing() {
    let text = "<html lang=en><body class=page><html lang=ko dir=ltr><body class=other id=orders>";
    use_host(&Page);
    open(text, "https://app.test/", 390.0, 844.0).expect("a page");
    let shown = |name: &str| get(query(name), "outerHTML");
    let body = r#"<body class="page" id="orders"></body>"#;
    assert_eq!(shown("body"), body.into());
    let html = format!(r#"<html lang="en" dir="ltr"><head></head>{body}</html>"#);
    assert_eq!(shown("html"), html.into());
}

/// The computed values of an element in a page with these sheets and this body.
#[track_caller]
fn styles(css: &str, body: &str, wanted: &str, names: &str) -> Vec<Result<String, String>> {
    use_host(&Page);
    let page = format!("<!doctype html><style>{css}</style><body>{body}");
    open(&page, "https://app.test/", 390.0, 844.0).expect("a page");
    let element = query(wanted);
    let style = call(
        WINDOW,
        "getComputedStyle",
        &[Value::Object(element), Value::Undefined],
    );
    let style = style.expect("a style").object().expect("an object");
    let read = |name: &str| {
        call(style, "getPropertyValue", &[name.into()]).map(|value| value.text().to_owned())
    };
    names.split(' ').map(read).collect()
}
#[track_caller]
fn has_style(css: &str, body: &str, names: &str, values: &[&str]) {
    let found: Vec<_> = styles(css, body, "#a", names)
        .into_iter()
        .map(|value| value.unwrap_or_else(|error| error))
        .collect();
    assert_eq!(found, values, "{css} {body}");
}

#[test]
fn the_strongest_declaration_gives_the_computed_value() {
    has_style(
        "p{color:red} #a{color:blue} p{color:lime!important}",
        "<p id=a>",
        "color",
        &["rgb(0, 255, 0)"],
    );
    has_style(
        "#a{z-index:1} p{z-index:2}",
        "<p id=a style='z-index:3'>",
        "z-index",
        &["3"],
    );
    has_style(
        "#a{z-index:1!important}",
        "<p id=a style='z-index:3'>",
        "z-index",
        &["1"],
    );
    // Layers count before the specificity, and the other way round for important declarations.
    has_style(
        "@layer x, y; @layer y{p{z-index:2;top:2px!important}} @layer x{#a{z-index:1;top:1px!important}}",
        "<p id=a>",
        "z-index top",
        &["2", "1px"],
    );
    has_style(
        ":where(#a){z-index:1} p{z-index:2} p{z-index:3;z-index:4;z-index:x}",
        "<p id=a>",
        "z-index",
        &["4"],
    );
    has_style(
        "#a{ &.b{z-index:1} @media (width < 400px){z-index:2} @media (width > 400px){z-index:3} }",
        "<p id=a class=b>",
        "z-index",
        &["1"],
    );
    has_style(
        "p{color:red} p{color:revert} b{color:blue} b{color:initial} i{color:inherit}",
        "<p>x<b><i id=a>",
        "color",
        &["rgb(0, 0, 0)"],
    );
}

#[test]
fn variables_and_shorthands_give_computed_values() {
    has_style(
        ":root{--m:4px;--both:var(--m) calc(var(--m)*2)} #a{margin:var(--both)} ",
        "<p id=a>",
        "margin-top margin-left margin --m",
        &["4px", "8px", "4px 8px", "4px"],
    );
    has_style(
        "#a{--x:var(--y);--y:var(--x);color:var(--x);padding:var(--none,1em) 0;font-size:20px}",
        "<p id=a>",
        "color padding-top",
        &["rgb(0, 0, 0)", "20px"],
    );
    has_style(
        "@property --p{syntax:'*';inherits:false;initial-value:3} div{--p:9} #a{z-index:var(--p)}",
        "<div><p id=a>",
        "z-index",
        &["3"],
    );
    has_style(
        "#a{margin-inline:1px 2px;margin-left:5px} div{direction:rtl}",
        "<div><p id=a>",
        "margin-left margin-right",
        &["5px", "1px"],
    );
    has_style(
        "#a{animation:.2s ease enter, leave 1s}",
        "<p id=a>",
        "animation-name",
        &["enter, leave"],
    );
}

#[test]
fn computed_values_follow_the_other_properties() {
    has_style(
        "#a{padding:clamp(1rem,5vw,4rem);padding-left:10vi}",
        "<p id=a>",
        "padding-top padding-left",
        &["19.5px", "39px"],
    );
    has_style(
        "#a{font-size:1.5em;line-height:2;width:50vw;border-bottom:.4px solid} body{font-size:10px}",
        "<p id=a>",
        "font-size line-height width border-bottom-width border-top-width",
        &["15px", "30px", "195px", "1px", "0px"],
    );
    has_style(
        "body{display:flex} #a{overflow-x:hidden;position:absolute;float:left}",
        "<span id=a>",
        "display overflow-y float overflow",
        &["block", "auto", "none", "hidden auto"],
    );
    has_style(
        "",
        "<h1><b id=a>",
        "font-size font-weight display font-family visibility",
        &["32px", "900", "inline", "serif", "visible"],
    );
    has_style(
        ":root{color-scheme:dark} #a{color:light-dark(red,blue);background:canvas}",
        "<p id=a>",
        "color background-color",
        &["rgb(0, 0, 255)", "rgb(18, 18, 18)"],
    );
    has_style(
        "",
        "<svg fill=red><text id=a font-size=11 fill=currentcolor>",
        "font-size fill",
        &["11px", "rgb(0, 0, 0)"],
    );
    has_style(
        "#a{color:oklch(50% 0.1 20)}",
        "<p id=a>",
        "color nonsense",
        &["oklch(0.5 0.1 20)", ""],
    );
}

#[test]
fn spaces_set_a_custom_property_but_the_empty_string_removes_it() {
    start("<p></p>");
    let el = query("p");
    let style = get(el, "style").object().expect("style");
    let write = |v: &str| {
        call(
            style,
            "setProperty",
            &["--x".into(), v.into(), Value::Undefined],
        )
        .expect("set");
    };
    write(" ");
    assert_eq!(get(style, "length"), 1.0.into());
    assert_eq!(get(style, "cssText"), "--x: ;".into());
    set(style, "color", "var(--x, rgb(1,2,3))".into());
    let computed = id(call(
        WINDOW,
        "getComputedStyle",
        &[Value::Object(el), Value::Undefined],
    ));
    assert_eq!(get(computed, "color"), "rgb(0, 0, 0)".into());
    write("");
    assert_eq!(get(computed, "color"), "rgb(1, 2, 3)".into());
    for css in ["--x:;", "--x: ;"] {
        set(style, "cssText", css.into());
        set(style, "zIndex", "5".into());
        write("3");
        assert_eq!(get(style, "cssText"), "--x: 3; z-index: 5;".into());
    }
}

#[test]
fn the_chat_border_keeps_the_zero_width_and_reset_parts() {
    start("<div></div>");
    let style = get(query("div"), "style").object().expect("style");
    for css in [
        "border: none; border-width: 0px",
        "border: 0",
        "border: 0px",
    ] {
        set(style, "cssText", css.into());
        assert_eq!(get(style, "cssText"), "border: 0px;".into());
        assert_eq!(get(style, "border"), "0px".into());
    }
    set(style, "border", "none".into());
    set(style, "borderWidth", "0px".into());
    assert_eq!(get(style, "cssText"), "border: 0px;".into());
    assert_eq!(get(style, "border"), "0px".into());
    set(
        style,
        "cssText",
        "border: none; border-color: red; border-width: 0".into(),
    );
    assert_eq!(get(style, "borderColor"), "red".into());
}

#[test]
fn a_chart_and_a_menu_serialize_their_style_values() {
    start("<div></div>");
    let style = get(query("div"), "style").object().expect("style");
    for (name, given, expected) in [
        ("fill", "url(#x)", r##"url("#x")"##),
        ("backgroundImage", "url(a.png)", r#"url("a.png")"#),
        ("backgroundImage", "url('b.png')", r#"url("b.png")"#),
        ("transform", "translate(0, -200%)", "translate(0px, -200%)"),
        (
            "transform",
            "translate3d(0,0,0)",
            "translate3d(0px, 0px, 0px)",
        ),
        ("transform", "translateX(0)", "translateX(0px)"),
        ("transform", "perspective(0)", "perspective(0px)"),
        ("transform", "rotate(0)", "rotate(0deg)"),
        ("transform", "skew(0)", "skew(0deg)"),
        ("transform", "scale(0)", "scale(0)"),
        (
            "transform",
            "matrix(1,0,0,1,0,0)",
            "matrix(1, 0, 0, 1, 0, 0)",
        ),
        ("translate", "0 -5px", "0px -5px"),
        ("rotate", "0", ""),
    ] {
        set(style, name, given.into());
        assert_eq!(get(style, name), expected.into(), "{name}: {given}");
    }
    set(style, "cssText", "user-select: text".into());
    set(style, "webkitUserSelect", "none".into());
    assert_eq!(get(style, "cssText"), "user-select: none;".into());
    assert_eq!(get(style, "length"), 1.0.into());
    assert_eq!(get(style, "userSelect"), get(style, "webkitUserSelect"));
    assert_eq!(
        call(style, "getPropertyValue", &["-webkit-user-select".into()]),
        Ok("none".into())
    );
}

#[test]
fn a_style_takes_no_value_that_its_property_does_not_have() {
    start("<p style='color: red; height: NaNpx; no-such: 1; --own: NaNpx'></p>");
    let paragraph = query("p");
    let Value::Object(style) = get(paragraph, "style") else {
        panic!("no style")
    };
    assert_eq!(get(style, "cssText"), "color: red; --own: NaNpx;".into());
    for (name, value) in [
        ("translate", "0 NaNpx"),
        ("height", "NaNpx"),
        ("color", "nocolor"),
        ("width", "-5px"),
        ("display", "blok"),
        ("opacity", "x"),
    ] {
        set(style, name, value.into());
        let text = get(style, "cssText");
        assert_eq!(text, "color: red; --own: NaNpx;".into(), "{name}: {value}");
    }
    set(style, "color", "blue".into());
    set(style, "width", "var(--own)".into());
    let text = "color: blue; --own: NaNpx; width: var(--own);";
    assert_eq!(get(style, "cssText"), text.into());
}
#[test]
fn a_length_of_zero_gets_its_unit() {
    start("<p></p>");
    let Value::Object(style) = get(query("p"), "style") else {
        panic!("no style")
    };
    for (name, given, written) in [
        ("margin", "0 auto", "0px auto"),
        ("border", "0", "0px"),
        ("borderTop", "0 solid rgb(0 0 0)", "0px solid rgb(0 0 0)"),
        ("borderRadius", "0 / 0 1px", "0px / 0px 1px"),
        ("clip", "rect(0 0 0 0)", "rect(0px, 0px, 0px, 0px)"),
        ("clip", "rect(0,1px,auto,0)", "rect(0px, 1px, auto, 0px)"),
        (
            "clip",
            "rect(calc(1px + 2px) 0 0 0)",
            "rect(calc(1px + 2px) 0 0 0)",
        ),
        ("width", "calc(0 * 1px)", "calc(0 * 1px)"),
        ("lineHeight", "0", "0"),
    ] {
        set(style, name, given.into());
        assert_eq!(get(style, name), written.into(), "{name}");
    }
}
#[test]
fn repeating_a_shorthand_preserves_its_place_but_removes_an_override() {
    start("<p style='outline:none;opacity:1'></p>");
    let style = get(query("p"), "style").object().expect("style");
    let before = dom(|dom| dom.version);
    set(style, "outline", "none".into());
    assert_eq!(dom(|dom| dom.version), before);
    set(style, "outline", "solid".into());
    assert_eq!(get(style, "cssText"), "outline: solid; opacity: 1;".into());
    set(style, "margin", "1px".into());
    set(style, "marginTop", "3px".into());
    set(style, "margin", "1px".into());
    assert_eq!(get(style, "marginTop"), "1px".into());
}

#[test]
fn the_two_clip_path_names_share_one_declaration() {
    start("<svg><g></g></svg>");
    let style = get(query("g"), "style").object().expect("style");
    set(style, "clipPath", "url(#a)".into());
    let before = dom(|dom| dom.version);
    set(style, "webkitClipPath", "url(#a)".into());
    assert_eq!(dom(|dom| dom.version), before);
    set(style, "WebkitClipPath", "url(#b)".into());
    assert_eq!(get(style, "length"), 1.0.into());
    assert_eq!(call(style, "item", &[0.0.into()]), Ok("clip-path".into()));
    assert_eq!(get(style, "clipPath"), "url(\"#b\")".into());
    assert_eq!(get(style, "webkitClipPath"), get(style, "clipPath"));
}

#[test]
fn a_legacy_wrap_property_keeps_the_attribute_until_the_next_write() {
    start("<p style='word-wrap: normal'></p>");
    let element = query("p");
    let style = get(element, "style").object().expect("style");
    assert_eq!(get(style, "wordWrap"), "normal".into());
    assert_eq!(get(style, "overflowWrap"), "normal".into());
    assert_eq!(get(style, "cssText"), "overflow-wrap: normal;".into());
    set(style, "wordWrap", "normal".into());
    let attr = || call(element, "getAttribute", &["style".into()]);
    assert_eq!(attr(), Ok("word-wrap: normal".into()));
    set(style, "color", "red".into());
    assert_eq!(attr(), Ok("overflow-wrap: normal; color: red;".into()));
    assert_eq!(
        call(style, "removeProperty", &["word-wrap".into()]),
        Ok("normal".into())
    );
    assert_eq!(get(style, "overflowWrap"), "".into());
    set(style, "background", "transparent".into());
    assert_eq!(get(style, "background"), "none".into());
    assert_eq!(
        get(style, "cssText"),
        "color: red; background: none;".into()
    );
}

#[test]
fn scroll_area_axes_serialize_at_the_first_part() {
    start("<div></div>");
    let style = get(query("div"), "style").object().expect("style");
    let check = |writes: &[(&str, &str)], text: &str, read: &str, length: f64| {
        set(style, "cssText", "".into());
        for (key, value) in writes {
            set(style, key, (*value).into());
        }
        assert_eq!(get(style, "cssText"), text.into(), "{writes:?}");
        assert_eq!(get(style, "overflow"), read.into());
        assert_eq!(get(style, "length"), length.into());
    };
    let x = ("overflowX", "scroll");
    let y = ("overflowY", "hidden");
    for writes in [
        vec![("overflow", "scroll hidden")],
        vec![x, y],
        vec![y, x],
        vec![("overflow", "hidden"), x],
    ] {
        check(&writes, "overflow: scroll hidden;", "scroll hidden", 2.0);
    }
    check(
        &[x, ("color", "red"), y],
        "overflow: scroll hidden; color: red;",
        "scroll hidden",
        3.0,
    );
    let before = dom(|dom| dom.version);
    set(style, "overflowX", "scroll".into());
    assert_eq!(dom(|dom| dom.version), before);
    check(&[x], "overflow-x: scroll;", "", 1.0);
    check(
        &[("overflowX", "hidden"), y],
        "overflow: hidden;",
        "hidden",
        2.0,
    );
    check(
        &[
            ("marginTop", "1px"),
            ("marginRight", "1px"),
            ("marginBottom", "1px"),
            ("marginLeft", "1px"),
        ],
        "margin: 1px;",
        "",
        4.0,
    );
    set(
        style,
        "cssText",
        "overflow-y: hidden !important; overflow-x: scroll".into(),
    );
    assert_eq!(
        get(style, "cssText"),
        "overflow-y: hidden !important; overflow-x: scroll;".into()
    );
}

#[test]
fn a_style_knows_the_parts_of_a_shorthand() {
    start("<p style='overflow: hidden; margin: -1px; border: 0; padding: 0 4px'></p>");
    let paragraph = query("p");
    let Value::Object(style) = get(paragraph, "style") else {
        panic!("no style")
    };
    for (name, value) in [
        ("overflowX", "hidden"),
        ("marginLeft", "-1px"),
        ("paddingTop", "0px"),
        ("paddingRight", "4px"),
        ("borderTopWidth", "0px"),
        ("borderTopStyle", "none"),
        ("borderImageSource", "none"),
        ("top", ""),
    ] {
        assert_eq!(get(style, name), value.into(), "{name}");
    }
    assert_eq!(get(style, "length"), Value::Number(27.0));
    assert_eq!(call(style, "item", &[1.0.into()]), Ok("overflow-y".into()));

    let text = |new: &[(&str, &str)]| {
        set(style, "cssText", "margin: 1px 2px".into());
        for (name, value) in new {
            set(style, name, (*value).into());
        }
        (get(style, "cssText"), get(style, "margin"))
    };
    let both = |text: &str, margin: &str| (text.into(), margin.into());
    let longer = both("margin: 4px 2px 1px;", "4px 2px 1px");
    assert_eq!(text(&[("marginTop", "4px")]), longer);
    assert_eq!(get(style, "length"), Value::Number(4.0));
    // An important one is stronger than a later one.
    set(
        style,
        "cssText",
        "margin: 1px !important; margin-top: 2px".into(),
    );
    assert_eq!(get(style, "marginTop"), "1px".into());
    set(
        style,
        "cssText",
        "margin-top: 1px !important; margin: 2px".into(),
    );
    assert_eq!(get(style, "marginTop"), "1px".into());
    assert_eq!(get(style, "margin"), "".into());
    // A script changes it.
    set(style, "cssText", "margin: 1px !important".into());
    set(style, "marginTop", "2px".into());
    assert_eq!(get(style, "marginTop"), "2px".into());
    assert_eq!(
        call(style, "getPropertyPriority", &["margin-left".into()]),
        Ok("important".into())
    );
    // The last one wins.
    let last = both("margin: 3px;", "3px");
    assert_eq!(text(&[("marginTop", "4px"), ("margin", "3px")]), last);
    let less = "margin-right: 2px; margin-bottom: 1px; margin-left: 2px;";
    assert_eq!(text(&[("marginTop", "")]), both(less, ""));
    assert_eq!(text(&[("marginTop", "4px"), ("margin", "")]), both("", ""));
    // Known once `var()` is replaced.
    let _ = text(&[("margin", "var(--a)")]);
    assert_eq!(get(style, "marginTop"), "".into());
}
#[test]
fn a_link_has_a_sheet_once_it_came() {
    start("<link rel=stylesheet href=a.css><p>x");
    let link = query("link");
    let color = || {
        let style = call(
            WINDOW,
            "getComputedStyle",
            &[Value::Object(query("p")), Value::Null],
        );
        let style = style.expect("a style").object().expect("an object");
        call(style, "getPropertyValue", &["color".into()])
    };
    assert_eq!(get(link, "sheet"), Value::Null);
    let error = color().expect_err("a page without its sheet");
    assert!(error.contains("a sheet that has not come"), "{error}");
    let came = |text: Option<&str>| {
        dom(|dom| {
            dom.styles.linked.insert(link, text.map(str::to_owned));
            dom.version += 1;
        });
    };
    came(Some("p{color:red}"));
    assert_ne!(get(link, "sheet"), Value::Null);
    assert_eq!(color(), Ok("rgb(255, 0, 0)".into()));
    came(None);
    assert_eq!(
        (get(link, "sheet"), color()),
        (Value::Null, Ok("rgb(0, 0, 0)".into()))
    );
}

#[test]
fn a_computed_value_without_proof_is_refused() {
    for (css, body, name, why) in [
        (
            "#a{position:fixed;bottom:0}",
            "<p id=a>",
            "top",
            "it depends on the layout",
        ),
        (
            "#a{margin-left:auto}",
            "<p id=a>",
            "margin-left",
            "it depends on the layout",
        ),
        (
            "@container (width > 1px){#a{z-index:1}}",
            "<p id=a>",
            "z-index",
            "@container (width > 1px)",
        ),
        ("@import 'b.css';", "<p id=a>", "z-index", "@import 'b.css'"),
        (
            "@namespace url(http://www.w3.org/2000/svg); #a{z-index:1}",
            "<p id=a>",
            "z-index",
            "@namespace url(http://www.w3.org/2000/svg)",
        ),
        (
            "@keyframes b{to{opacity:0}} #a{animation:b 1s}",
            "<p id=a>",
            "opacity",
            "the animation b",
        ),
        (
            "",
            "<table><td id=a align=center>",
            "text-align",
            "an attribute that sets it",
        ),
    ] {
        let found = styles(css, body, "#a", name).remove(0);
        let error = format!("the Rust DOM has no computed {name} ({why})");
        assert_eq!(found, Err(error), "{css}");
    }
    // A prefix changes only the selectors that use it.
    has_style(
        "@namespace svg url(http://www.w3.org/2000/svg); #a{z-index:1}",
        "<p id=a>",
        "z-index",
        &["1"],
    );
    // A rule that cannot win does not matter, and neither does one for something else.
    has_style(
        "@container (width > 1px){#a{z-index:1}} #a{z-index:2} b{top:0}",
        "<p id=a>",
        "z-index top",
        &["2", "auto"],
    );
}

#[test]
fn a_script_reads_and_changes_the_rules_of_a_sheet() {
    start(
        "<style>p{color:red;top:0} /* x */ @media print{p,b{color:blue}} ..{top:0} @foo{a{top:0}}\
         @keyframes k{from{top:0} to{top:1px}} @layer a,b;</style><p>x",
    );
    let object = |id: u32, name: &str| get(id, name).object().expect("an object");
    let style = query("style");
    let sheet = object(style, "sheet");
    let rules = object(sheet, "cssRules");
    let texts = || -> Vec<String> {
        let count = lists::length(rules).expect("a length");
        let rule = |at| lists::at(rules, at).expect("a rule").object();
        let all = (0..count).map(|at| get(rule(at).expect("an object"), "cssText"));
        all.map(|text| text.text().to_owned()).collect()
    };
    assert_eq!(
        texts(),
        [
            "p { color: red; top: 0px; }",
            "@media print {\n  p, b { color: blue; }\n}",
            "@keyframes k { \n  0% { top: 0px; }\n  100% { top: 1px; }\n}",
            "@layer a, b;",
        ]
    );
    let color = || {
        let given = [Value::Object(query("p")), Value::Null];
        let style = call(WINDOW, "getComputedStyle", &given).expect("a style");
        let style = style.object().expect("an object");
        call(style, "getPropertyValue", &["color".into()]).expect("a color")
    };
    let insert = |text: &str, at: Value| call(sheet, "insertRule", &[text.into(), at]);
    assert_eq!(insert("p{color:lime}", 1.0.into()), Ok(1.0.into()));
    assert_eq!(color(), "rgb(0, 255, 0)".into());
    assert_eq!(insert("b{top:0}", Value::Undefined), Ok(0.0.into()));
    for (text, at, error) in [
        ("b{} i{}", 0.0, "SyntaxError"),
        ("..{}", 0.0, "SyntaxError"),
        ("b", 0.0, "SyntaxError"),
        ("b{}", 9.0, "IndexSizeError"),
        (
            "@import 'a.css';",
            0.0,
            "the Rust DOM has no insertRule of an @import rule",
        ),
    ] {
        let found = insert(text, at.into()).expect_err(text);
        assert!(found.starts_with(error), "{found}");
    }
    // The style of a rule changes the page like that of an element.
    let rule = lists::at(rules, 2).expect("a rule").object().expect("one");
    let own = object(rule, "style");
    assert_eq!(get(own, "parentRule"), Value::Object(rule));
    let given = ["color".into(), "blue".into(), "important".into()];
    call(own, "setProperty", &given).expect("a write");
    assert_eq!(color(), "rgb(0, 0, 255)".into());
    assert_eq!(texts()[2], "p { color: blue !important; }");
    call(sheet, "deleteRule", &[2.0.into()]).expect("a rule less");
    assert_eq!(get(rule, "parentStyleSheet"), Value::Null);
    assert_eq!(color(), "rgb(255, 0, 0)".into());
    // A new text brings a new sheet without what the script changed.
    let text = get(style, "firstChild").object().expect("a text");
    dom(|dom| dom.set_data(text, "p{color:tan}".into())).expect("a new text");
    assert_ne!(object(style, "sheet"), sheet);
    assert_eq!(color(), "rgb(210, 180, 140)".into());
}

/// Frees what nothing needs, while the page holds `page`, and answers which of `asked` are left.
fn left(page: &[u32], asked: &[u32]) -> Vec<u32> {
    let there = dom(|dom| {
        let reached = dom.reach(page);
        dom.part(page);
        dom.end(page);
        // A second look finds everything that it needs.
        assert_eq!(dom.reach(page), reached);
        dom.objects.iter().map(|(id, _)| id).collect::<Vec<_>>()
    });
    crate::free::check().expect("no object ended too early");
    asked
        .iter()
        .copied()
        .filter(|id| there.contains(id))
        .collect()
}
/// `make`s a detached tree of an element, its child and the text in that.
fn detached() -> [u32; 3] {
    let root = id(call(DOCUMENT, "createElement", &["div".into()]));
    set(root, "innerHTML", "<b>text</b>".into());
    let child = id(Ok(get(root, "firstChild")));
    [root, child, id(Ok(get(child, "firstChild")))]
}

#[test]
fn a_node_ends_when_neither_the_document_nor_the_page_has_it() {
    start("<p id=a></p>");
    let shown = query("#a");
    let tree = detached();
    // One node keeps its whole tree, from the top and from the bottom.
    for own in tree {
        assert_eq!(left(&[own], &tree), tree);
    }
    call(shown, "append", &[Value::Object(tree[0])]).expect("a new child");
    assert_eq!(left(&[], &tree), tree);
    call(shown, "removeChild", &[Value::Object(tree[0])]).expect("a child");
    assert!(left(&[shown], &tree).is_empty());
    // The number stays empty. Who asks for it hears so and gets no other object.
    let next = id(call(DOCUMENT, "createElement", &["i".into()]));
    assert!(next > tree[2]);
    assert!(dom(|dom| dom.node(tree[0]).is_err()));
    let error = crate::free::check().expect_err("an object that ended");
    assert_eq!(
        error,
        format!("the Rust DOM freed object {} too early", tree[0])
    );
}

#[test]
fn the_table_of_objects_does_not_grow_with_what_ended() {
    start("<p></p>");
    let kept = detached();
    left(&kept, &[]);
    // The first of these rounds fill the list that has no pages.
    for _ in 0..60 {
        for _ in 0..500 {
            detached();
        }
        assert_eq!(left(&kept, &kept), kept);
        assert!(dom(|dom| dom.objects.pages()) <= 1);
    }
    let new = detached();
    assert!(new[0] > 90_000, "a number is never used again");
    assert_eq!(left(&new, &new), new);
}

#[test]
fn the_last_number_ends_the_run_by_name() {
    start("");
    dom(|dom| dom.objects.leave(1));
    let last = id(call(DOCUMENT, "createElement", &["i".into()]));
    assert_eq!(last, u32::MAX - 1);
    crate::free::check().expect("one number was left");
    let window = dom(|dom| dom.interface(0));
    let _ = call(DOCUMENT, "createElement", &["b".into()]);
    let error = crate::free::check().expect_err("no number is left");
    assert_eq!(error, "the Rust DOM has no more numbers for objects");
    assert_eq!(dom(|dom| dom.interface(0)), window);
}

#[test]
fn a_listener_lives_and_ends_with_its_object() {
    start("");
    let [root, child, _] = detached();
    listen(child, "click", 40, Value::Undefined);
    listen(super::WINDOW, "click", 41, Value::Undefined);
    let held = |page: &[u32]| dom(|dom| dom.reach(page)).held;
    assert_eq!(held(&[root]), [40, 41].into());
    // The function can use the element itself. That is no reason to keep both.
    assert_eq!(held(&[]), [41].into());
}

#[test]
fn what_hangs_on_a_node_keeps_it_and_is_kept_by_it() {
    start("");
    let [root, child, _] = detached();
    call(root, "setAttribute", &["class".into(), "x".into()]).expect("an attribute");
    let mut all = vec![root];
    for name in [
        "childNodes",
        "children",
        "classList",
        "dataset",
        "attributes",
        "style",
    ] {
        all.push(id(Ok(get(root, name))));
    }
    all.push(id(call(root, "getAttributeNode", &["class".into()])));
    for own in all.clone() {
        assert_eq!(left(&[own], &all), all, "{own}");
    }
    let window = [Value::Object(root), Value::Undefined];
    let computed = id(call(super::WINDOW, "getComputedStyle", &window));
    assert_eq!(left(&[computed], &all), all);
    // The page gets the same object again.
    assert_eq!(get(root, "childNodes"), Value::Object(all[1]));
    let found = id(call(root, "querySelectorAll", &["b".into()]));
    assert_eq!(left(&[found], &[child, found]), [child, found]);
    assert_eq!(left(&[root], &[child, found]), [child]);
    assert!(left(&[], &all).is_empty());
}

#[test]
fn a_record_keeps_every_node_that_it_names() {
    start("<p id=a><i></i><b></b><u></u></p>");
    let shown = query("#a");
    let [before, own, after] = ["i", "b", "u"].map(query);
    let observer = new("MutationObserver", &[Value::Held(70)]);
    let watch = |node: u32| {
        let arguments = [Value::Object(node), Value::Held(OPTIONS)];
        call(observer, "observe", &arguments).expect("an observer");
    };
    watch(shown);
    call(shown, "removeChild", &[Value::Object(own)]).expect("a child");
    // It waits for its observer, which the document knows.
    assert_eq!(left(&[], &[observer, own]), [observer, own]);
    let Ok(Value::Objects(records)) = call(observer, "takeRecords", &[]) else {
        panic!("no records")
    };
    crate::observers::notify(false).expect("a quiet document");
    for node in [before, after] {
        call(node, "remove", &[]).expect("a child");
    }
    call(observer, "takeRecords", &[]).expect("records");
    crate::observers::notify(false).expect("a quiet document");
    let nodes = [before, own, after];
    assert_eq!(left(&records, &nodes), nodes);
    assert!(left(&[], &nodes).is_empty());

    // A node keeps its observers. An observer does not keep its nodes.
    call(observer, "disconnect", &[]).expect("an observer");
    let [root, ..] = detached();
    watch(root);
    assert_eq!(left(&[root], &[root, observer]), [root, observer]);
    assert_eq!(left(&[observer], &[root, observer]), [observer]);
    assert!(left(&[], &[observer]).is_empty());
}

#[test]
fn an_event_a_walker_and_a_signal_keep_what_they_hand_out() {
    start("");
    let [root, child, text] = detached();
    let event = new("Event", &["x".into(), Value::Undefined]);
    call(child, "dispatchEvent", &[Value::Object(event)]).expect("an event");
    assert_eq!(left(&[event], &[root, child]), [root, child]);

    let walks = ["createTreeWalker", "createNodeIterator"].map(|name| {
        let filter = Value::Held(50);
        id(call(
            DOCUMENT,
            name,
            &[Value::Object(root), Value::Undefined, filter],
        ))
    });
    for walk in walks {
        assert_eq!(left(&[walk, walks[0], walks[1]], &[text]), [text]);
        assert!(dom(|dom| dom.reach(&[walk])).held.contains(&50));
    }
    // An iterator that the page let go does not hear of a removal.
    assert!(left(&[root], &walks).is_empty());
    call(child, "remove", &[]).expect("a child");
    crate::free::check().expect("no iterator");
    assert!(left(&[], &[root, child, text, event]).is_empty());

    let controller = new("AbortController", &[]);
    let signal = id(Ok(get(controller, "signal")));
    assert_eq!(left(&[controller], &[signal]), [signal]);
    let any = {
        let Ok(Value::Number(any)) = members::find("AbortSignal", "any") else {
            panic!("no any")
        };
        id(members::invoke(
            any as usize,
            NOTHING,
            &[Value::Objects(vec![signal])],
        ))
    };
    assert_eq!(left(&[controller], &[any]), [any]);
    assert_eq!(left(&[any], &[signal, any]), [signal, any]);
    assert!(left(&[], &[controller, signal, any]).is_empty());
}

#[test]
fn the_document_keeps_the_focus_its_tasks_and_its_history() {
    start("<input id=a>");
    let field = query("#a");
    call(field, "focus", &[]).expect("the focus");
    call(field, "remove", &[]).expect("a child");
    assert!(left(&[], &[field]).is_empty());
    let Ok(Value::Number(timeout)) = members::find("AbortSignal", "timeout") else {
        panic!("no timeout")
    };
    let timer = id(members::invoke(timeout as usize, NOTHING, &[5.0.into()]));
    assert_eq!(left(&[], &[timer]), [timer]);
    call(
        super::HISTORY,
        "pushState",
        &[Value::Held(60), "".into(), Value::Undefined],
    )
    .expect("an entry");
    assert!(dom(|dom| dom.reach(&[])).held.contains(&60));
    let maker = id(Ok(get(DOCUMENT, "implementation")));
    assert_eq!(left(&[], &[maker]), [maker]);
    let other = id(call(maker, "createHTMLDocument", &["".into()]));
    let body = id(Ok(get(other, "body")));
    assert_eq!(left(&[body], &[other]), [other]);
    assert!(left(&[], &[other, body]).is_empty());
    let template = id(call(DOCUMENT, "createElement", &["template".into()]));
    let content = id(Ok(get(template, "content")));
    assert_eq!(left(&[template], &[content]), [content]);
}

#[test]
fn the_rules_that_a_script_changed_live_and_end_with_their_sheet() {
    start("<style>@media screen{p{color:red}}</style><p>x");
    let object = |id: u32, name: &str| get(id, name).object().expect("an object");
    let style = query("style");
    let sheet = object(style, "sheet");
    let given = ["b{top:0}".into(), 0.0.into()];
    call(sheet, "insertRule", &given).expect("a rule");
    let rules = object(sheet, "cssRules");
    let rule = |list: u32, at| lists::at(list, at).expect("a rule").object().expect("one");
    let [added, media] = [0, 1].map(|at| rule(rules, at));
    let inner = rule(object(media, "cssRules"), 0);
    let own = object(inner, "style");
    let all = [sheet, added, media, inner, own];
    // The document needs them, though the page has none of them.
    assert_eq!(left(&[], &all), all);
    let given = [Value::Object(style)];
    call(object(style, "parentNode"), "removeChild", &given).expect("the element");
    // A rule leads to its sheet and to all others.
    assert_eq!(left(&[own], &all), all);
    assert!(left(&[], &all).is_empty());
}

#[test]
fn email_validity_is_live_across_mode_changes_and_reset() {
    start("<form><input required type=email multiple value=' a@b , c@d '></form>");
    let input = query("input");
    let state = get(input, "validity").object().expect("validity");
    assert_eq!(get(input, "value"), "a@b,c@d".into());
    assert_eq!(get(state, "valid"), true.into());
    set(input, "multiple", false.into());
    assert_eq!(get(state, "typeMismatch"), true.into());
    set(input, "value", "".into());
    assert_eq!(get(state, "valueMissing"), true.into());
    assert!(!controls::validate_form(query("form")).expect("missing address"));
    set(input, "disabled", true.into());
    assert!(controls::validate_form(query("form")).expect("disabled"));
    call(query("form"), "reset", &[]).expect("reset");
    assert_eq!(get(input, "validity"), Value::Object(state));
}

#[test]
fn slider_rounds_ties_up_and_steps_from_the_current_grid() {
    start("<input type=range min=-.3 max=.32 step=.1>");
    let input = query("input");
    set(input, "value", "-.15".into());
    assert_eq!(get(input, "value"), "-0.1".into());
    call(input, "stepUp", &[Value::Number(2.)]).expect("step");
    assert_eq!(get(input, "valueAsNumber"), Value::Number(0.1));
    set(input, "step", "any".into());
    assert!(call(input, "stepDown", &[Value::Undefined]).is_err());
}

#[test]
fn a_number_steps_from_its_grid_without_the_limits_of_a_slider() {
    // Chrome 159, with the attributes and the value before, and the value after the call.
    for (attributes, value, call_name, count, after) in [
        ("", "3", "stepUp", 1, "4"),
        ("", "", "stepDown", 1, "-1"),
        ("", "150", "stepUp", 2, "152"),
        ("step=.1", "0.2", "stepUp", 1, "0.3"),
        ("min=1 max=5 step=2", "3", "stepUp", 4, "5"),
        ("min=0", "0", "stepDown", 1, "0"),
        ("max=5", "9", "stepUp", 1, "9"),
        ("max=5", "9", "stepDown", 1, "5"),
        ("step=5 value=3", "4", "stepUp", 1, "8"),
        ("step=5", "4", "stepDown", 1, "0"),
        ("step=5", "4", "stepUp", -1, "0"),
        ("step=5", "4", "stepDown", -1, "5"),
        ("step=5", "4", "stepUp", 0, "4"),
        ("step=5", "4", "stepDown", 0, "4"),
        ("step=5", "4", "stepUp", -3, "-10"),
        ("step=5", "4", "stepDown", -3, "15"),
        ("step=5", "4", "stepUp", 2, "10"),
        ("step=5", "4", "stepDown", 2, "-5"),
        ("min=5 max=1", "3", "stepUp", 1, "3"),
        ("max=5", "9", "stepUp", -1, "5"),
        ("", "3", "stepUp", -2, "1"),
    ] {
        start(&format!("<input type=number {attributes}>"));
        let input = query("input");
        set(input, "value", value.into());
        call(input, call_name, &[Value::Number(f64::from(count))]).expect("step");
        assert_eq!(
            get(input, "value"),
            after.into(),
            "{attributes} {value} {call_name}"
        );
    }
    start("<input type=number step=any value=3><input id=text>");
    let refused =
        |name: &str| call(query(name), "stepUp", &[Value::Undefined]).expect_err("no step");
    assert!(refused("input").starts_with("InvalidStateError"));
    assert!(refused("#text").starts_with("InvalidStateError"));
}

#[test]
fn an_empty_file_field_gives_its_form_an_empty_file() {
    start("<form><input name=a value=1><input type=file name=b><input name=b value=2></form>");
    let data = new(
        "FormData",
        &[Value::Object(query("form")), Value::Undefined],
    );
    let file = forms::pair(data, 1).expect("entry").expect("file")[1].clone();
    let id = file.object().expect("an object");
    assert_eq!(dom(|dom| dom.interface(id)), "File");
    assert_eq!(get(id, "type"), "application/octet-stream".into());
    assert_eq!(get(id, "size"), Value::Number(0.0));
    // It is one file, however often a script asks for it, and it stays as long as the list.
    assert_eq!(call(data, "get", &["b".into()]), Ok(file.clone()));
    assert!(dom(|dom| dom.reach(&[data])).objects.contains(&id));
    call(data, "set", &["b".into(), "3".into()]).expect("replace");
    assert_eq!(forms::pair(data, 1), Ok(Some(["b".into(), "3".into()])));
    assert_eq!(forms::pair(data, 2), Ok(None));
}

#[test]
fn form_entries_preserve_order_and_only_the_chosen_button() {
    start(
        "<form><input name=a value=1><button name=b value=send></button><input name=a value=2><input disabled name=x><input type=checkbox name=y></form>",
    );
    let form = query("form");
    let button = query("button");
    let data = new("FormData", &[Value::Object(form), Value::Object(button)]);
    assert_eq!(forms::pair(data, 1), Ok(Some(["b".into(), "send".into()])));
    assert_eq!(forms::pair(data, 3), Ok(None));
    assert_eq!(forms::pair(data, 2), Ok(Some(["a".into(), "2".into()])));
    call(data, "set", &["a".into(), "3".into()]).expect("replace");
    assert_eq!(forms::pair(data, 0), Ok(Some(["a".into(), "3".into()])));
    assert_eq!(forms::pair(data, 2), Ok(None));
    let plain = new("FormData", &[Value::Object(form), Value::Undefined]);
    assert_eq!(call(plain, "has", &["b".into()]), Ok(false.into()));
}

#[test]
fn successful_submission_dispatches_formdata_after_submit() {
    start("<form><button>Send</button></form>");
    let form = query("form");
    listen(form, "submit", 11, Value::Undefined);
    listen(form, "formdata", 12, Value::Undefined);
    call(form, "requestSubmit", &[Value::Undefined]).expect("submit");
    assert!(calls().starts_with("11:submit 12:formdata"));
    listen(form, "submit", PREVENTS, Value::Undefined);
    call(form, "requestSubmit", &[Value::Undefined]).expect("cancel submit");
    assert!(!calls().contains("12:formdata"));
    call(form, "submit", &[]).expect("direct submit");
    assert!(calls().starts_with("12:formdata"));
}

#[test]
fn a_form_cloned_during_formdata_has_its_own_guard() {
    start("<form><input name=field value=one></form>");
    let form = query("form");
    dom(|dom| {
        dom.element_mut(form)
            .expect("form")
            .control
            .constructing_entries = true
    });
    let copy = id(call(form, "cloneNode", &[true.into()]));
    let data = new("FormData", &[Value::Object(copy), Value::Undefined]);
    assert_eq!(call(data, "get", &["field".into()]), Ok("one".into()));
    assert!(forms::dispatch_entries(form, None).is_err());
}

#[test]
fn scroll_offsets_belong_to_one_element_and_are_not_cloned() {
    start("<section></section>");
    let el = query("section");
    assert_eq!(get(el, "scrollTop"), Value::Number(0.0));
    set(el, "scrollTop", Value::Number(33.5));
    set(el, "scrollLeft", Value::Number(-2.5));
    let copy = id(call(el, "cloneNode", &[false.into()]));
    assert_eq!(get(copy, "scrollTop"), Value::Number(0.0));
    assert_eq!(get(el, "scrollTop"), Value::Number(33.5));
    assert_eq!(get(el, "scrollLeft"), Value::Number(-2.5));
    assert_eq!(get(query("html"), "scrollLeft"), Value::Number(0.0));
}

#[test]
fn a_script_changes_the_media_of_a_rule() {
    start("<style media=print></style><style>@media (hover: hover){p{color:red}}</style><p>x");
    let object = |id: u32, name: &str| get(id, name).object().expect("an object");
    let sheet = object(query("style + style"), "sheet");
    let rules = object(sheet, "cssRules");
    let rule = lists::at(rules, 0).expect("a rule").object().expect("one");
    let media = object(rule, "media");
    let change = |name: &str, medium: &str| call(media, name, &[medium.into()]);
    change("appendMedium", "PRINT").expect("a new one");
    change("appendMedium", "print").expect("no change");
    change("appendMedium", "a, b").expect("no change for two");
    assert_eq!(get(media, "mediaText"), "(hover: hover), print".into());
    assert_eq!(lists::at(media, 1), Ok("print".into()));
    change("deleteMedium", "(hover:hover)").expect("one less");
    assert_eq!(lists::length(media), Ok(1));
    let error = change("deleteMedium", "tv").expect_err("no such medium");
    assert!(error.starts_with("NotFoundError"), "{error}");
    set(media, "mediaText", "screen, (hover)".into());
    let text = get(rule, "cssText");
    assert_eq!(
        text,
        "@media screen, (hover) {\n  p { color: red; }\n}".into()
    );
    // The first sheet has the list of its element, and its attribute would stay as it was.
    let whole = object(object(query("style"), "sheet"), "media");
    assert_eq!(get(whole, "mediaText"), "print".into());
    let error = call(whole, "appendMedium", &["tv".into()]).expect_err("not built");
    assert!(error.contains("MediaList of a whole sheet"), "{error}");
}
#[test]
fn nothing_is_selected_until_the_page_selects_it() {
    start("<p>text</p>");
    let selection = id(call(DOCUMENT, "getSelection", &[]));
    assert_eq!(
        call(WINDOW, "getSelection", &[]),
        Ok(Value::Object(selection))
    );
    assert_eq!(get(selection, "rangeCount"), Value::Number(0.0));
    assert_eq!(get(selection, "anchorNode"), Value::Null);
    assert_eq!(get(selection, "type"), "None".into());
    let error = call(selection, "getRangeAt", &[0.0.into()]).expect_err("no range");
    assert!(error.starts_with("IndexSizeError: "), "{error}");
    assert_eq!(
        call(selection, "removeAllRanges", &[]),
        Ok(Value::Undefined)
    );
    let node = Value::Object(query("p"));
    let error = call(selection, "collapse", &[node]).expect_err("not built");
    assert_eq!(error, "the Rust DOM has no Selection.collapse to a node");
}

fn selected() -> (Value, Value, Value, Value) {
    let of = id(call(DOCUMENT, "getSelection", &[]));
    let own = |name| get(of, name);
    (
        own("anchorNode"),
        own("anchorOffset"),
        own("focusOffset"),
        own("rangeCount"),
    )
}
fn put_caret(node: &Value, from: f64, to: f64) -> Answer {
    let of = id(call(DOCUMENT, "getSelection", &[]));
    call(
        of,
        "setBaseAndExtent",
        &[node.clone(), from.into(), node.clone(), to.into()],
    )
}
#[test]
fn a_page_selects_the_contents_of_a_node() {
    start("<!DOCTYPE html><p>one <b>two</b><!--three--></p><i></i>");
    let range = || id(call(DOCUMENT, "createRange", &[]));
    let whole = |range, node| call(range, "selectNodeContents", &[Value::Object(node)]);
    let (selection, copied) = (id(call(DOCUMENT, "getSelection", &[])), range());
    assert_eq!(whole(copied, query("p")), Ok(Value::Undefined));
    assert_eq!(
        get(copied, "commonAncestorContainer"),
        Value::Object(query("p"))
    );
    assert_eq!(call(copied, "toString", &[]), Ok("one two".into()));
    let add = |range| call(selection, "addRange", &[Value::Object(range)]);
    let remove = |range| call(selection, "removeRange", &[Value::Object(range)]);
    // Only a range in the document is selected, and only the first one.
    let loose = range();
    whole(loose, id(call(DOCUMENT, "createElement", &["p".into()]))).expect("a loose node");
    add(loose).expect("ignored");
    assert_eq!(get(selection, "rangeCount"), Value::Number(0.0));
    add(copied).expect("selected");
    whole(loose, query("i")).expect("another node");
    add(loose).expect("ignored");
    let first = call(selection, "getRangeAt", &[0.0.into()]);
    assert_eq!(first, Ok(Value::Object(copied)));
    // A browser gives the text as it is shown, not as it is written.
    let error = call(selection, "toString", &[]).expect_err("not built");
    assert!(
        error.contains("Selection.toString of a selected range"),
        "{error}"
    );
    assert_eq!(get(selection, "type"), "Range".into());
    assert_eq!(left(&[], &[copied, loose]), [copied]);
    let error = call(selection, "deleteFromDocument", &[]).expect_err("not built");
    assert!(
        error.contains("deleteFromDocument of a selected range"),
        "{error}"
    );
    remove(copied).expect("not selected any more");
    assert_eq!(get(selection, "type"), "None".into());
    assert!(remove(copied).is_err_and(|e| e.starts_with("NotFoundError: ")));
    let doctype = get(DOCUMENT, "doctype").object().expect("doctype");
    assert!(whole(copied, doctype).is_err_and(|e| e.starts_with("InvalidNodeTypeError: ")));
}
#[test]
fn an_editor_puts_its_caret_in_one_node() {
    start("<p>😀text</p><i></i>");
    let text = get(query("p"), "firstChild");
    let selection = id(call(DOCUMENT, "getSelection", &[]));
    put_caret(&text, 5.0, 3.0).expect("backwards");
    assert_eq!(
        selected(),
        (text.clone(), 5.0.into(), 3.0.into(), 1.0.into())
    );
    assert_eq!(get(selection, "isCollapsed"), false.into());
    put_caret(&text, 6.0, 6.0).expect("a caret at the end");
    assert_eq!(get(selection, "isCollapsed"), true.into());
    assert_eq!(call(selection, "toString", &[]), Ok("".into()));
    assert!(put_caret(&text, 7.0, 7.0).is_err_and(|e| e.starts_with("IndexSizeError: ")));
    assert_eq!(selected().1, 6.0.into());
    call(selection, "removeAllRanges", &[]).expect("nothing is selected");
    assert_eq!(
        selected(),
        (Value::Null, 0.0.into(), 0.0.into(), 0.0.into())
    );
    let loose = call(DOCUMENT, "createTextNode", &["x".into()]).expect("a text");
    put_caret(&loose, 0.0, 0.0).expect("ignored");
    assert_eq!(selected().0, Value::Null);
}
#[test]
fn the_page_hears_of_a_new_selection_once() {
    start("<p>text</p>");
    let text = get(query("p"), "firstChild");
    let selection = id(call(DOCUMENT, "getSelection", &[]));
    listen(DOCUMENT, "selectionchange", 1, Value::Undefined);
    listen(WINDOW, "selectionchange", 2, Value::Undefined);
    call(selection, "removeAllRanges", &[]).expect("nothing was selected");
    assert_eq!(calls(), "");
    put_caret(&text, 1.0, 1.0).expect("a caret");
    put_caret(&text, 2.0, 2.0).expect("another place");
    assert_eq!(calls(), "queue:0");
    window::run(0).expect("a task");
    assert_eq!(calls(), "1:selectionchange");
    let range = call(selection, "getRangeAt", &[0.0.into()]).expect("a range");
    let range = range.object().expect("a range");
    call(range, "selectNodeContents", std::slice::from_ref(&text)).expect("the range moves");
    call(selection, "removeAllRanges", &[]).expect("nothing is selected");
    assert_eq!(calls(), "queue:1");
}
#[test]
fn a_caret_follows_what_the_page_changes() {
    start("<p>abcdef</p><i></i>");
    let (text, body) = (get(query("p"), "firstChild"), get(DOCUMENT, "body"));
    let of = |value: &Value| value.object().expect("a node");
    let edit = |from: f64, count: f64, new: &str| {
        call(
            of(&text),
            "replaceData",
            &[from.into(), count.into(), new.into()],
        )
        .expect("an edit");
        selected()
    };
    put_caret(&text, 2.0, 4.0).expect("a range");
    let at = |node: &Value, from: f64, to: f64| (node.clone(), from.into(), to.into(), 1.0.into());
    assert_eq!(edit(0.0, 1.0, "xyz"), at(&text, 4.0, 6.0));
    assert_eq!(edit(5.0, 2.0, ""), at(&text, 4.0, 5.0));
    assert_eq!(edit(5.0, 0.0, "!"), at(&text, 4.0, 5.0));
    set(of(&text), "data", "new".into());
    assert_eq!(selected(), at(&text, 0.0, 0.0));
    // A node goes before the caret, the text goes away and then its place.
    put_caret(&body, 1.0, 2.0).expect("around the second child");
    let new = call(DOCUMENT, "createElement", &["b".into()]).expect("element");
    let first = Value::Object(query("p"));
    call(of(&body), "insertBefore", &[new, first]).expect("before");
    assert_eq!(selected(), at(&body, 2.0, 3.0));
    call(query("b"), "remove", &[]).expect("away again");
    assert_eq!(selected(), at(&body, 1.0, 2.0));
    put_caret(&text, 1.0, 1.0).expect("a caret");
    call(query("p"), "remove", &[]).expect("with its text");
    assert_eq!(selected(), at(&body, 0.0, 0.0));
    let last = call(DOCUMENT, "createTextNode", &["split".into()]).expect("a text");
    call(of(&body), "appendChild", std::slice::from_ref(&last)).expect("added");
    put_caret(&last, 4.0, 4.0).expect("a caret");
    let rest = call(of(&last), "splitText", &[2.0.into()]).expect("split");
    assert_eq!(selected(), at(&rest, 2.0, 2.0));
}

#[test]
fn resting_pages_have_no_transition_animation_or_mask() {
    has_style(
        "::view-transition-old(root), ::view-transition-new(*) {animation-name: fade}",
        "<div id=a>",
        "animation-name mask",
        &["none", "none"],
    );
    assert!(styles("#a {mask-image:url(a.svg)}", "<div id=a>", "#a", "mask")[0].is_err());
}

#[test]
fn constructed_sheets_follow_tree_sheets_and_live_with_the_root() {
    start("<style>p{color:red}</style><p>x");
    let sheet = new("CSSStyleSheet", &[]);
    assert_eq!(get(sheet, "ownerNode"), Value::Null);
    let list = get(sheet, "cssRules").object().expect("live rules");
    let replace = |css: &str| call(sheet, "replaceSync", &[css.into()]).expect("replacement");
    replace("@import 'ignored.css'; p{color:blue}");
    assert_eq!(lists::length(list).expect("one rule"), 1);
    let old = lists::at(list, 0).expect("rule").object().expect("object");
    let style = id(call(
        WINDOW,
        "getComputedStyle",
        &[Value::Object(query("p")), Value::Undefined],
    ));
    let color = || get(style, "color");
    assert_eq!(color(), "rgb(255, 0, 0)".into());
    set(DOCUMENT, "adoptedStyleSheets", Value::Objects(vec![sheet]));
    assert_eq!(color(), "rgb(0, 0, 255)".into());
    replace("p{color:green}");
    assert_eq!(get(old, "parentStyleSheet"), Value::Null);
    assert_eq!(color(), "rgb(0, 128, 0)".into());
    set(sheet, "disabled", true.into());
    assert_eq!(color(), "rgb(255, 0, 0)".into());
    assert_eq!(left(&[], &[sheet]), [sheet]);
    set(DOCUMENT, "adoptedStyleSheets", Value::Objects(vec![]));
    assert!(left(&[], &[sheet]).is_empty());
}

#[test]
fn an_element_sheet_cannot_be_adopted_or_replaced() {
    start("<style>p{color:red}</style>");
    let sheet = get(query("style"), "sheet").object().expect("sheet");
    for result in [
        rules::adopt(DOCUMENT, &[Value::Objects(vec![sheet])]),
        call(sheet, "replaceSync", &["".into()]),
    ] {
        assert!(
            result
                .expect_err("a linked sheet")
                .starts_with("NotAllowedError:")
        );
    }
}

#[test]
fn constructed_sheet_options_control_the_cascade() {
    start("<style>p{color:red}</style><p>x");
    let sheet = new("CSSStyleSheet", &[Value::Held(8000)]);
    assert_eq!(get(sheet, "disabled"), true.into());
    let media = get(sheet, "media").object().expect("a media list");
    assert_eq!(get(media, "mediaText"), "print".into());
    call(sheet, "replaceSync", &["p{color:blue}".into()]).expect("replacement");
    set(DOCUMENT, "adoptedStyleSheets", Value::Objects(vec![sheet]));
    set(sheet, "disabled", false.into());
    let style = id(call(
        WINDOW,
        "getComputedStyle",
        &[Value::Object(query("p")), Value::Undefined],
    ));
    assert_eq!(get(style, "color"), "rgb(255, 0, 0)".into());
}

#[test]
fn layout_sizes_are_read_on_demand_after_releasing_the_document() {
    start("<div style='width:50%;box-sizing:border-box'></div>");
    let el = query("div");
    let style = id(call(
        WINDOW,
        "getComputedStyle",
        &[Value::Object(el), Value::Undefined],
    ));
    assert_eq!(calls(), "");
    assert_eq!(get(style, "width"), "50%".into());
    assert_eq!(calls(), "div:width:true");
    MEASURE.set(Some(123.25));
    assert_eq!(
        call(style, "getPropertyValue", &["width".into()]),
        Ok("123.25px".into())
    );
    assert_eq!(calls(), "div:width:true");
    MEASURE.set(None);
    has_style("div{height:23px}", "<div id=a>", "height", &["23px"]);
    assert_eq!(calls(), "");
}

#[test]
fn a_canvas_without_a_size_has_the_size_of_its_picture() {
    // Chrome 159.
    let sizes = "width height";
    has_style("", "<div><canvas id=a>", sizes, &["300px", "150px"]);
    let set = "<div><canvas id=a width=40 height=0>";
    has_style("#a{display:block}", set, sizes, &["40px", "0px"]);
    assert_eq!(calls(), "");
    // With an edge inside of the box, a limit, a ratio or a row around it, the layout decides.
    for css in [
        "#a{box-sizing:border-box;padding:10px}",
        "#a{max-width:100px}",
        "#a{min-height:200px}",
        "#a{aspect-ratio:1}",
        "#a{height:50px}",
        "div{display:flex}",
    ] {
        has_style(css, "<div><canvas id=a>", "width", &["auto"]);
        assert_eq!(calls().split(':').next(), Some("canvas"), "{css}");
    }
    has_style(
        "*{box-sizing:border-box}",
        "<div><canvas id=a>",
        sizes,
        &["300px", "150px"],
    );
    has_style(
        "div{display:none}",
        "<div><canvas id=a>",
        sizes,
        &["auto", "auto"],
    );
    assert_eq!(calls(), "");
}

#[test]
fn a_style_after_the_head_is_no_child_of_the_body() {
    start("");
    let text = "<!doctype html><head></head><style>p{}</style><body><p id=first>x</p></body>";
    let parser = new("DOMParser", &[]);
    let page = id(call(
        parser,
        "parseFromString",
        &[text.into(), "text/html".into()],
    ));
    let find = |selector: &str| id(call(page, "querySelector", &[selector.into()]));
    assert_eq!(get(find("body > :first-child"), "id"), "first".into());
    assert_eq!(get(find("head > style"), "textContent"), "p{}".into());
}

#[test]
fn canvas_defaults_apply_only_to_missing_or_invalid_sizes() {
    start("<canvas height=invalid></canvas>");
    let canvas = query("canvas");
    assert_eq!(get(canvas, "width"), 300.0.into());
    assert_eq!(get(canvas, "height"), 150.0.into());
    for name in ["width", "height"] {
        set(canvas, name, 0.0.into());
        assert_eq!(get(canvas, name), 0.0.into());
    }
}

#[test]
fn a_failed_import_leaves_the_enclosing_sheet_in_the_cascade() {
    let url = "https://static.test/a.css";
    let css = format!("@import\"{url}\";p{{color:red}}");
    assert_eq!(super::sheet::imports(&css), [url]);
    assert!(super::sheet::imports("@import 'https://static.test/a.css' print;").is_empty());
    start(&format!("<style>{css}</style><p>x"));
    let style = call(
        WINDOW,
        "getComputedStyle",
        &[Value::Object(query("p")), Value::Null],
    )
    .expect("style")
    .object()
    .expect("object");
    let read = || call(style, "getPropertyValue", &["color".into()]);
    assert!(read().expect_err("unresolved import").contains(url));
    dom(|dom| {
        dom.styles.failed_imports.insert(url.to_owned());
        dom.version += 1;
    });
    assert_eq!(read(), Ok("rgb(255, 0, 0)".into()));
}

#[test]
fn a_link_added_by_script_applies_only_when_loaded() {
    start("<p>x");
    let link = call(DOCUMENT, "createElement", &["link".into()])
        .expect("link")
        .object()
        .expect("object");
    set(link, "rel", "stylesheet".into());
    set(link, "href", "late.css".into());
    call(query("head"), "appendChild", &[Value::Object(link)]).expect("append");
    let read = || {
        let style = call(
            WINDOW,
            "getComputedStyle",
            &[Value::Object(query("p")), Value::Null],
        )
        .expect("style")
        .object()
        .expect("object");
        call(style, "getPropertyValue", &["row-gap".into()])
    };
    assert_eq!(read(), Ok("normal".into()));
    dom(|dom| {
        dom.styles
            .linked
            .insert(link, Some("p{row-gap:17px}".into()));
        dom.renew_sheet(link);
        dom.version += 1;
    });
    assert_eq!(read(), Ok("17px".into()));
}

#[test]
fn display_needs_a_clock_only_when_a_keyframe_changes_it() {
    let input = "<input id=a>";
    has_style(
        "@keyframes reset{from{display:block}} #a{display:block;animation:reset 10ms}",
        input,
        "display",
        &["block"],
    );
    has_style(
        "@keyframes reset{from{display:block}to{display:none}} #a{display:block;animation:reset 10ms}",
        input,
        "display",
        &["the Rust DOM has no computed display (the animation reset)"],
    );
}

#[test]
fn transition_times_keep_the_order_of_the_tracks() {
    has_style(
        "#a{transition:height .15s,margin 350ms ease -20ms}",
        "<div id=a>",
        "transition-duration transition-delay",
        &["0.15s, 0.35s", "0s, -0.02s"],
    );
}

#[test]
fn an_arrow_acquires_the_popover_as_offset_parent_when_it_opens() {
    start(
        r#"<aside style="display:none;position:absolute"><div style="position:absolute"></div></aside>"#,
    );
    let popup = query("aside");
    let arrow = query("div");
    assert_eq!(get(arrow, "offsetParent"), Value::Null);
    set(
        get(popup, "style").object().expect("style"),
        "display",
        "block".into(),
    );
    assert_eq!(get(arrow, "offsetParent"), Value::Object(popup));
    assert_eq!(get(popup, "offsetParent"), get(DOCUMENT, "body"));
}

#[test]
fn static_ancestors_can_hold_both_absolute_and_fixed_boxes() {
    for position in ["absolute", "fixed"] {
        for (style, holds) in [
            ("translate:10px", true),
            ("rotate:0deg", true),
            ("scale:1", true),
            ("filter:blur(0px)", true),
            ("backdrop-filter:blur(1px)", true),
            ("perspective:20px", true),
            ("content-visibility:auto", true),
            ("transform-style:preserve-3d", true),
            ("container-type:inline-size", false),
            ("contain:paint", true),
            ("contain:layout", true),
            ("contain:content", true),
            ("contain:size", false),
            ("contain:style", false),
            ("contain:inline-size", false),
            ("will-change:opacity", false),
            ("will-change:scroll-position", false),
            ("will-change:contents", false),
            ("will-change:top", false),
            ("will-change:width", false),
            ("will-change:filter", true),
            ("will-change:opacity,transform", true),
            ("will-change:position", position == "absolute"),
            ("opacity:.5", false),
            ("isolation:isolate", false),
            ("clip-path:inset(0)", false),
            ("mix-blend-mode:multiply", false),
        ] {
            start(&format!(
                "<aside style='{style}'><div style='position:{position}'></div></aside>"
            ));
            let child = query("div");
            let expected = if holds {
                Some(query("aside"))
            } else if position == "fixed" {
                None
            } else {
                Some(query("body"))
            };
            assert_eq!(
                dom(|d| d.offset_parent(child)).expect(style),
                expected,
                "{style} {position}"
            );
        }
    }
    start("<aside style='will-change:color'><div style='position:absolute'></div></aside>");
    let child = query("div");
    assert!(
        dom(|d| d.offset_parent(child))
            .expect_err("unmeasured")
            .contains("will-change: color")
    );
}

#[test]
fn editor_transforms_that_need_no_reference_box() {
    let body = "<div id=a></div>";
    for (input, expected) in [
        ("none", "none"),
        ("translate(0)", "matrix(1, 0, 0, 1, 0, 0)"),
        (
            "scale(2,3) translate(4px,-2px)",
            "matrix(2, 0, 0, 3, 8, -6)",
        ),
        ("translate(4px,-2px) scale(2)", "matrix(2, 0, 0, 2, 4, -2)"),
    ] {
        has_style(
            &format!("#a{{transform:{input}}}"),
            body,
            "transform",
            &[expected],
        );
    }
    for input in ["translate(50%)", "rotate(10deg)"] {
        assert!(
            styles(&format!("#a{{transform:{input}}}"), body, "#a", "transform")[0]
                .as_ref()
                .is_err_and(|e| e.contains("computed transform"))
        );
    }
}

#[test]
fn a_range_keeps_its_text_only_while_reachable() {
    start("");
    let range = call(DOCUMENT, "createRange", &[])
        .expect("range")
        .object()
        .expect("id");
    let text = call(DOCUMENT, "createTextNode", &["😀x".into()]).expect("node");
    let id = text.object().expect("text id");
    call(range, "setEnd", &[text.clone(), 3.0.into()]).expect("three UTF-16 units");
    call(range, "setStart", &[text.clone(), 2.0.into()]).expect("after emoji");
    assert_eq!(get(range, "commonAncestorContainer"), text);
    assert!(
        call(range, "setEnd", &[text, 4.0.into()])
            .expect_err("past end")
            .contains("IndexSizeError")
    );
    assert_eq!(left(&[range], &[range, id]), [range, id]);
    assert!(left(&[], &[range, id]).is_empty());
}

#[test]
fn update_client_sees_auto_edges_before_layout() {
    start("<script id=a style='position:absolute;display:block'></script>");
    let element = query("#a");
    assert_eq!(
        dom(|d| d.client_style(element)),
        Ok([
            "block", "absolute", "auto", "auto", "auto", "auto", "auto", "auto"
        ]
        .join("\0"))
    );
}

#[test]
fn a_new_type_of_an_input_moves_its_value() {
    start(r#"<input value="7">"#);
    let input = query("input");
    let value = || get(input, "value").text().to_owned();
    let attribute = || call(input, "getAttribute", &["value".into()]).expect("a value");
    set(input, "value", "own".into());
    // HTML standard: the value goes into the attribute, because a box has none of its own.
    set(input, "type", "checkbox".into());
    assert_eq!((value(), attribute()), ("own".into(), "own".into()));
    set(input, "value", "3".into());
    // And back: the attribute counts again until the page writes a value.
    set(input, "type", "number".into());
    assert_eq!(value(), "3");
    set(input, "defaultValue", "4".into());
    assert_eq!(value(), "4");
    set(input, "value", "5".into());
    set(input, "type", "text".into());
    set(input, "defaultValue", "6".into());
    assert_eq!(value(), "5");
}

#[test]
fn an_image_takes_its_size_as_attributes() {
    start("<img>");
    let image = query("img");
    set(image, "width", Value::Number(20.0));
    set(image, "height", Value::Number(4294967295.0));
    let html = get(image, "outerHTML");
    assert_eq!(html, r#"<img width="20" height="0">"#.into());
}

#[test]
fn a_form_names_a_formdata_attribute_that_nobody_compiled() {
    start(r#"<form onformdata="add()"></form>"#);
    let form = query("form");
    let own = "the Rust DOM has no onformdata attribute";
    assert_eq!(forms::dispatch_entries(form, None).expect_err("a gap"), own);
    set(form, "onformdata", Value::Held(12));
    assert!(forms::dispatch_entries(form, None).is_ok());
}

#[test]
fn a_name_of_the_window_is_found_again_until_an_element_or_its_name_changes() {
    start("<style id=look>a{}</style><p></p>");
    let named = |name: &str| lists::named(WINDOW, name).expect("a name");
    let look = query("style");
    assert_eq!(named("look"), Value::Object(look));
    set(look, "textContent", "b{}".into());
    let text = id(Ok(get(look, "firstChild")));
    set(text, "data", "c{}".into());
    assert_eq!(named("look"), Value::Object(look));
    assert_eq!(named("other"), Value::Undefined);
    call(query("p"), "setAttribute", &["id".into(), "other".into()]).expect("a name");
    assert_eq!(named("other"), Value::Object(query("p")));
    set(look, "id", "new".into());
    assert_eq!(named("look"), Value::Undefined);
    call(look, "remove", &[]).expect("gone");
    assert_eq!(named("new"), Value::Undefined);
}

/// A range with these two ends.
fn range_of(start: (&Value, f64), end: (&Value, f64)) -> u32 {
    let range = id(call(DOCUMENT, "createRange", &[]));
    call(range, "setStart", &[start.0.clone(), start.1.into()]).expect("start");
    call(range, "setEnd", &[end.0.clone(), end.1.into()]).expect("end");
    range
}
#[test]
fn markup_is_read_as_the_element_around_a_range_says() {
    start("<table><tbody></tbody></table><svg></svg><p>a<b></b></p><template></template>");
    let made = |node: Value, text: &str| {
        let range = range_of((&node, 0.0), (&node, 0.0));
        let fragment = id(call(range, "createContextualFragment", &[text.into()]));
        let holder = id(call(DOCUMENT, "createElement", &["div".into()]));
        assert_eq!(get(fragment, "isConnected"), false.into());
        assert_eq!(get(fragment, "ownerDocument"), Value::Object(DOCUMENT));
        call(holder, "append", &[Value::Object(fragment)]).expect("inserted");
        assert!(matches!(get(fragment, "firstChild"), Value::Null));
        html(holder)
    };
    let at = |selector| Value::Object(query(selector));
    let row = "<tr><td>1</td></tr>";
    assert_eq!(made(at("tbody"), row), row);
    assert_eq!(made(at("table"), row), format!("<tbody>{row}</tbody>"));
    assert_eq!(made(at("p"), row), "1");
    // The document, its root and a node without a parent count as the body.
    for node in [Value::Object(DOCUMENT), at("html"), at("body")] {
        assert_eq!(made(node, "<i>x</i><tr>"), "<i>x</i>");
    }
    let loose = call(DOCUMENT, "createTextNode", &["x".into()]).expect("a text");
    assert_eq!(made(loose.clone(), "<td>2"), "2");
    // A text is read as its parent.
    call(query("tbody"), "append", std::slice::from_ref(&loose)).expect("inserted");
    assert_eq!(made(loose, "<tr></tr>"), "<tr></tr>");
    let script = "<script>stop()</script><p></p>";
    assert_eq!(made(at("body"), script), script);
    // Markup inside SVG is SVG, also when it brings its own root.
    let circle = |node: Value, text: &str| {
        let range = range_of((&node, 0.0), (&node, 0.0));
        let fragment = id(call(range, "createContextualFragment", &[text.into()]));
        let circle = id(call(fragment, "querySelector", &["circle".into()]));
        get(circle, "namespaceURI").text().to_owned()
    };
    assert_eq!(circle(at("svg"), "<circle/>"), "http://www.w3.org/2000/svg");
    let icon = "<svg><circle/></svg>";
    assert_eq!(circle(at("body"), icon), "http://www.w3.org/2000/svg");
    assert_eq!(html(query("p")), "a<b></b>");
}
#[test]
fn fragment_context_is_not_an_open_ancestor() {
    let mut results = Vec::new();
    let mut wanted = Vec::new();
    for (tag, input, expected) in [
        ("td", "a<td>x</td>b", "axb"),
        ("th", "a<td>x</td>b", "axb"),
        ("p", "a</p>b", "a<p></p>b"),
        ("li", "a</li>b", "ab"),
        ("div", "a</div>b", "ab"),
        ("p", "a<p>x</p>b", "a<p>x</p>b"),
        ("div", "a<div>x</div>b", "a<div>x</div>b"),
        ("p", "a<div>x</div>b", "a<div>x</div>b"),
        ("li", "a<li>x</li>b", "a<li>x</li>b"),
        ("p", "a<p>x<div>y</div>b", "a<p>x</p><div>y</div>b"),
        ("li", "a<li>x<li>y</li>b", "a<li>x</li><li>y</li>b"),
    ] {
        start(
            "<p>start</p><ul><li>item</li></ul><div>block</div><table><tr><td>x</td><th>y</th></tr></table>",
        );
        let element = query(tag);
        for node in [Value::Object(element), get(element, "firstChild")] {
            let range = range_of((&node, 0.0), (&node, 0.0));
            let fragment = id(call(range, "createContextualFragment", &[input.into()]));
            let holder = id(call(DOCUMENT, "createElement", &["div".into()]));
            call(holder, "append", &[Value::Object(fragment)]).expect("inserted");
            results.push(html(holder));
            wanted.push(expected);
        }
        set(element, "innerHTML", input.into());
        results.push(html(element));
        wanted.push(expected);
    }
    assert_eq!(results, wanted);
}
fn compared(range: u32, how: f64, other: u32) -> Answer {
    call(
        range,
        "compareBoundaryPoints",
        &[how.into(), Value::Object(other)],
    )
}
#[test]
fn a_selection_goes_over_several_nodes_in_both_directions() {
    start("<div><p>one</p><p>two</p></div><i></i>");
    let first = get(query("p"), "firstChild");
    let second = get(query("p + p"), "firstChild");
    let selection = id(call(DOCUMENT, "getSelection", &[]));
    let select = |a: &Value, from: f64, b: &Value, to: f64| {
        let ends = [a.clone(), from.into(), b.clone(), to.into()];
        call(selection, "setBaseAndExtent", &ends)
    };
    let own = |name| get(selection, name);
    for (a, from, b, to) in [(&first, 2.0, &second, 1.0), (&second, 1.0, &first, 2.0)] {
        select(a, from, b, to).expect("both are in the document");
        assert_eq!(
            (own("anchorNode"), own("anchorOffset")),
            (a.clone(), from.into())
        );
        assert_eq!(
            (own("focusNode"), own("focusOffset")),
            (b.clone(), to.into())
        );
        assert_eq!(own("isCollapsed"), false.into());
        let range = id(call(selection, "getRangeAt", &[0.0.into()]));
        assert_eq!(
            get(range, "commonAncestorContainer"),
            Value::Object(query("div"))
        );
        let same = range_of((&first, 2.0), (&second, 1.0));
        assert_eq!(compared(range, 0.0, same), Ok(0.0.into()));
        assert_eq!(compared(range, 2.0, same), Ok(0.0.into()));
        // The text between two nodes is not built and says so.
        assert!(call(range, "toString", &[]).is_err_and(|e| e.contains("across different nodes")));
    }
    // An end outside of the document changes nothing.
    let loose = call(DOCUMENT, "createElement", &["b".into()]).expect("made");
    select(&first, 0.0, &loose, 0.0).expect("no error");
    assert_eq!(own("anchorNode"), second);
}
#[test]
fn ends_of_ranges_are_compared_in_the_order_of_the_tree() {
    start("<div><b>ab</b>cd</div>");
    let (div, b) = (Value::Object(query("div")), Value::Object(query("b")));
    let ab = get(query("b"), "firstChild");
    let point = |node: &Value, at| range_of((node, at), (node, at));
    let order = |a, b| compared(a, 0.0, b).expect("one tree");
    // In the order of the tree: before <b>, inside it, in its text, after it.
    let places = [
        point(&div, 0.0),
        point(&b, 0.0),
        point(&ab, 1.0),
        point(&b, 1.0),
        point(&div, 1.0),
    ];
    for (i, a) in places.iter().enumerate() {
        for (j, b) in places.iter().enumerate() {
            let expected = f64::from(i.cmp(&j) as i8);
            assert_eq!(order(*a, *b), expected.into(), "{i} and {j}");
        }
    }
    let after = id(call(DOCUMENT, "createRange", &[]));
    call(after, "setStartAfter", std::slice::from_ref(&b)).expect("it has a parent");
    assert_eq!(order(after, places[4]), 0.0.into());
    let wide = range_of((&div, 0.0), (&div, 2.0));
    assert_eq!(compared(wide, 1.0, places[2]), Ok(1.0.into()));
    assert_eq!(compared(wide, 3.0, places[2]), Ok((-1.0).into()));
    assert!(compared(wide, 4.0, wide).is_err_and(|e| e.starts_with("NotSupportedError: ")));
    let loose = call(DOCUMENT, "createElement", &["b".into()]).expect("made");
    let other = point(&loose, 0.0);
    assert!(compared(wide, 0.0, other).is_err_and(|e| e.starts_with("WrongDocumentError: ")));
    let alone = call(after, "setStartAfter", &[loose]);
    assert!(alone.is_err_and(|e| e.starts_with("InvalidNodeTypeError: ")));
}
#[test]
fn the_ends_of_a_range_stay_at_their_text_when_it_is_split_and_joined() {
    start("<p>abcdef</p>");
    let p = Value::Object(query("p"));
    let text = get(query("p"), "firstChild");
    let inside = range_of((&text, 1.0), (&text, 5.0));
    let around = range_of((&p, 0.0), (&p, 1.0));
    let rest = call(id(Ok(text.clone())), "splitText", &[3.0.into()]).expect("split");
    let is = |range, start: (&Value, f64), end: (&Value, f64)| {
        let expected = range_of(start, end);
        assert_eq!(compared(range, 0.0, expected), Ok(0.0.into()), "start");
        assert_eq!(compared(range, 2.0, expected), Ok(0.0.into()), "end");
    };
    is(inside, (&text, 1.0), (&rest, 2.0));
    is(around, (&p, 0.0), (&p, 2.0));
    let between = range_of((&p, 1.0), (&p, 1.0));
    call(query("p"), "normalize", &[]).expect("joined");
    is(inside, (&text, 1.0), (&text, 5.0));
    is(between, (&text, 3.0), (&text, 3.0));
    is(around, (&p, 0.0), (&p, 1.0));
}

#[test]
fn a_style_element_is_switched_off_and_on() {
    start("<style>p{color:red}</style><p>x");
    let style = query("style");
    let color = || {
        let own = call(
            0,
            "getComputedStyle",
            &[Value::Object(query("p")), Value::Null],
        );
        get(id(own), "color").text().to_owned()
    };
    assert_eq!(
        (get(style, "disabled"), color()),
        (false.into(), "rgb(255, 0, 0)".into())
    );
    set(style, "disabled", true.into());
    assert_eq!(
        (get(style, "disabled"), color()),
        (true.into(), "rgb(0, 0, 0)".into())
    );
    // It is the state of the sheet, and no attribute.
    let sheet = get(style, "sheet").object().expect("a sheet");
    assert_eq!(get(sheet, "disabled"), true.into());
    assert_eq!(
        call(style, "hasAttribute", &["disabled".into()]),
        Ok(false.into())
    );
    set(sheet, "disabled", false.into());
    assert_eq!(
        (get(style, "disabled"), color()),
        (false.into(), "rgb(255, 0, 0)".into())
    );
    // Without a sheet the page can write what it wants.
    let loose = id(call(DOCUMENT, "createElement", &["style".into()]));
    set(loose, "disabled", true.into());
    assert_eq!(get(loose, "disabled"), false.into());
}

#[test]
fn overflow_axes_use_the_other_axis_after_substitution() {
    has_style(
        "[data-scroll-locked]{overflow:unset!important}",
        "<div id=a data-scroll-locked style=overflow:hidden>",
        "overflow-y overflow-x",
        &["visible", "visible"],
    );
    has_style(
        "#a{--x:hidden;overflow-x:var(--x);overflow-y:clip}",
        "<div id=a>",
        "overflow-y overflow-x",
        &["hidden", "hidden"],
    );
    has_style(
        "#a{overflow:var(--pair,visible scroll)}",
        "<div id=a>",
        "overflow-x overflow-y",
        &["auto", "scroll"],
    );
    has_style(
        "#a{overflow:clip;overflow-y:unset}",
        "<div id=a>",
        "overflow-y overflow-x",
        &["visible", "clip"],
    );
}

#[test]
fn a_style_element_says_that_each_version_of_its_text_loaded() {
    start("<div></div>");
    let style = id(call(DOCUMENT, "createElement", &["style".into()]));
    set(style, "textContent", "p{top:0}".into());
    assert!(!calls().contains("queue"), "outside of the document");
    let queued = || calls().matches("queue:").count();
    call(query("div"), "append", &[Value::Object(style)]).expect("a style");
    assert_eq!(queued(), 1);
    set(style, "textContent", "p{top:1px}".into());
    assert_eq!(queued(), 1);
    set(
        get(style, "firstChild").object().expect("a text"),
        "data",
        "".into(),
    );
    assert_eq!(queued(), 1);
    set(style, "type", "text/x-other".into());
    set(style, "textContent", "p{top:2px}".into());
    assert_eq!(queued(), 0);
}

#[test]
fn a_part_of_a_picture_names_the_svg_around_it() {
    start("<svg id=a><g><foreignObject><svg id=b><path/></svg><p></p></foreignObject></g></svg>");
    let owner = |of: &str| get(query(of), "ownerSVGElement");
    assert_eq!(owner("path"), Value::Object(query("#b")));
    assert_eq!(owner("#b"), Value::Object(query("#a")));
    assert_eq!(owner("g"), Value::Object(query("#a")));
    assert_eq!(owner("#a"), Value::Null);
    call(query("path"), "remove", &[]).expect("a path");
    let alone = id(call(
        DOCUMENT,
        "createElementNS",
        &["http://www.w3.org/2000/svg".into(), "path".into()],
    ));
    assert_eq!(get(alone, "ownerSVGElement"), Value::Null);
}

#[test]
fn a_video_says_once_that_it_was_made_silent() {
    start("<video></video><audio muted></audio>");
    let (video, audio) = (query("video"), query("audio"));
    let queued = || calls().matches("queue:").count();
    assert_eq!(get(video, "muted"), false.into());
    assert_eq!(get(audio, "muted"), true.into());
    set(video, "muted", true.into());
    set(video, "muted", true.into());
    set(audio, "muted", true.into());
    assert_eq!(queued(), 1);
    assert_eq!(get(video, "muted"), true.into());
    // The attribute stays the wish of the markup.
    assert_eq!(get(video, "defaultMuted"), false.into());
    set(audio, "muted", false.into());
    assert_eq!(get(audio, "defaultMuted"), true.into());
    let late = id(call(DOCUMENT, "createElement", &["video".into()]));
    set(late, "defaultMuted", true.into());
    let gap = "the Rust DOM has no HTMLMediaElement.muted after a script set the attribute";
    let error = dom(|dom| dom.is_muted(late)).expect_err("a gap");
    assert!(error.contains(gap));
}

#[test]
fn adjacent_variable_tokens_in_computed_styles() {
    has_style(
        concat!(
            "#a{--s:1px;--t:2px;--pair:var(--s)var(--t);",
            "margin:var(--pair);padding:var(--s)2px;border:var(--s)solid red;",
            "animation:enter var(--d,.15s)var(--e,ease);",
            "transition:opacity var(--d,.15s)var(--e,ease)}"
        ),
        "<div id=a>",
        "margin padding-right border-top-width animation-name transition-duration --pair",
        &["1px 2px", "2px", "1px", "enter", "0.15s", "1px2px"],
    );
}
