//! Documents served below a prefix or a mounted directory.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{
    expanded_root, expanded_text_by_id, find_element_by_tag, report_json, style_entries,
    style_length_px,
};
use crate::fixture::{
    run_expand, run_static_expand, run_static_expand_component, write_fixture,
    write_static_fixture, write_static_heading_fixture,
};
use serde_json::Value;
use std::fs;

#[test]
fn asset_prefix_preserves_route_and_loads_one_graph_stylesheet_and_image() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><title>App</title><link rel="stylesheet" href="/site/v1/assets/page.css"><script type="module" src="/site/v1/assets/index.js"></script></head><body><div id="app"></div></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        r#"
import { label } from './chunk.js';
import { suffix } from '/site/v1/assets/absolute.js';
const { marker } = await import(new URL('./lazy.js', import.meta.url));
const view = document.createElement('main');
view.id = 'mounted';
view.textContent = label + suffix + marker + location.pathname + ' ' + new URL(import.meta.url).pathname;
const picture = document.createElement('img');
picture.src = new URL('./pic.gif', import.meta.url).href;
document.getElementById('app').append(view, picture);
"#,
        &[],
    );
    let assets = root.join("doc-app/dist/assets");
    for (name, contents) in [
        ("chunk.js", "export const label = 'hello';"),
        ("absolute.js", "export const suffix = ' world';"),
        ("lazy.js", "export const marker = '!';"),
        ("page.css", "#mounted { margin-top: 23px; }"),
    ] {
        fs::write(assets.join(name), contents).expect("asset");
    }
    fs::write(
        assets.join("pic.gif"),
        b"GIF89a\x03\x00\x02\x00\x00\x00\x00;",
    )
    .expect("image");
    let out = root.join("output.json");
    let component = "index.html#document";
    let flags = ["--execute-asset-prefix", "/site/v1/"];
    let (response, stderr) = run_document_app_expand(root, component, &out, &flags);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let body = fs::read_to_string(&out).expect("output");
    assert_eq!(
        expanded_text_by_id(&body, component, "mounted").as_deref(),
        Some("hello world!/ /site/v1/assets/index.js")
    );
    let tree = expanded_root(&out, component);
    let target = find_element_by_tag(&tree, "main").expect("main");
    assert_eq!(
        style_entries(target, "marginTop")
            .into_iter()
            .find_map(style_length_px),
        Some(23.0)
    );
    let image = find_element_by_tag(&tree, "img").expect("img");
    assert_eq!(
        image["props"]["data-dui-image-path"]["value"],
        "/assets/pic.gif"
    );
    assert!(
        image["props"]["assetSrc"]["value"]
            .as_str()
            .is_some_and(|name| name.ends_with(".gif"))
    );
    // A successful cache entry cannot authorize the same page without its binding.
    for args in [&[][..], &["--execute-asset-prefix", "/site/v10/"]] {
        let (other, _) = run_document_app_expand(root, component, &out, args);
        assert_eq!(other["execution"]["status"], "execution-failed", "{other}");
    }
    fs::create_dir_all(root.join("doc-app/dist/site/v1")).expect("second tree");
    let (conflict, _) = run_document_app_expand(root, component, &out, &flags);
    assert!(
        conflict["execution"]["reason"]
            .as_str()
            .is_some_and(|s| s.contains("ambiguous")),
        "{conflict}"
    );
}

