//! A page whose scripts never took over what its server sent, beside something that never came.
use super::{File, Server, Value, execute, json};

const BODY: &str = "<main><h1>Orders</h1><button>Add</button></main>";
/// Each connection is greeted, and each greeting is answered with a new connection.
const NEVER_READY: &str = r#"const connect = () => {
  const stream = new EventSource("/events");
  stream.onmessage = () => { stream.close(); connect(); };
};
connect();"#;

fn awaited(script: &str, files: &[File<'_>]) -> Value {
    let page = format!("<!doctype html>{BODY}<script type=\"module\" src=\"/main.js\"></script>");
    let mut all = vec![("/main.js", "text/javascript", script)];
    all.extend(files);
    let server = Server::new(&page, &all);
    server.greet(&["connected"]);
    let (report, _) = execute(&server, None);
    let mut awaited = report["served"]["awaited"].clone();
    for (_, url) in awaited.as_object_mut().into_iter().flatten() {
        let path = url.as_str().expect("url").rsplit('/').next().expect("path");
        *url = json!(path);
    }
    awaited
}

#[test]
fn a_page_that_still_waits_for_its_server_did_not_start() {
    assert_eq!(awaited(NEVER_READY, &[]), json!({"connection": "events"}));
}

/// The page cannot be told apart from a static one with a broken script beside it.
#[test]
fn a_page_with_a_failed_script_names_it() {
    let broken = "throw new Error('no data');";
    assert_eq!(awaited(broken, &[]), json!({"script": "main.js"}));
}

/// A static site is like a page that did not start, but it waits for nothing.
#[test]
fn a_static_page_is_whole_also_with_a_connection_for_updates() {
    for script in ["", "new EventSource('/events').onmessage = () => {};"] {
        assert_eq!(awaited(script, &[]), Value::Null, "{script}");
    }
}

/// What each framework leaves on the elements that it took over, under whatever name.
#[test]
fn a_page_with_a_taken_over_element_started() {
    for takes in [
        "document.querySelector('button').__owner = {};",
        "Object.defineProperty(document.querySelector('h1'), 'hidden owner', { value: 1 });",
        "document.querySelector('button').addEventListener('click', () => {});",
        "document.querySelector('main').append(document.createElement('p'));",
    ] {
        let script = format!("{takes}\n{NEVER_READY}");
        assert_eq!(awaited(&script, &[]), Value::Null, "{takes}");
    }
}

/// A tool of the developer is put beside the page.
#[test]
fn an_element_beside_the_page_does_not_start_it() {
    let tool = "document.body.append(document.createElement('dev-tools'));";
    let script = format!("{tool}\n{NEVER_READY}");
    assert_eq!(awaited(&script, &[]), json!({"connection": "events"}));
}
