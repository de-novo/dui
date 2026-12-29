//! Pages on the DOM in Rust. Only a developer build has it: `DUI_RUST_DOM=1`.
use super::*;
use serde_json::json;

/// Runs `script` as the module of a page.
fn page(script: &str, state: Value) -> Result<Value, String> {
    let root = tempfile::tempdir().expect("built page");
    let html = root.path().join("index.html");
    fs::write(&html, r#"<!doctype html><html><head><script type="module" src="/a.js"></script></head><body><div id="root"></div></body></html>"#).expect("document");
    fs::write(root.path().join("a.js"), script).expect("script");
    fs::write(root.path().join("b.js"), "export default import.meta.url;").expect("script");
    let job = BrowserlessExecutionJob {
        artifact_root: root.path().to_owned(),
        html,
        width: 390,
        height: 844,
        base_url: "https://app.test/one".into(),
        state,
        ..BrowserlessExecutionJob::default()
    };
    let ran = BrowserlessRenderer::new().execute_browserless(&job);
    ran.map(|ran| ran.output).map_err(|error| error.to_string())
}
fn fails(script: &str, name: &str) {
    let error = page(script, json!({})).expect_err(script);
    let found = error.contains(&format!("the Rust DOM has no {name}\n"));
    assert!(found, "{script}: {error}");
}

#[test]
fn a_built_page_runs() {
    let script = r#"
        import address from "./b.js";
        const root = document.getElementById("root");
        const button = document.createElement("button");
        root.appendChild(button);
        root.addEventListener("click", (event) => { button.textContent += ` ${event.type}`; });
        button.textContent = [
            address, sessionStorage.getItem("who"), Date.now(), innerProbe(),
            matchMedia("(max-width: 390px)").matches,
        ].join();
        function innerProbe() {
            button.own = 1;
            return [String(root), "animate" in root, "none" in root, root.none, button.own,
                HTMLElement instanceof Function];
        }
        setTimeout(async () => {
            const { default: other } = await import("/b.js");
            root.setAttribute("data-later", `${other === address} ${Date.now()}`);
        }, 40);
    "#;
    let state = json!({"environment": {"sessionStorage": {"who": "세계 🌍"}}});
    let result = page(script, state).expect("a result");
    let html = result["html"].as_str().expect("markup");
    let start = 1_735_689_600_000_i64;
    let end = start + 40;
    let shown = format!(
        r#"<div id="root" data-later="true {end}"><button>https://app.test/b.js,세계 🌍,{start},[object HTMLDivElement],true,false,,1,true,true</button></div>"#
    );
    assert!(html.contains(&shown), "{html}");
    assert_eq!(result["metrics"]["elementCount"], 5);
    let made = &result["tree"]["children"][1]["children"][0]["children"][0];
    assert_eq!(made["provenance"]["label"], "generated-module", "{made}");
}

#[test]
fn every_way_to_an_api_that_is_not_built_fails_with_its_name() {
    fails("document.body.animate({});", "Element.animate");
    fails("typeof document.body.animate;", "Element.animate");
    fails("document.title = 'x';", "Document.title to write");
    fails("new WebSocket('/');", "WebSocket");
    fails("new XMLHttpRequest();", "new XMLHttpRequest");
    // The page goes on, but its result would be wrong.
    fails("try { localStorage; } catch {}", "Window.localStorage");
    let focus = "description of focus";
    fails(
        "Object.getOwnPropertyDescriptor(HTMLElement.prototype, 'focus');",
        focus,
    );
    fails(
        "Reflect.getOwnPropertyDescriptor(HTMLElement.prototype, 'focus');",
        focus,
    );
    fails(
        "Object.getOwnPropertyDescriptors(Storage.prototype);",
        "description of clear",
    );
    fails("({ ...Storage.prototype });", "Storage.clear");
}

#[test]
fn a_state_that_the_document_cannot_show_is_refused() {
    let state = json!({"environment": {"cookies": {"theme": "dark"}}});
    let error = page("", state).expect_err("cookies");
    assert!(
        error.contains("the Rust DOM has no use of the state's cookies"),
        "{error}"
    );
}

#[test]
fn an_error_of_the_page_ends_the_run() {
    let error = page("null.x;", json!({})).expect_err("an error");
    assert!(error.contains("Cannot read properties of null"), "{error}");
}