#[test]
fn asset_prefix_rejects_external_and_unbound_entries_and_ambiguous_arguments() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let source = r#"<!doctype html><html><head><title>App</title></head><body><div id="app"></div></body></html>"#;
    write_document_app_fixture(
        root,
        source,
        source,
        "document.getElementById('app').appendChild(document.createElement('main'));",
        &[],
    );
    let out = root.join("output.json");
    for src in [
        "https://other.invalid/site/v1/assets/index.js",
        "//other.invalid/site/v1/assets/index.js",
        "/site/v11/assets/index.js",
        "/assets/index.js",
        "/site/v1/../assets/index.js",
        "/site/v1/assets%2findex.js",
    ] {
        let html = source.replace(
            "</head>",
            &format!(r#"<script type="module" src="{src}"></script></head>"#),
        );
        fs::write(root.join("doc-app/dist/index.html"), html).expect("page");
        let (response, _) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execute-asset-prefix", "/site/v1/"],
        );
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{src} {response}"
        );
        assert!(
            response["execution"]["reason"]
                .as_str()
                .is_some_and(|s| s.contains("asset prefix")),
            "{src} {response}"
        );
    }
    for prefix in [
        "", "/", "/./", "/a/../", "//site/", "/%2f/", "/a//b/", "/a/?q", "v1", "/v1",
    ] {
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &out,
            &["--execute-asset-prefix", prefix],
        );
        assert!(
            stderr.contains("--execute-asset-prefix")
                || response.to_string().contains("--execute-asset-prefix"),
            "{prefix} {response} {stderr}"
        );
    }
}

#[test]
fn asset_prefix_classic_scripts_require_the_same_public_directory() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_static_fixture(
        root,
        "document.getElementById('tab').textContent = 'Bound script';",
        r#"<script src="/docs/v2/site.js"></script>"#,
    );
    let out = root.join("static.json");
    let (result, stderr) = run_static_expand(
        root,
        &out,
        &["--execute", "--execute-asset-prefix", "/docs/v2/"],
    );
    assert_eq!(
        result["execution"]["status"], "executed",
        "{stderr} {result}"
    );
    assert!(
        fs::read_to_string(&out)
            .expect("output")
            .contains("Bound script")
    );
    let (other, _) = run_static_expand(
        root,
        &out,
        &["--execute", "--execute-asset-prefix", "/docs/v20/"],
    );
    assert_eq!(other["execution"]["status"], "execution-failed");
    assert!(
        other["execution"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("outside the declared asset prefix")),
        "{other}"
    );
}

#[test]
fn literal_document_path_requires_unchanged_content_and_listener_only_routing() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let project = root.join("static-project");
    let report = root.join("report.json");
    let out = root.join("out.json");
    let url = "https://dui.local/examples.html";
    let listener = "window.addEventListener('hashchange', () => {});";
    let scripts = r#"<script type="application/json">{"boot":true}</script><script type="module" src="/site.js"></script>"#;
    write_static_fixture(root, listener, scripts);
    let run = |component: &str, address: &str| {
        let (response, stderr) = run_static_expand_component(
            root,
            component,
            &out,
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                "--execute-base-url",
                address,
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(response["status"], "ok", "{stderr} {response}");
        let details: Value =
            serde_json::from_slice(&fs::read(&report).expect("report")).expect("details");
        (response, details)
    };
    let component = "examples.html#document";
    let (ok, details) = run(component, url);
    assert_eq!(ok["execution"]["status"], "executed", "{ok}");
    assert_eq!(details["routing"]["retainedDocumentPath"], true);
    assert_eq!(details["routing"]["observedMode"], "path");
    assert_eq!(details["routing"]["hashchangeListeners"], 1);
    assert_eq!(details["settledUrl"], url);
    for change in [
        "location.hash = '/login';",
        "history.replaceState({}, '', '/login');",
        "document.querySelector('h1').textContent = 'Other';",
        "document.querySelector('main').replaceWith(document.querySelector('main').cloneNode(true));",
        "document.querySelector('button').textContent = 'Other';",
        "document.querySelector('main').hidden = true;",
    ] {
        fs::write(project.join("site.js"), format!("{listener}\n{change}")).expect("script");
        let (result, details) = run(component, url);
        assert_ne!(
            details["routing"]["retainedDocumentPath"], true,
            "{change} {details}"
        );
        assert_eq!(
            result["execution"]["status"], "execution-failed",
            "{change} {result}"
        );
    }
    fs::write(project.join("site.js"), listener).expect("module");
    let page = project.join("examples.html");
    let original = fs::read_to_string(&page).expect("page");
    fs::write(page, format!("{original}<!-- drift -->")).expect("drift");
    let (stale, details) = run(component, url);
    assert_eq!(stale["execution"]["status"], "execution-failed");
    assert_eq!(details["routing"]["observedMode"], "hash");
    let (_, index) = run("index.html#document", "https://dui.local/");
    assert_ne!(index["routing"]["retainedDocumentPath"], true);
}

