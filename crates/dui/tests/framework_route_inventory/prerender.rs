//! Prerendered documents of a build.

use super::{map_project, successful_model};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn prerender_project(server_pages: &str, full_client: &str) -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("fixture");
    let project = root.path();
    let server = project.join(".svelte-kit/output/server");
    let client = project.join(".svelte-kit/generated/build/client/nodes");
    fs::create_dir_all(&server).expect("server");
    fs::create_dir_all(&client).expect("client");
    fs::write(
        project.join("package.json"),
        r#"{"devDependencies":{"@sveltejs/kit":"3"}}"#,
    )
    .expect("package");
    for (i, source) in [
        "src/routes/+layout.svelte",
        "src/routes/(public)/+page.svelte",
        "src/routes/(public)/info/+page.svelte",
        "src/routes/live/+page.svelte",
    ]
    .iter()
    .enumerate()
    {
        let path = project.join(source);
        fs::create_dir_all(path.parent().expect("parent")).expect("page dir");
        fs::write(path, "<main>page</main>").expect("source");
        fs::write(
            client.join(format!("{i}.js")),
            format!(r#"export {{default as component}} from "../../../../../{source}";"#),
        )
        .expect("client module");
    }
    fs::write(
        server.join("manifest.js"),
        format!(
            r#"
export const manifest = {{
 client: {{start:'boot.js',app:'bundle.js'}},
 routes:[{server_pages}],
 prerendered_routes: new Set(['/','/info','/api','/ambiguous','/users/42','/live'])
}};"#
        ),
    )
    .expect("serving manifest");
    fs::write(
        server.join("manifest-full.js"),
        r#"
export const manifest = {
 client: {start:'boot.js',app:'CLIENT'},
 routes:[
  { id:'/(public)', page:{leaf:1,layouts:[0]} },
  { id:'/(public)/info', page:{leaf:2,layouts:[0]} },
  { id:'/api', endpoint:()=>{} },
  { id:'/(a)/ambiguous', page:{leaf:1} },
  { id:'/(b)/ambiguous', page:{leaf:2} },
  { id:'/users/[id]', page:{leaf:1} },
  { id:'/undeclared', page:{leaf:2} },
  { id:'/live', page:{leaf:1} },
 ]
};"#
        .replace("CLIENT", full_client),
    )
    .expect("full manifest");
    root
}

#[test]
fn fully_prerendered_inventory_joins_unique_published_pages_only() {
    let project = prerender_project("", "bundle.js");
    let (report, model, _) = successful_model(project.path());
    let screens: Vec<_> = model.screens.iter().map(|s| s.route.as_deref()).collect();
    assert_eq!(screens, [Some("/"), Some("/info"), Some("/live")]);
    assert_eq!(
        model.screens[1].layout_chain,
        ["src/routes/+layout.svelte#+layout"]
    );
    assert_eq!(
        model.screens[1].component,
        "src/routes/(public)/info/+page.svelte#+page"
    );
    assert_eq!(
        report["screenDiscovery"]["prerendered"]["unresolved"],
        serde_json::json!(["/api", "/ambiguous", "/users/42"])
    );
    assert_eq!(model.diagnostics.len(), 4);
    assert!(
        model.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "compiler-oracle-unavailable"
                && diagnostic.message == "TypeScript program facts unavailable: tsconfig.json does not exist at the project root"
        }),
        "the synthetic project without a tsconfig records the compiler gap explicitly: {:?}",
        model.diagnostics
    );
}

#[test]
fn mixed_inventory_preserves_serving_rows_and_rejects_other_client_builds() {
    for (client, expected) in [("bundle.js", 3), ("stale.js", 1)] {
        let project = prerender_project("{id:'/live', page:{leaf:3}}", client);
        let (report, model, _) = successful_model(project.path());
        assert_eq!(model.screens.len(), expected);
        assert_eq!(
            model
                .screens
                .iter()
                .find(|s| s.route.as_deref() == Some("/live"))
                .expect("live")
                .component,
            "src/routes/live/+page.svelte#+page"
        );
        if expected == 1 {
            assert!(
                report["screenDiscovery"]["prerendered"]["reason"]
                    .as_str()
                    .expect("reason")
                    .contains("matching client")
            );
        }
    }
}

