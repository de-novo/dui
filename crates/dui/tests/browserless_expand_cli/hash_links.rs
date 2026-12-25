//! A router that shows only by the links it draws that it keeps its routes behind the `#`.

use crate::expanded::expanded_text_by_id;
use crate::route_fixture::{run_expand_component, write_route_inventory_shell_fixture};
use serde_json::Value;
use std::fs;

const COMPONENT: &str = "src/app/page.component.ts#PageComponent";

/// The address a page with these links runs at in the end, and the evidence for its routing.
fn run_with_links(links: &str) -> (String, Value) {
    let angular_json = r#"{
  "version": 1,
  "projects": {
    "app": {
      "projectType": "application",
      "root": "",
      "architect": {
        "build": {
          "options": {
            "outputPath": { "base": "dist/app", "browser": "client" },
            "index": "src/index.html"
          }
        }
      }
    }
  }
}"#;
    let script = format!(
        r#"
window.addEventListener('popstate', () => {{}});
const host = document.querySelector('app-root');
host.innerHTML = `<nav>{links}</nav><main id="route-view"></main>`;
document.querySelector('#route-view').textContent = location.pathname + location.hash;
"#
    );
    let directory = tempfile::tempdir().expect("tempdir");
    let root = directory.path();
    write_route_inventory_shell_fixture(
        root,
        angular_json,
        Some("dist/app/client/index.html"),
        &script,
        &[("/customers", "src/app/page.component.ts", "PageComponent")],
        "/",
    );
    let (out, report) = (root.join("out.json"), root.join("report.json"));
    let (response, stderr) = run_expand_component(
        &root.join("model/source-model.json"),
        COMPONENT,
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("UTF-8 path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let expanded = fs::read_to_string(&out).expect("expanded");
    let place = expanded_text_by_id(&expanded, COMPONENT, "route-view").expect("the place");
    let report: Value =
        serde_json::from_slice(&fs::read(&report).expect("report")).expect("JSON report");
    (place, report["routing"].clone())
}

#[test]
fn links_behind_the_hash_open_the_route_behind_the_hash() {
    let (place, routing) = run_with_links(
        r##"<a href="#/">Home</a><a href="#/customers">Customers</a><a href="https://example.com/a">Help</a>"##,
    );
    assert_eq!(place, "/#/customers", "{routing}");
    assert_eq!(routing["observedMode"], "hash", "{routing}");
}

/// Such a link in a page whose other links name paths says nothing about the router.
#[test]
fn a_link_to_a_path_keeps_the_route_in_the_path() {
    let (place, routing) =
        run_with_links(r##"<a href="/orders">Orders</a><a href="#/note">Note</a>"##);
    assert_eq!(place, "/customers", "{routing}");
    assert_eq!(routing["observedMode"], "path", "{routing}");
}