#[test]
fn mounted_body_compares_each_visibility_flag_before_and_after_scripts() {
    for (flags, change, retained) in [
        ("hidden", "p.hidden = false; p.inert = true", false),
        ("hidden inert", "p.inert = false", false),
        ("inert", "p.hidden = true", false),
        ("inert", "p.setAttribute('aria-hidden', 'true')", false),
        ("hidden", "p.setAttribute('aria-hidden', 'TRUE')", false),
        ("aria-hidden=true", "p.inert = true", false),
        ("hidden=until-found", "void 0", true),
        ("hidden=until-found", "p.hidden = 'UnTiL-FoUnD'", true),
        ("hidden=until-found", "p.hidden = true", false),
        ("hidden=until-found", "p.hidden = false", false),
        ("hidden=until-found", "p.inert = true", false),
        (
            "hidden=until-found inert aria-hidden=true",
            "p.hidden = 'until-found'; p.setAttribute('aria-hidden', 'TRUE')",
            true,
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let project = root.join("static-project");
        let report = root.join("route.json");
        let script = format!("const p = document.querySelector('p'); {change}");
        write_static_fixture(
            root,
            &script,
            &format!(r#"<p {flags}>Keep</p><script src="./site.js"></script>"#),
        );
        let (result, _) = run_static_expand_component(
            root,
            "index.html#document",
            &root.join("out.json"),
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                "--execute-site-prefix",
                "/site/v2/",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        let details = report_json(&report);
        assert_eq!(
            details["routing"]["documentBinding"]["retainedBody"], retained,
            "{flags} {change}"
        );
        assert_eq!(
            result["execution"]["status"] == "executed",
            retained,
            "{flags} {change}"
        );
    }
}

#[test]
fn static_directory_mount_binds_relative_and_absolute_scripts_before_classification() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let project = root.join("static-project");
    let report = root.join("route.json");
    let out = root.join("out.json");
    write_static_fixture(
        root,
        "window.first = true;",
        r#"<script src="./site.js"></script><script src="/site/v2/next.js"></script>"#,
    );
    let second = project.join("next.js");
    fs::write(&second, "if (!window.first) throw Error('order'); document.querySelector('button').setAttribute('aria-selected', 'true');").expect("script");
    let run = |flag: &str| {
        run_static_expand_component(
            root,
            "index.html#document",
            &out,
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                flag,
                "/site/v2/",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        )
        .0
    };
    let ok = run("--execute-site-prefix");
    assert_eq!(ok["execution"]["status"], "executed", "{ok}");
    let details: Value = serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
    assert_eq!(details["routing"]["retainedMappedRoute"], "/");
    assert_eq!(details["routing"]["documentBinding"]["retainedBody"], true);
    assert_eq!(details["settledUrl"], "https://dui.local/site/v2/");
    assert_eq!(
        run("--execute-asset-prefix")["execution"]["status"],
        "execution-failed"
    );
    for change in [
        "document.querySelector('button').textContent='Changed';",
        "document.body.replaceWith(document.body.cloneNode(true));",
        "document.querySelector('button').hidden=true;",
        "document.querySelector('main').setAttribute('aria-hidden','true');",
        "document.querySelector('main').prepend(document.querySelector('button'));",
        "history.replaceState({}, '', '/site/v2/other');",
        "location.hash='/other';",
    ] {
        fs::write(&second, change).expect("changed script");
        let result = run("--execute-site-prefix");
        assert_eq!(
            result["execution"]["status"], "execution-failed",
            "{change} {result}"
        );
    }
    fs::write(&second, "window.ready=true;").expect("script");
    let page = project.join("index.html");
    let markup = fs::read_to_string(&page).expect("html");
    fs::write(&page, format!("{markup}<!-- drift -->")).expect("drift");
    assert_eq!(
        run("--execute-site-prefix")["execution"]["status"],
        "execution-failed"
    );
}

#[test]
fn selected_document_cannot_borrow_a_later_mount() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    write_fixture(
        root,
        r#"
setTimeout(() => {
  const host = document.body.appendChild(document.createElement('main'));
  host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
  host.textContent = 'Later';
}, 900);"#,
    );
    let out = root.join("expanded.json");
    let (early, stderr) = run_expand(root, &out, &["--execute", "--execute-time-ms", "500"]);
    assert!(
        early.to_string().contains("execution-mount-unproven"),
        "{early} {stderr}"
    );
    let (late, stderr) = run_expand(root, &out, &["--execute", "--execute-time-ms", "900"]);
    assert_eq!(late["execution"]["status"], "executed", "{late} {stderr}");
}

#[test]
fn selected_document_binds_hydration_and_requests_before_later_navigation() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    let project = root.join("static-project");
    write_static_fixture(
        root,
        r#"
window.addEventListener('hashchange', () => {});
localStorage.getItem('theme');
fetch('/site/v2/first.json');
setTimeout(() => {
  document.querySelector('main').replaceWith(document.querySelector('main').cloneNode(true));
  history.replaceState({}, '', '/site/v2/other.html');
  window.onpopstate = () => {};
  localStorage.getItem('theme');
  fetch('/site/v2/late.json');
  fetch('/unavailable');
}, 900);
"#,
        r#"<script type="application/json">{"boot":true}</script><script type="module" src="/site/v2/site.js"></script>"#,
    );
    for name in ["first.json", "late.json"] {
        fs::write(project.join(name), "{}").expect("data");
    }
    let report = root.join("route.json");
    let run = |time: &str| {
        run_static_expand_component(
            root,
            "examples.html#document",
            &root.join("out.json"),
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                "--execute-site-prefix",
                "/site/v2/",
                "--execute-time-ms",
                time,
                "--execution-report",
                report.to_str().expect("report"),
            ],
        )
        .0
    };
    let early = run("500");
    assert_eq!(early["execution"]["status"], "executed", "{early}");
    let d = report_json(&report);
    assert_eq!(d["routing"]["retainedMappedRoute"], "/examples.html");
    assert_eq!(d["routing"]["pathHistoryCalls"], 0);
    assert_eq!(d["routing"]["popstateListeners"], 0);
    assert_eq!(d["routing"]["documentBinding"]["retainedMain"], true);
    assert_eq!(d["storageReads"][0]["count"], 1);
    assert!(d["network"]["answered"].to_string().contains("first.json"));
    assert!(!d["network"].to_string().contains("late.json"));
    assert_eq!(d["network"]["pending"], serde_json::json!([]));
    let late = run("900");
    assert_eq!(late["execution"]["status"], "execution-failed", "{late}");
    let d = report_json(&report);
    assert_eq!(d["routing"]["pathHistoryCalls"], 1);
    assert_eq!(d["routing"]["documentBinding"]["retainedMain"], false);
    assert!(d["network"]["answered"].to_string().contains("late.json"));
    assert_eq!(d["storageReads"][0]["count"], 2);
    // Keep the URL and text identical. Restoring the original element
    // after settle cannot retroactively prove a clone at the earlier time.
    fs::write(
        project.join("site.js"),
        r#"
window.addEventListener('hashchange', () => {});
const original = document.querySelector('main');
const copy = original.cloneNode(true);
original.replaceWith(copy);
setTimeout(() => copy.replaceWith(original), 900);
"#,
    )
    .expect("module");
    let cloned = run("500");
    assert_eq!(
        cloned["execution"]["status"], "execution-failed",
        "{cloned}"
    );
    assert_eq!(
        report_json(&report)["routing"]["documentBinding"]["retainedMain"],
        false
    );
    let restored = run("900");
    assert_eq!(restored["execution"]["status"], "executed", "{restored}");
    assert_eq!(
        report_json(&report)["routing"]["documentBinding"]["retainedMain"],
        true
    );
}