#[test]
fn static_route_documents_are_distinct_archived_and_verified_before_use() {
    let project = prerender_project("{id:'/live', page:{leaf:3}}", "bundle.js");
    let home = tempfile::tempdir().expect("home");
    let build = project.path().join(".svelte-kit/output");
    let pages = build.join("prerendered/pages");
    fs::create_dir_all(pages.join("info")).expect("pages");
    fs::create_dir_all(build.join("client")).expect("client");
    fs::write(
        build.join("server/index.js"),
        "throw Error('server should not run')",
    )
    .expect("server");
    let html = "<!doctype html><html><body><main>Original</main><script>window.addEventListener('hashchange',()=>{});history.replaceState({},'',location.pathname);document.querySelector('main').textContent='Selected';</script></body></html>";
    fs::write(pages.join("index.html"), "<p>Other route</p>").expect("index");
    fs::write(pages.join("info/index.html"), html).expect("info");
    let map = || {
        let output = map_project(project.path(), home.path());
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        let report: Value = serde_json::from_slice(&output.stdout).expect("map");
        let archive = PathBuf::from(report["output"].as_str().expect("archive"));
        let inputs: Value =
            serde_json::from_slice(&fs::read(archive.join("source-inputs.json")).expect("inputs"))
                .expect("json");
        (
            archive,
            inputs["states"]["default"]["execution"]["routeShells"].clone(),
        )
    };
    let (archive, shells) = map();
    let digest = shells["/info"]["documentSha256"]
        .as_str()
        .expect("document digest");
    assert_ne!(shells["/"]["documentSha256"], digest);
    assert!(shells["/live"]["server"].is_object());
    let document = archive.join(format!("asset-{digest}.bin"));
    assert_eq!(fs::read_to_string(&document).expect("archived"), html);
    fs::write(pages.join("info/index.html"), "changed source").expect("change fixture");
    let execute = || {
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .arg("expand")
            .arg(archive.join("source-model.json"))
            .args([
                "--component",
                "src/routes/(public)/info/+page.svelte#+page",
                "--execute",
                "--execute-route",
                "/info",
                "--inputs",
            ])
            .arg(archive.join("source-inputs.json"))
            .arg("--execution-report")
            .arg(archive.join("observed.json"))
            .arg("--out")
            .arg(archive.join("expanded.json"))
            .env("HOME", home.path())
            .env("DUI_OFFLINE", "1")
            .output()
            .expect("expand");
        serde_json::from_slice::<Value>(&output.stdout).expect("expansion")
    };
    let result = execute();
    let report: Value = serde_json::from_slice(
        &fs::read(archive.join("observed.json")).unwrap_or_else(|e| panic!("{e} {result}")),
    )
    .expect("evidence");
    assert!(
        report["html"]
            .as_str()
            .is_some_and(|html| html.contains("<main>Selected</main>")),
        "{result}"
    );
    assert_eq!(report["routing"]["hashchangeListeners"], 1);
    assert_eq!(report["routing"]["retainedDocumentPath"], true);
    assert_eq!(report["routing"]["observedMode"], "path");
    assert_eq!(report["location"]["pathname"], "/info");
    assert_eq!(report["location"]["hash"], "");
    fs::write(&document, "modified").expect("tamper fixture");
    assert!(
        execute()
            .to_string()
            .contains("archived route document missing or changed")
    );
    fs::remove_file(&document).expect("remove fixture");
    assert!(
        execute()
            .to_string()
            .contains("archived route document missing or changed")
    );
    fs::write(pages.join("info.html"), "conflict").expect("second file");
    let (_, ambiguous) = map();
    assert!(
        ambiguous["/info"]["reason"]
            .as_str()
            .is_some_and(|r| r.contains("ambiguous"))
    );
    assert!(ambiguous["/info"].get("server").is_none());
}

#[test]
fn archived_classic_boot_requires_a_surviving_child_in_its_script_container() {
    let project = prerender_project("", "bundle.js");
    let home = tempfile::tempdir().expect("home");
    let build = project.path().join(".svelte-kit/output");
    let pages = build.join("prerendered/pages");
    fs::create_dir_all(&pages).expect("pages");
    fs::create_dir_all(build.join("client")).expect("client");
    fs::write(
        build.join("client/silent.js"),
        "export const ignored = true;",
    )
    .expect("silent entry");
    for (case, after, accepted) in [
        ("connected", "", true),
        ("prelude", "", false),
        ("moved", "document.body.appendChild(panel);", false),
        ("removed", "panel.remove();", false),
        ("redirect", "history.replaceState({}, '', '/other');", false),
    ] {
        let html = format!(
            r#"<!doctype html><html><body><div>
<script>
const parent = document.currentScript.parentElement;
const panel = document.createElement('main');
panel.textContent = 'Panel';
parent.appendChild(panel);
window.addEventListener('hashchange', () => {{}});
history.replaceState({{}}, '', location.pathname);
{after}
</script>
</div></body></html>"#
        );
        let html = if case == "prelude" {
            html.replace(
                "</body>",
                r#"<script type="module" src="/silent.js"></script></body>"#,
            )
        } else {
            html
        };
        fs::write(pages.join("info.html"), html).expect("page");
        let mapped = map_project(project.path(), home.path());
        assert!(mapped.status.success());
        let map: Value = serde_json::from_slice(&mapped.stdout).expect("map");
        let archive = PathBuf::from(map["output"].as_str().expect("dir"));
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .arg("expand")
            .arg(archive.join("source-model.json"))
            .args([
                "--component",
                "src/routes/(public)/info/+page.svelte#+page",
                "--execute",
                "--execute-route",
                "/info",
                "--inputs",
            ])
            .arg(archive.join("source-inputs.json"))
            .arg("--execution-report")
            .arg(archive.join("observed.json"))
            .arg("--out")
            .arg(archive.join("expanded.json"))
            .env("HOME", home.path())
            .env("DUI_OFFLINE", "1")
            .output()
            .expect("run");
        let response: Value = serde_json::from_slice(&output.stdout).expect("response");
        assert_eq!(
            response["execution"]["status"] == "executed",
            accepted,
            "{case} {response}"
        );
        if accepted {
            let report: Value =
                serde_json::from_slice(&fs::read(archive.join("observed.json")).expect("report"))
                    .expect("observed");
            assert_eq!(
                report["mount"]["addedElements"][0]["parentInitiallyScriptOnly"],
                true
            );
            assert_eq!(report["routing"]["retainedDocumentPath"], true);
        }
    }
}
