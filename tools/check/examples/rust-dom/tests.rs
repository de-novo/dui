use super::{build, compare, entry, names};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

/// Cargo runs the tests in the package's folder.
fn at_the_root() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    std::env::set_current_dir(root).expect("the repository");
}

/// The npm dependencies of the repository have TypeScript's DOM library.
#[test]
fn the_names_follow_typescript_and_the_browser_list() {
    at_the_root();
    let written = fs::read_to_string(names::FILE).expect("the names");
    let now = names::names().expect("the npm dependencies");
    assert!(
        written == now,
        "run cargo run -p dui-check --example rust-dom -- names"
    );
}

/// Runs `script` as the module of a page. Answers its reports, or what it said when it failed.
fn page(wasm: &Path, script: &str) -> Result<[Value; 2], String> {
    let root = tempfile::tempdir().expect("a folder");
    let html = r#"<!doctype html><html><head><script type="module" src="/a.js"></script></head><body><div id="root"></div></body></html>"#;
    fs::write(root.path().join("index.html"), html).expect("a document");
    fs::write(root.path().join("a.js"), script).expect("a script");
    let other = "export default import.meta.url;";
    fs::write(root.path().join("b.js"), other).expect("a script");
    let out = root.path().join("out");
    let mut node = Command::new("node");
    entry(&mut node, None, wasm, root.path(), "https://app.test/one");
    let run = node
        .args([
            r#"{"who":"세계 🌍"}"#,
            &out.display().to_string(),
            "@1.2.1.1",
        ])
        .output()
        .expect("node");
    if !run.status.success() {
        return Err(String::from_utf8_lossy(&run.stderr).into_owned());
    }
    Ok(["", ".click"].map(|end| {
        let file = format!("{}{end}", out.display());
        serde_json::from_slice(&fs::read(file).expect("a report")).expect("JSON")
    }))
}

/// The entry passes values, listeners and errors between a script and the DOM.
#[test]
fn a_page_runs_on_the_rust_dom() {
    at_the_root();
    let folder = tempfile::tempdir().expect("a folder");
    let wasm = folder.path().join("dom.wasm");
    build(&wasm).expect("the WebAssembly target");
    let shown = r#"
        import address from "./b.js";
        const root = document.getElementById("root");
        import("/b.js").then((b) => setTimeout(() => (root.title_ = b.default === address), 5000));
        const link = document.createElement("a");
        link.setAttribute("href", "/two");
        link.textContent = sessionStorage.getItem("who");
        root.appendChild(link);
        const { port1, port2 } = new MessageChannel();
        port1.onmessage = () => root.setAttribute("class", "ready");
        port2.postMessage(null);
        const state = { list: [1] };
        root.addEventListener("click", (event) => {
          if (event.target !== link || !(link instanceof HTMLAnchorElement)) throw new Error("another target");
          event.preventDefault();
          history.pushState(state, "", "/two");
          state.list = [];
          link.textContent = [history.state.list.length, event.defaultPrevented, link.unknown, root.title_, address].join();
        });"#;
    let [first, second] = page(&wasm, shown).expect("a page");
    let [before, after] =
        [&first, &second].map(|report| &report["tree"]["children"][1]["children"][0]);
    assert_eq!(
        before["attributes"],
        json!({"id": "root", "class": "ready"})
    );
    assert_eq!(before["children"][0]["children"][0]["value"], "세계 🌍");
    assert_eq!(before["children"][0]["provenance"]["generated"]["line"], 5);
    assert_eq!(
        after["children"][0]["children"][0]["value"],
        "1,true,,true,https://app.test/b.js"
    );
    assert_eq!(second["location"]["pathname"], "/two");

    for (script, says) in [
        ("document.forms", "the Rust DOM trial has no Document.forms"),
        (
            "'outerHTML' in document.getElementById('root')",
            "has no Element.outerHTML",
        ),
        ("fetch('/data')", "has no Window.fetch"),
        ("new Event('x')", "has no new Event"),
        (
            "queueMicrotask(() => { throw new Error('later') })",
            "later",
        ),
        (
            "const p = new MessageChannel(); p.port1.onmessage = () => { throw new Error('in a listener') }; p.port2.postMessage(null)",
            "in a listener",
        ),
        (
            // The page goes on without the API, and the run still fails.
            "try { document.forms } catch {}",
            "has no Document.forms",
        ),
        (
            "try { document.body.localName = 'x' } catch {}",
            "Element.localName to write",
        ),
        ("import('package')", "no module package"),
    ] {
        let error = page(&wasm, script).expect_err(script);
        assert!(error.contains(says), "{script}: {error}");
    }
}

#[test]
fn each_difference_is_named_once() {
    let a = json!({"a": [{"kind": "element", "id": 1}, {"kind": "text", "value": " "}, {"kind": "element", "id": 2}], "b": 1});
    let b =
        json!({"a": [{"kind": "element", "id": 1}, {"kind": "element", "id": 3}], "b": 1, "c": 2});
    let mut out = Vec::new();
    compare::differences(&a, &b, "", &mut out);
    assert_eq!(
        out,
        [
            "/a: jsdom has 3 | trial has 2",
            "/a/1: only jsdom has \" \"",
            "/a/2/id: jsdom 2 | trial 3",
            "/c: jsdom null | trial 2",
        ]
    );
}