#[test]
fn selected_document_keeps_article_headings_bound_to_their_original_owners() {
    let dir = tempfile::tempdir().expect("fixture");
    let root = dir.path();
    let project = root.join("static-project");
    let markup = r#"<script type="application/json">{"boot":true}</script><script type="module" src="/site/v2/site.js"></script>"#;
    let cards = "<h1>Directory</h1><article><h1>Person</h1><p>Role</p></article><article><h1>Person</h1><p>Role</p></article>";
    let report = root.join("route.json");
    let run = |html: &str, script: &str| {
        write_static_heading_fixture(
            root,
            &format!(
                "window.addEventListener('hashchange', () => {{}}); const main=document.querySelector('main'); const cards=main.querySelectorAll('article'); {script}"
            ),
            markup,
            html,
        );
        run_static_expand_component(
            root,
            "examples.html#document",
            &root.join("out.json"),
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                "--execute-site-prefix",
                "/site/v2/",
                "--execute-time-ms",
                "500",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        )
        .0
    };
    let ok = run(cards, "");
    assert_eq!(ok["execution"]["status"], "executed", "{ok}");
    assert_eq!(
        report_json(&report)["routing"]["documentBinding"]["retainedHeading"],
        true
    );
    for script in [
        "cards[0].querySelector('h1').replaceWith(cards[0].querySelector('h1').cloneNode(true));",
        "cards[1].before(cards[0].cloneNode(true)); cards[0].remove();",
        "cards[0].before(cards[1]);",
        "const other=document.createElement('article'); cards[0].replaceWith(other); other.append(...cards[0].childNodes);",
        "cards[1].setAttribute('aria-hidden','TRUE');",
        "main.append(cards[0].querySelector('h1'));",
    ] {
        let rejected = run(cards, script);
        assert_eq!(
            rejected["execution"]["status"], "execution-failed",
            "{script} {rejected}"
        );
    }
    for ambiguous in [
        "<h1>Heading</h1><h1>Peer</h1>",
        "<article><h1>Card</h1></article><article><h1>Card</h1></article>",
    ] {
        let rejected = run(ambiguous, "");
        assert_eq!(
            rejected["execution"]["status"], "execution-failed",
            "{ambiguous} {rejected}"
        );
    }
}

