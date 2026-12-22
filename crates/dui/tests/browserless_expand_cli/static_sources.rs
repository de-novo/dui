//! Elements of a static document keep the source they were written at.

use crate::expanded::{
    expanded_root, expanded_text, find_element_by_tag, read_expanded, style_entries,
};
use crate::fixture::{base64_png, run_static_expand, write_static_fixture};
use serde_json::Value;
use std::{fs, path::Path, process::Command};

#[test]
fn static_block_image_in_inline_content_lazy_loads_after_measurement_feedback() {
    let directory = tempfile::tempdir().expect("tempdir");
    let project = directory.path().join("lazy-static-project");
    fs::create_dir_all(&project).expect("static project");
    fs::write(project.join("photo.png"), base64_png()).expect("image fixture");
    fs::write(
        project.join("index.html"),
        r#"<!doctype html><html lang="en"><head><title>Lazy static fixture</title></head><body><main><p><img src="/photo.png" width="100" height="50" loading="lazy" style="display:block"></p></main></body></html>"#,
    )
    .expect("static document");
    let model = dui_lang_html::extract(&project, Path::new("index.html")).expect("html model");
    let model_dir = directory.path().join("lazy-static-model");
    fs::create_dir_all(&model_dir).expect("model dir");
    fs::write(
        model_dir.join("source-model.json"),
        serde_json::to_vec(&model).expect("model json"),
    )
    .expect("source model");
    fs::write(
        model_dir.join("snapshot.json"),
        serde_json::to_vec(&serde_json::json!({"projectRoot": project})).expect("snapshot json"),
    )
    .expect("snapshot");
    fs::write(
        directory.path().join("lazy-static-inputs.json"),
        serde_json::to_vec(&serde_json::json!({
            "version": 1,
            "defaultState": "default",
            "states": {"default": {"slots": {}, "expressions": {}}}
        }))
        .expect("inputs json"),
    )
    .expect("inputs");
    let out = directory.path().join("lazy-static-executed.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_dui"));
    command
        .arg("expand")
        .arg(model_dir.join("source-model.json"))
        .arg("--component")
        .arg("index.html#document")
        .arg("--inputs")
        .arg(directory.path().join("lazy-static-inputs.json"))
        .arg("--width")
        .arg("390")
        .arg("--height")
        .arg("844")
        .arg("--out")
        .arg(&out)
        .arg("--execute");
    let output = command.output().expect("dui expand runs");
    let response: Value = serde_json::from_slice(&output.stdout).expect("expand json");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let root = expanded_root(&out, "index.html#document");
    let image = find_element_by_tag(&root, "img").expect("expanded lazy image");
    let prop = |name: &str| {
        image
            .get("props")
            .and_then(|props| props.get(name))
            .and_then(|value| value.get("value"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    assert_eq!(prop("data-dui-image-status"), "loaded", "{image}");
    assert_eq!(
        prop("data-dui-lazy-intersection"),
        "intersecting",
        "{image}"
    );
}

#[test]
fn static_shaped_document_with_a_hydration_entry_still_requires_boot_data() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "// this file is the classic script payload, not the module entry",
        r#"<script type="module" src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-shaped-hydration.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "execution-failed");
    assert!(
        response["execution"]["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("serialized boot-data contract")),
        "{}",
        response["execution"]["reason"]
    );
}

#[test]
fn static_document_reinsertions_keep_identity_and_clones_never_inherit_it() {
    for (script, expected, moved, connected, detached) in [
        (
            "document.body.append(document.querySelector('#tab'));",
            "executed",
            1,
            0,
            0,
        ),
        (
            "document.querySelector('main').prepend(document.querySelector('#tab'));",
            "executed",
            1,
            0,
            0,
        ),
        (
            "const s=document.createElement('span');s.className='badge';document.querySelector('#tab').append(s);setTimeout(()=>{const b=document.querySelector('#tab');const w=document.createElement('div');w.className='wrap';b.parentElement.insertBefore(w,b);w.append(b);},0);",
            "executed",
            1,
            2,
            0,
        ),
        (
            "const b = document.querySelector('#tab'); b.replaceWith(b.cloneNode(true));",
            "execution-failed",
            0,
            1,
            0,
        ),
        (
            "const b = document.createElement('span');document.body.append(b);b.remove();",
            "executed",
            0,
            0,
            1,
        ),
        (
            "const b = document.querySelector('#tab'); b.remove(); b.append(document.createElement('span')); document.body.append(b);",
            "execution-failed",
            1,
            1,
            0,
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(dir.path(), script, r#"<script src="./site.js"></script>"#);
        let out = dir.path().join("result.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], expected,
            "{script} {response} {stderr}"
        );
        let raw: Value = serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
        let counts = &raw["documentScripts"];
        assert_eq!(counts["reinsertedElementCount"], moved, "{script} {counts}");
        assert_eq!(
            counts["connectedGeneratedCount"], connected,
            "{script} {counts}"
        );
        assert_eq!(
            counts["detachedGeneratedCount"], detached,
            "{script} {counts}"
        );
        if expected == "executed" {
            let button = find_element_by_tag(&raw["tree"], "button").expect("button");
            assert_eq!(button["shippedXpath"], "/html[1]/body[1]/main[1]/button[1]");
            let root = expanded_root(&out, "index.html#document");
            let executed = find_element_by_tag(&root, "button").expect("live button");
            assert_eq!(
                executed["props"]["data-dui-execution-xpath"]["value"],
                button["xpath"]
            );
        }
    }
}

#[test]
fn static_document_selector_probes_require_temporary_control_free_ownership() {
    for (name, setup, steps, expected) in [
        ("empty", "", "p.id='probe';p.remove()", true),
        (
            "box",
            "",
            "p.append(document.createElement('div'));p.remove()",
            true,
        ),
        (
            "customized",
            "p=document.createElement('fieldset',{is:'x-widget'});",
            "p.remove()",
            false,
        ),
        (
            "disabled",
            "",
            "p.disabled=true;p.disabled=false;p.remove()",
            false,
        ),
        (
            "removed nested control",
            "const d=document.createElement('div');d.append(document.createElement('input'));p.append(d);",
            "d.firstChild.remove();p.remove()",
            false,
        ),
        (
            "active",
            "p.append(document.createElement('script'));",
            "p.remove()",
            false,
        ),
        ("connected", "", "p.id='probe'", false),
        ("survived", "", "queueMicrotask(()=>p.remove())", false),
        (
            "control",
            "p.append(document.createElement('input'));",
            "p.remove()",
            false,
        ),
        (
            "removed control",
            "p.append(document.createElement('input'));",
            "p.firstChild.remove();p.remove()",
            false,
        ),
        ("cloned root", "p=p.cloneNode(false);", "p.remove()", false),
        (
            "cloned child",
            "p.append(document.createElement('div').cloneNode(false));",
            "p.remove()",
            false,
        ),
        (
            "shipped child",
            "p.append(document.querySelector('#tab'));",
            "p.remove()",
            false,
        ),
        (
            "shadow",
            "const host=document.createElement('div');host.attachShadow({mode:'closed'});p.append(host);",
            "p.remove()",
            false,
        ),
        ("text", "", "p.textContent='visible';p.remove()", false),
        (
            "form association",
            "p.setAttribute('form','app');",
            "p.remove()",
            false,
        ),
    ] {
        let dir = tempfile::tempdir().expect("fixture");
        let script = format!(
            "let p=document.createElement('fieldset');{setup}document.body.append(p);{steps};document.querySelector('main').setAttribute('data-finished','yes');"
        );
        write_static_fixture(dir.path(), &script, r#"<script src="./site.js"></script>"#);
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_static_expand(
            dir.path(),
            &out,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        let raw = read_expanded(&report);
        assert_eq!(
            raw["documentScripts"]["failures"],
            serde_json::json!([]),
            "{name}"
        );
        assert_eq!(
            response["execution"]["status"],
            if expected {
                "executed"
            } else {
                "execution-failed"
            },
            "{name}: {response} {stderr}"
        );
        if expected {
            assert!(find_element_by_tag(&raw["tree"], "fieldset").is_none());
            let main = find_element_by_tag(&raw["tree"], "main").expect("main");
            assert_eq!(main["shippedXpath"], "/html[1]/body[1]/main[1]");
            assert_eq!(main["attributes"]["data-finished"], "yes");
        } else {
            assert_eq!(response["execution"]["fallback"], "static-labelled");
        }
    }
}

#[test]
fn static_document_omitted_row_group_keeps_child_selectors_and_cell_source() {
    // A supported write to another node preserves the cell's source.
    // An opaque document mutation must not acquire that provenance.
    for (script, proven) in [
        (
            "document.getElementById('tab').setAttribute('data-seen','yes');",
            true,
        ),
        (
            "document.querySelector('table > tbody > tr > td + td').setAttribute('data-seen', 'yes');",
            false,
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            script,
            r#"<style>table > tbody > tr > td {width:73px} table > tr > td {width:11px}</style><table><tr><td style="padding-top: 5px">Total</td><td style="padding-top: 8px">10</td></tr></table><script src="./site.js"></script>"#,
        );
        let out = dir.path().join("result.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{response} {stderr}"
        );
        let root = expanded_root(&out, "index.html#document");
        let cell = find_element_by_tag(&root, "td").expect("cell");
        let row = find_element_by_tag(&root, "tr").expect("row");
        let changed = if proven {
            find_element_by_tag(&root, "button").expect("button")
        } else {
            &row["children"][1]
        };
        assert_eq!(changed["props"]["data-seen"]["value"], "yes");
        assert_eq!(
            cell["props"]["data-dui-execution-xpath"]["value"],
            "/html[1]/body[1]/table[1]/tbody[1]/tr[1]/td[1]"
        );
        let widths = style_entries(cell, "width");
        assert!(
            widths
                .iter()
                .any(|d| d["value"]["value"].as_f64() == Some(73.0)),
            "{cell}"
        );
        assert!(
            !widths
                .iter()
                .any(|d| d["value"]["value"].as_f64() == Some(11.0))
        );
        let html =
            fs::read_to_string(dir.path().join("static-project/index.html")).expect("original");
        let start = html.find("<td style").expect("cell start");
        let end = html.find(">Total").expect("cell end");
        let padding = style_entries(cell, "paddingTop");
        let entry = padding
            .iter()
            .find(|d| d["value"]["value"].as_f64() == Some(5.0))
            .expect("first cell padding");
        let location = &entry["from"]["location"];
        if proven {
            assert_eq!(location["file"], "index.html");
            assert!(
                location["start"]
                    .as_u64()
                    .is_some_and(|at| (start as u64..end as u64).contains(&at)),
                "{cell}"
            );
        } else {
            assert_eq!(location["file"], "browserless-dom.json");
        }
    }
}

#[test]
fn static_document_removing_same_tag_sibling_preserves_the_survivor_source() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        "document.querySelector('p').remove();",
        r#"<style>p:first-of-type{width:73px}</style><p style="margin-top: 5px">first</p><p style="margin-top: 5px" data-dui-execution-xpath="/html[1]/body[1]/p[9]">second</p><script src="./site.js"></script>"#,
    );
    let out = dir.path().join("result.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let raw: Value = serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
    let p = find_element_by_tag(&raw["tree"], "p").expect("survivor");
    assert_eq!(p["xpath"], "/html[1]/body[1]/p[1]");
    assert_eq!(p["shippedXpath"], "/html[1]/body[1]/p[2]");
    let root = expanded_root(&out, "index.html#document");
    let live = find_element_by_tag(&root, "p").expect("live p");
    assert_eq!(
        live["props"]["data-dui-execution-xpath"]["value"],
        p["xpath"]
    );
    let html = fs::read_to_string(dir.path().join("static-project/index.html")).expect("original");
    assert!(
        style_entries(live, "width")
            .iter()
            .any(|d| d["value"]["value"].as_f64() == Some(73.0)),
        "{live}"
    );
    let second = html.rfind("<p ").expect("second p");
    assert!(
        live["style"]
            .as_array()
            .expect("inline style")
            .iter()
            .any(|d| d["from"]["location"]["start"]
                .as_u64()
                .is_some_and(|v| v >= second as u64)),
        "{live}"
    );
}

#[test]
fn static_document_script_counts_follow_the_selected_time() {
    for (before, after, present) in [
        ("document.head.append(sheet);", "sheet.remove()", true),
        ("", "document.head.append(sheet)", false),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        let script = format!(
            "const sheet = document.createElement('style'); sheet.textContent='#tab{{width:37px}}'; {before} setTimeout(()=>{{{after}}},1500);"
        );
        write_static_fixture(dir.path(), &script, r#"<script src="./site.js"></script>"#);
        for (time, visible) in [("500", present), ("1500", !present)] {
            let report = dir.path().join(format!("{time}.json"));
            let out = dir.path().join(format!("out-{time}.json"));
            let (response, stderr) = run_static_expand(
                dir.path(),
                &out,
                &[
                    "--execute",
                    "--execute-time-ms",
                    time,
                    "--execution-report",
                    report.to_str().expect("path"),
                ],
            );
            assert_eq!(
                response["execution"]["status"], "executed",
                "{time} {script} {response} {stderr}"
            );
            let raw: Value =
                serde_json::from_slice(&fs::read(&report).expect("report")).expect("json");
            assert_eq!(
                raw["documentScripts"]["connectedGeneratedCount"],
                u64::from(visible)
            );
            assert_eq!(
                raw["documentScripts"]["addedElementCount"],
                u64::from(present || visible)
            );
            let expanded = expanded_root(&out, "index.html#document");
            let tab = find_element_by_tag(&expanded, "button").expect("tab");
            assert_eq!(
                style_entries(tab, "width")
                    .iter()
                    .any(|x| x["value"]["value"].as_f64() == Some(37.0)),
                visible,
                "{time} {tab}"
            );
        }
    }
}

#[test]
fn static_document_cssom_changes_replace_selector_results_but_keep_inline_style() {
    for (script, width) in [
        (
            "document.styleSheets[0].insertRule('#tab {width: 81px}', 1)",
            Some(81.0),
        ),
        ("document.styleSheets[0].disabled=true", None),
        (
            "const adopted = new CSSStyleSheet(); adopted.insertRule('#tab {width: 52px}', 0); document.adoptedStyleSheets = [adopted]",
            Some(52.0),
        ),
        ("document.body.classList.add('active')", Some(27.0)),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            script,
            r#"<style>#tab{width:27px}</style><script src="./site.js"></script>"#,
        );
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{response} {stderr}"
        );
        let expanded = expanded_root(&out, "index.html#document");
        let tab = find_element_by_tag(&expanded, "button").expect("tab");
        let widths = style_entries(tab, "width");
        assert_eq!(widths.len(), usize::from(width.is_some()), "{script} {tab}");
        assert_eq!(
            widths.first().and_then(|d| d["value"]["value"].as_f64()),
            width,
            "{script} {tab}"
        );
        assert!(
            style_entries(tab, "marginTop")
                .iter()
                .any(|d| d["value"]["value"].as_f64() == Some(10.0)),
            "{script} {tab}"
        );
    }
}

#[test]
fn static_document_generated_css_requires_a_readable_head_owner() {
    for (script, expected) in [
        (
            "const s=document.createElement('style'); s.textContent='#tab{color:rgb(1,2,3)}';document.head.append(s);",
            "executed",
        ),
        (
            "const s=document.createElement('style'); s.textContent='#tab{color:red}';document.body.append(s);",
            "execution-failed",
        ),
        (
            "const s=document.createElement('script'); s.type='application/json';document.head.append(s);",
            "execution-failed",
        ),
        (
            "const n=document.createElement('div'); document.body.append(n);setTimeout(()=>n.remove(), 15);",
            "execution-failed",
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(dir.path(), script, r#"<script src="./site.js"></script>"#);
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], expected,
            "{script} {response} {stderr}"
        );
        if expected == "executed" {
            let root = expanded_root(&out, "index.html#document");
            let button = find_element_by_tag(&root, "button").expect("button");
            assert!(
                button["style"].as_array().is_some_and(|v| v
                    .iter()
                    .any(|d| d["property"] == "color" && d["value"]["kind"] == "color")),
                "{button}"
            );
        }
    }
}

#[test]
fn static_document_distinguishes_runtime_leaves_from_shipped_content() {
    let dir = tempfile::tempdir().expect("dir");
    let script = r#"
        const meta = document.createElement('meta');
        meta.name='theme-color';meta.content='#123456';document.head.append(meta);
        const box = document.createElement('div');
        box.style.cssText='position:fixed;inset:0;background:red';document.body.append(box);
    "#;
    write_static_fixture(dir.path(), script, r#"<script src="./site.js"></script>"#);
    let out = dir.path().join("expanded.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_static_expand(
        dir.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    assert_eq!(
        response["execution"]["verification"]["status"], "unverified",
        "{response}"
    );
    let evidence: Value = serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
    assert_eq!(evidence["documentScripts"]["runtimeOnlyLeafCount"], 2);
    let expanded = expanded_root(&out, "index.html#document");
    let leaf = find_element_by_tag(&expanded, "div").expect("visible runtime overlay");
    assert_eq!(leaf["location"]["file"], "browserless-dom.json", "{leaf}");
    assert!(leaf.to_string().contains("fixed"), "{leaf}");
    assert!(expanded_text(&expanded).contains("Static"));
}

#[test]
fn static_document_changed_inline_style_does_not_copy_stale_evidence() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_static_fixture(
        directory.path(),
        "document.querySelector('#tab').style.marginTop = '25px';",
        r#"<script src="./site.js"></script>"#,
    );
    let out = directory.path().join("static-changed-inline-style.json");
    let (response, stderr) = run_static_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert!(
        !expanded.contains("margin-top: 10px"),
        "stale source inline evidence must not survive the runtime change: {expanded}"
    );
}
