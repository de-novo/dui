//! Map a built HTML page before executing its archived, controlled inputs.
use super::{
    expanded::{expanded_text_by_id, report_json},
    route_fixture::run_expand_screen_at,
};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

pub(super) fn map(root: &Path, home: &Path, args: &[&str], expected: i32) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_dui"))
        .current_dir(root)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("DUI_OFFLINE", "1")
        .args(["map", "."])
        .args(args)
        .output()
        .expect("map");
    let reply: Value = serde_json::from_slice(&output.stdout).expect("CLI response");
    assert_eq!(output.status.code(), Some(expected), "{reply}");
    reply
}

#[test]
fn a_page_replays_its_inline_or_file_inputs_after_map() {
    for file in [false, true] {
        let site = tempfile::tempdir().expect("site");
        let home = tempfile::tempdir().expect("home");
        let root = site.path();
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><head><title>Orders</title><link rel="stylesheet" href="/styles.css"></head>
<body><button id="retry">Try</button><p id="result">Waiting</p><script src="/main.js"></script></body></html>"#,
        ).expect("page");
        fs::write(root.join("styles.css"), "#result{color:rgb(18, 52, 86)}").expect("sheet");
        fs::write(
            root.join("main.js"),
            r#"document.querySelector('button').onclick = async () => {
                const reply = await fetch('/api/items');
                document.getElementById('result').textContent = (await reply.json()).title;
            };"#,
        )
        .expect("built script");
        let response = json!({"body":{"title":"Fixture order"},"provenance":"catalog"});
        let state = if file { "ready" } else { "default" };
        let inputs = json!({"defaultState":state,"states":{(state):{"execution":{
            "resources":{"/api/items":response},
            "replay":{"id":"load-items","steps":[{"kind":"click","targetId":"retry"}]}
        }}}});
        let declaration = if file {
            fs::write(root.join("package.json"), "{}").expect("unrelated package metadata");
            fs::create_dir(root.join("cases")).expect("cases");
            fs::write(root.join("cases/ready.json"), inputs.to_string()).expect("file");
            json!("cases/ready.json")
        } else {
            inputs
        };
        fs::write(
            root.join("dui.json"),
            json!({"sourceInputs":declaration}).to_string(),
        )
        .expect("profile");

        let report = map(root, home.path(), &[], 0);
        assert_eq!(report["screenDiscovery"]["kind"], "html-source");
        assert_eq!(report["cells"], json!([]));
        assert_eq!(report["sourceInputs"], "source-inputs.json");
        let run = Path::new(report["output"].as_str().expect("run"));
        for record in ["graph.json", "report.json"] {
            assert_eq!(
                report_json(&run.join(record))["sourceInputs"],
                "source-inputs.json"
            );
        }
        let stored = report_json(&run.join("source-inputs.json"));
        assert_eq!(
            stored["states"][state]["execution"]["resources"]["/api/items"],
            response
        );
        // Only the archived declaration may supply responses on a later open.
        fs::remove_file(root.join("dui.json")).expect("remove declaration");
        if file {
            fs::remove_file(root.join("cases/ready.json")).expect("remove file");
        }
        for size in [(390, 844), (1440, 920)] {
            let out = home.path().join(format!("expanded-{}.json", size.0));
            let (reply, stderr) = run_expand_screen_at(
                &run.join("source-model.json"),
                "route:/",
                &out,
                size,
                &["--execute"],
            );
            assert_eq!(reply["execution"]["status"], "executed", "{reply} {stderr}");
            let evidence = &reply["execution"]["evidence"];
            assert_eq!(evidence["mockedAnswers"][0]["provenance"], "mock: catalog");
            assert_eq!(evidence["secondRun"]["same"], true);
            let model = report_json(&out);
            let trace = &model["executedDocument"]["replay"];
            assert_eq!(trace, &evidence["replay"]);
            assert_eq!(trace["id"], "load-items");
            assert_eq!(trace["initialState"], state);
            assert_eq!(trace["steps"][0]["targetId"], "retry");
            assert_eq!(trace["steps"][0]["outcome"], "changed");
            assert_eq!(trace["steps"][0]["effects"]["requests"], true);
            assert_eq!(
                model["documentStyle"]["styleEvidence"][0]["screen"],
                "route:/"
            );
            assert_eq!(
                expanded_text_by_id(&model.to_string(), "index.html#document", "result").as_deref(),
                Some("Fixture order")
            );
        }
    }
}

#[test]
fn invalid_page_inputs_do_not_silently_disappear() {
    let site = tempfile::tempdir().expect("site");
    let home = tempfile::tempdir().expect("home");
    let root = site.path();
    fs::write(
        root.join("index.html"),
        "<!doctype html><html><body>Orders</body></html>",
    )
    .expect("page");
    let bad = json!({"states":{"ready":{"execution":{"replay":{"id":"load","steps":[]}}}}});
    for (declaration, detail) in [
        (json!("missing.json"), "missing.json"),
        (bad, "execution.replay"),
    ] {
        fs::write(
            root.join("dui.json"),
            json!({"sourceInputs":declaration}).to_string(),
        )
        .expect("profile");
        let reply = map(root, home.path(), &[], 2);
        let reason = reply["reason"].as_str().expect("reason");
        assert!(
            reason.contains("sourceInputs") && reason.contains(detail),
            "{reason}"
        );
        assert!(reply.get("output").is_none());
    }
}

#[test]
fn explicit_discovery_and_other_entries_keep_their_existing_path() {
    let site = tempfile::tempdir().expect("site");
    let home = tempfile::tempdir().expect("home");
    let root = site.path();
    fs::create_dir_all(root.join("dist/dashboard")).expect("dist");
    for file in ["index.html", "dist/dashboard/index.html"] {
        fs::write(root.join(file), "<!doctype html><html><head><title>Orders</title></head><body><main>Page</main></body></html>").expect("page");
    }
    let plain = map(root, home.path(), &[], 0);
    assert_eq!(plain["screenDiscovery"]["kind"], "html-source");
    assert!(plain.get("sourceInputs").is_none());
    let inputs = json!({"states":{"default":{}}});
    for (profile, path, width) in [
        (
            json!({"host":"static","root":"dist","path":"/dashboard","widths":[412],"sourceInputs":inputs}),
            "/dashboard",
            412,
        ),
        (json!({"widths":[417],"sourceInputs":inputs}), "/", 417),
    ] {
        fs::write(root.join("dui.json"), profile.to_string()).expect("profile");
        let report = map(root, home.path(), &[], 0);
        assert_eq!(report["cells"][0]["width"], width);
        assert_eq!(report["cells"][0]["path"], path);
    }
    fs::write(
        root.join("dui.json"),
        json!({"sourceInputs":inputs}).to_string(),
    )
    .expect("profile");
    let directory = map(root, home.path(), &["--html-dir", ".", "--direct-only"], 0);
    assert_eq!(directory["sourceEntries"], json!(["index.html"]));
    assert!(directory.get("sourceInputs").is_none());
    fs::write(root.join("App.tsx"), "export function App(){return null}").expect("competing entry");
    let competing = map(root, home.path(), &[], 0);
    assert_ne!(competing["screenDiscovery"]["kind"], "html-source");
    assert_eq!(competing["cells"][0]["path"], "/");
}