#[test]
fn public_document_prefix_binds_only_the_mapped_page_and_keeps_failed_hydration_blocked() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let project = root.join("static-project");
    let report = root.join("route.json");
    let out = root.join("out.json");
    let listener = "window.addEventListener('hashchange', () => {});";
    write_static_fixture(
        root,
        listener,
        r#"<script type="application/json">{"boot":true}</script><script type="module" src="/site/v2/site.js"></script>"#,
    );
    let run = |component: &str, flag: &str| {
        run_static_expand_component(
            root,
            component,
            &out,
            &[
                "--execute",
                "--execute-root",
                project.to_str().expect("root"),
                flag,
                "/site/v2/",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        )
        .0
    };
    let page = "examples.html#document";
    let ok = run(page, "--execute-site-prefix");
    assert_eq!(ok["execution"]["status"], "executed", "{ok}");
    let details: Value =
        serde_json::from_slice(&fs::read(&report).expect("report")).expect("details");
    assert_eq!(details["input"]["sitePrefix"], "/site/v2/");
    assert_eq!(details["routing"]["retainedMappedRoute"], "/examples.html");
    assert_eq!(
        details["settledUrl"],
        "https://dui.local/site/v2/examples.html"
    );
    assert_eq!(
        run("index.html#document", "--execute-site-prefix")["execution"]["status"],
        "execution-failed"
    );
    for js in [
        "document.querySelector('main').innerHTML='<h1>Not found</h1>';",
        "location.hash='/other';",
        "history.replaceState({}, '', '/site/v2/other.html');",
    ] {
        fs::write(project.join("site.js"), format!("{listener}\n{js}")).expect("module");
        let denied = run(page, "--execute-site-prefix");
        assert_eq!(
            denied["execution"]["status"], "execution-failed",
            "{denied}"
        );
    }
    fs::write(project.join("site.js"), listener).expect("module");
    fs::write(project.join("examples.html"),"<!doctype html><html><body><main><h1>Other</h1><p>Changed</p></main><script>void 0</script><script type=module src='/site/v2/site.js'></script></body></html>").expect("replacement");
    assert_eq!(
        run(page, "--execute-site-prefix")["execution"]["status"],
        "execution-failed"
    );
}
