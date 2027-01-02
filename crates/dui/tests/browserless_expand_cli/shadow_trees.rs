//! Shadow trees and their slots.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::{
    element_with_literal_prop, expanded_element_by_id, expanded_root, expanded_text,
    find_element_by_tag, literal_prop, read_expanded, report_json, style_entries,
};
use crate::fixture::{
    run_expand, run_expand_with_size, run_static_expand, write_fixture, write_static_fixture,
};
use crate::runtime_fixture::runtime_style_script;
use dui_core::source_model::Node;
use serde_json::Value;
use std::fs;

#[test]
fn shadow_projection_requires_the_exact_default_slot_and_preserves_light_children() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        "const host=document.querySelector('main');host.attachShadow({mode:'open'}).append(document.createElement('slot'));",
        r#"<script src="./site.js"></script>"#,
    );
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
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    let raw = read_expanded(&report);
    assert_eq!(raw["documentScripts"]["shadowHostCount"], 1);
    let main = find_element_by_tag(&raw["tree"], "main").expect("main");
    assert_eq!(main["shadowBoundary"]["projection"], "default-slot");
    assert_eq!(main["shadowBoundary"]["assigned"], 2);
    let root = expanded_root(&out, "index.html#document");
    let button = expanded_element_by_id(&root, "tab").expect("button");
    assert_eq!(expanded_text(button), "Static");
    assert!(find_element_by_tag(&root, "slot").is_none());
    let main = find_element_by_tag(&root, "main").expect("expanded main");
    let shadow = &main["shadowRoot"];
    assert_eq!(shadow["projection"], "default-slot");
    assert_eq!(shadow["children"][0]["tag"], "slot");
    assert_eq!(shadow["slots"][0]["slot"], shadow["children"][0]["id"]);
    let light_ids = main["children"]
        .as_array()
        .expect("light children")
        .iter()
        .map(|child| child["id"].clone())
        .collect::<Vec<_>>();
    let assigned_ids = shadow["slots"][0]["assigned"]
        .as_array()
        .expect("assigned nodes")
        .iter()
        .map(|assigned| assigned["node"].clone())
        .collect::<Vec<_>>();
    assert_eq!(assigned_ids, light_ids);
    assert!(!shadow.to_string().contains("data-dui-provenance-source"));
}

#[test]
fn empty_assigned_text_suppresses_slot_fallback_without_a_node_reference() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
const host=document.createElement('div');
const visible=document.createElement('span');
visible.textContent='Visible light';
host.append(document.createTextNode(''),visible,document.createTextNode(''));
const root=host.attachShadow({mode:'open'});
root.innerHTML='<slot>Fallback evidence</slot>';
window.__duiTarget=host;
"#,
        ),
    );
    let out = dir.path().join("out.json");
    let (response, stderr) = run_expand(dir.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "shadow-root-unresolved",
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = element_with_shadow_root(&root).expect("shadow host");
    assert_eq!(
        host["children"]
            .as_array()
            .expect("visible light children")
            .len(),
        1
    );
    let assigned = host["shadowRoot"]["slots"][0]["assigned"]
        .as_array()
        .expect("assigned entries");
    assert_eq!(assigned.len(), 3, "{assigned:?}");
    assert_eq!(assigned[0]["kind"], "text");
    assert!(assigned[0].get("node").is_none(), "{assigned:?}");
    assert_eq!(assigned[1]["kind"], "element");
    assert_eq!(assigned[1]["node"], host["children"][0]["id"]);
    assert_eq!(assigned[2]["kind"], "text");
    assert!(assigned[2].get("node").is_none(), "{assigned:?}");
    assert_eq!(
        expanded_text(&host["shadowRoot"]["children"][0]),
        "Fallback evidence"
    );
}

#[test]
fn shadow_link_stylesheet_evidence_preserves_owner_order_and_readability() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
const host=document.createElement('div');
host.innerHTML='<span>Linked light</span>';
const root=host.attachShadow({mode:'open'});
root.innerHTML='<link rel="stylesheet" href="/shadow.css" media="screen"><slot></slot>';
window.__duiTarget=host;
"#,
        ),
    );
    fs::write(
        dir.path().join("project/dist/shadow.css"),
        ".scoped { color: rgb(8, 7, 6); }",
    )
    .expect("shadow stylesheet");
    let out = dir.path().join("out.json");
    let (response, stderr) = run_expand(dir.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "shadow-root-unresolved",
        "{response}"
    );
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = element_with_shadow_root(&root).expect("shadow host");
    let sheet = &host["shadowRoot"]["styleSheets"][0];
    assert_eq!(sheet["kind"], "link", "{sheet}");
    assert_eq!(
        sheet["owner"], host["shadowRoot"]["children"][0]["id"],
        "{sheet}"
    );
    assert_eq!(sheet["href"], "/shadow.css", "{sheet}");
    assert_eq!(sheet["media"], "screen", "{sheet}");
    assert_eq!(sheet["status"], "readable", "{sheet}");
    assert!(
        sheet["cssText"]
            .as_str()
            .is_some_and(|css| css.contains("rgb(8, 7, 6)")),
        "{sheet}"
    );
}

#[test]
fn missing_service_responses_do_not_contaminate_exact_shadow_tree_evidence() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
const host=document.createElement('div');
host.innerHTML='<span>First</span><span>Second</span>';
host.attachShadow({mode:'open'}).append(document.createElement('slot'));
window.__duiTarget=host;
fetch('/api/unanswered').then(() => {});
"#,
        ),
    );
    let out = dir.path().join("out.json");
    let report = dir.path().join("report.json");
    let (response, stderr) = run_expand(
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
    let raw = read_expanded(&report);
    let host = find_element_by_tag(&raw["tree"], "main").expect("mount")["children"][0].clone();
    assert_eq!(
        host["shadowBoundary"]["projection"], "default-slot",
        "{host}"
    );
    assert_eq!(host["shadowBoundary"]["assigned"], 2, "{host}");
    let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
    let host = element_with_shadow_root(&root).expect("shadow host");
    assert_eq!(host["shadowRoot"]["projection"], "default-slot");
    assert_ne!(
        response["execution"]["verification"]["reason"], "shadow-root-unresolved",
        "{response}"
    );
}

#[test]
fn shadow_content_is_preserved_as_unverified_boundary_evidence() {
    for (mode, change) in [
        ("closed", "root.textContent='private-content'"),
        ("open", "root.innerHTML='<slot name=x></slot>'"),
        ("open", "root.innerHTML='<slot>fallback</slot>'"),
        (
            "open",
            "root.innerHTML='<slot></slot><style>:host{display:none}</style>'",
        ),
        (
            "open",
            "root.innerHTML='<slot></slot>';root.adoptedStyleSheets=[new CSSStyleSheet()]",
        ),
        (
            "open",
            "root.innerHTML='<slot></slot>';host.firstChild.slot='other'",
        ),
        (
            "open",
            "root.innerHTML='<div></div>';root.firstChild.attachShadow({mode:'closed'})",
        ),
        ("open", "root.innerHTML='<span></span>'.repeat(2049)"),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_fixture(
            dir.path(),
            &runtime_style_script(&format!(
                "const host=document.createElement('div');host.innerHTML='<span>Light</span>';const root=host.attachShadow({{mode:'{mode}'}});{change};window.__duiTarget=host;"
            )),
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let (response, stderr) = run_expand(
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
            "{change}: {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["verification"]["reason"], "shadow-root-unresolved",
            "{change}: {response}"
        );
        let raw = read_expanded(&report);
        let boundary = &find_element_by_tag(&raw["tree"], "main").expect("mount")["children"][0]["shadowBoundary"];
        assert_eq!(boundary["mode"], mode);
        if mode == "closed" {
            assert_eq!(boundary["projection"], "omitted");
            assert_eq!(boundary["omittedCause"], "closed");
            assert_eq!(boundary.as_object().expect("boundary").len(), 5);
            assert!(!raw.to_string().contains("private-content"));
            assert!(
                !fs::read_to_string(&out)
                    .expect("expanded")
                    .contains("private-content")
            );
        } else if change.contains("2049") {
            assert_eq!(boundary["projection"], "omitted");
            assert_eq!(boundary["omittedCause"], "truncated");
            assert_eq!(boundary["truncated"], true);
            assert!(boundary.get("children").is_none());
        } else {
            assert_eq!(boundary["projection"], "represented", "{change}");
            assert!(boundary["children"].is_array(), "{change}: {boundary}");
        }
        if change.contains("attachShadow") {
            assert_eq!(boundary["nestedHosts"], 1);
        }
        if change.contains("adoptedStyleSheets") {
            assert_eq!(boundary["adoptedSheets"], 1);
            assert_eq!(boundary["styleSheets"][0]["kind"], "adopted");
        }

        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = element_with_shadow_root(&root).expect("shadow host in model");
        let model_boundary = &host["shadowRoot"];
        assert_eq!(model_boundary["mode"], mode);
        assert_eq!(model_boundary["projection"], boundary["projection"]);
        assert!(
            !model_boundary
                .to_string()
                .contains("data-dui-provenance-source")
        );
        if change.contains("slot name=x") {
            assert_eq!(model_boundary["slots"][0]["name"], "x");
            let assigned = &model_boundary["slots"][0]["assigned"];
            assert!(
                assigned.is_null() || assigned.as_array().is_some_and(Vec::is_empty),
                "{assigned}"
            );
        }
        if change.contains("fallback") {
            let slot = &model_boundary["children"][0];
            assert_eq!(slot["tag"], "slot");
            assert_eq!(expanded_text(slot), "fallback");
        }
        if change.contains("<style>") {
            assert_eq!(model_boundary["styleSheets"][0]["kind"], "style");
            assert_eq!(model_boundary["styleSheets"][0]["status"], "readable");
            assert!(
                model_boundary["styleSheets"][0]["cssText"]
                    .as_str()
                    .is_some_and(|css| css.contains(":host"))
            );
        }
        if change.contains("adoptedStyleSheets") {
            assert_eq!(model_boundary["styleSheets"][0]["kind"], "adopted");
        }
        if change.contains("attachShadow") {
            assert_eq!(
                model_boundary["children"][0]["shadowRoot"]["omittedCause"], "closed",
                "{change}: {model_boundary}"
            );
        }
    }
}

#[test]
fn shadow_boundary_controls_are_consistent_on_mobile_and_desktop() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
const controls=document.createElement('div');
function control(name, setup) {
  const host=document.createElement('div');
  host.dataset.control=name;
  controls.appendChild(host);
  setup(host);
  return host;
}
control('exact', (host) => {
  host.innerHTML='<span>Exact light</span>';
  host.append(document.createComment('not slottable'));
  host.attachShadow({mode:'open'}).append(document.createElement('slot'));
});
control('named', (host) => {
  host.innerHTML='<span>Unnamed light</span><span slot="named">Named light</span>';
  const root=host.attachShadow({mode:'open'});
  root.innerHTML='<slot name="named"></slot><slot></slot>';
});
control('nested', (host) => {
  const root=host.attachShadow({mode:'open'});
  const inner=document.createElement('div');
  inner.innerHTML='<span>Nested light</span>';
  inner.attachShadow({mode:'open'}).append(document.createElement('slot'));
  root.appendChild(inner);
});
control('closed', (host) => {
  host.attachShadow({mode:'closed'}).textContent='closed-secret';
});
control('scoped', (host) => {
  host.innerHTML='<span class="scoped">Scoped light</span>';
  const root=host.attachShadow({mode:'open'});
  root.innerHTML='<style>.scoped { color: rgb(9, 8, 7); }</style><slot></slot><span class="scoped shadow-only-target" data-shadow-control="scoped-shadow">Shadow evidence</span>';
  const adopted=new CSSStyleSheet();
  adopted.replaceSync(':host { outline-color: rgb(4, 3, 2); }');
  root.adoptedStyleSheets=[adopted];
});
control('none', (host) => {
  host.textContent='No shadow';
});
const documentStyle=document.createElement('style');
documentStyle.textContent='.shadow-only-target { color: rgb(1, 2, 3); }';
document.head.appendChild(documentStyle);
window.__duiTarget=controls;
"#,
        ),
    );
    for (width, height) in [(390, 844), (1440, 920)] {
        let out = dir.path().join(format!("shadow-{width}.json"));
        let report = dir.path().join(format!("shadow-report-{width}.json"));
        let (response, stderr) = run_expand_with_size(
            dir.path(),
            &out,
            width,
            height,
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{width}: {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["verification"]["reason"], "shadow-root-unresolved",
            "{width}: {response}"
        );
        let raw = read_expanded(&report);
        let document_sheets = raw["stylesheets"].to_string();
        assert!(
            !document_sheets.contains("rgb(9, 8, 7)"),
            "{width}: {document_sheets}"
        );
        assert!(
            !document_sheets.contains(":host"),
            "{width}: {document_sheets}"
        );

        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let exact = element_with_literal_prop(&root, "data-control", "exact").expect("exact host");
        assert_eq!(exact["shadowRoot"]["projection"], "default-slot", "{width}");
        let exact_light_ids = exact["children"]
            .as_array()
            .expect("exact light children")
            .iter()
            .map(|child| child["id"].clone())
            .collect::<Vec<_>>();
        let exact_assigned = exact["shadowRoot"]["slots"][0]["assigned"]
            .as_array()
            .expect("exact assignments")
            .iter()
            .map(|assigned| assigned["node"].clone())
            .collect::<Vec<_>>();
        assert_eq!(exact_assigned, exact_light_ids, "{width}");

        let named = element_with_literal_prop(&root, "data-control", "named").expect("named host");
        assert_eq!(named["shadowRoot"]["projection"], "represented", "{width}");
        let slots = named["shadowRoot"]["slots"]
            .as_array()
            .expect("slot records");
        assert_eq!(slots.len(), 2, "{width}: {slots:?}");
        assert_eq!(slots[0]["name"], "named", "{width}");
        assert_eq!(slots[1]["name"], "", "{width}");
        assert_eq!(
            slots[0]["assigned"][0]["node"], named["children"][1]["id"],
            "{width}"
        );
        assert_eq!(
            slots[1]["assigned"][0]["node"], named["children"][0]["id"],
            "{width}"
        );

        let nested =
            element_with_literal_prop(&root, "data-control", "nested").expect("nested host");
        assert_eq!(nested["shadowRoot"]["projection"], "represented", "{width}");
        assert_eq!(
            nested["shadowRoot"]["children"][0]["shadowRoot"]["projection"], "default-slot",
            "{width}: {}",
            nested["shadowRoot"]
        );
        assert_eq!(
            nested["shadowRoot"]["children"][0]["shadowRoot"]["slots"][0]["assigned"][0]["node"],
            nested["shadowRoot"]["children"][0]["children"][0]["id"],
            "{width}: {}",
            nested["shadowRoot"]
        );

        let closed =
            element_with_literal_prop(&root, "data-control", "closed").expect("closed host");
        assert_eq!(closed["shadowRoot"]["projection"], "omitted", "{width}");
        assert_eq!(closed["shadowRoot"]["omittedCause"], "closed", "{width}");
        assert!(closed["shadowRoot"].get("children").is_none(), "{width}");

        let scoped =
            element_with_literal_prop(&root, "data-control", "scoped").expect("scoped host");
        assert_eq!(scoped["shadowRoot"]["projection"], "represented", "{width}");
        let sheets = scoped["shadowRoot"]["styleSheets"]
            .as_array()
            .expect("scoped sheets");
        assert_eq!(sheets[0]["kind"], "style", "{width}: {sheets:?}");
        assert_eq!(sheets[1]["kind"], "adopted", "{width}: {sheets:?}");
        assert_eq!(
            sheets[0]["owner"], scoped["shadowRoot"]["children"][0]["id"],
            "{width}"
        );
        assert!(
            sheets[0]["cssText"]
                .as_str()
                .is_some_and(|css| css.contains("rgb(9, 8, 7)")),
            "{width}"
        );
        assert!(
            sheets[1]["cssText"]
                .as_str()
                .is_some_and(|css| css.contains(":host")),
            "{width}"
        );
        let light_scoped = &scoped["children"][0];
        assert!(
            style_entries(light_scoped, "color").is_empty(),
            "{width}: {light_scoped}"
        );
        let shadow_target = element_with_literal_prop_including_shadow(
            scoped,
            "data-shadow-control",
            "scoped-shadow",
        )
        .expect("shadow target");
        assert!(
            style_entries(shadow_target, "color").is_empty(),
            "{width}: {shadow_target}"
        );

        let none = element_with_literal_prop(&root, "data-control", "none").expect("ordinary host");
        assert!(
            none.get("shadowRoot").is_none() || none["shadowRoot"].is_null(),
            "{width}"
        );
        let expanded = fs::read_to_string(&out).expect("expanded");
        assert!(!expanded.contains("closed-secret"), "{width}");
    }
}

#[test]
fn only_an_empty_clipped_live_region_can_be_omitted_from_an_empty_host() {
    for (change, expected) in [
        ("", "executed"),
        ("region.textContent='Saved'", "execution-failed"),
        ("region.style.clip='auto'", "execution-failed"),
        ("region.style.position='relative'", "execution-failed"),
        ("region.style.transform='scale(2)'", "execution-failed"),
        ("region.style.paddingLeft='5px'", "execution-failed"),
        ("host.textContent='Unassigned'", "execution-failed"),
        ("region.setAttribute('tabindex','0')", "execution-failed"),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_fixture(
            dir.path(),
            &runtime_style_script(&format!(
                r#"
            const host=document.createElement('section');
            const root=host.attachShadow({{mode:'open'}});
            const region=document.createElement('span');
            region.setAttribute('role','status');
            region.setAttribute('aria-live','polite');
            region.id='private-identifier';
            region.style.cssText='clip:rect(0px, 0px, 0px, 0px); width:1px; height:1px; margin:-1px; padding:0; border:0; overflow:hidden; position:absolute';
            root.append(region);
            {change};
            window.__duiTarget=host;
        "#
            )),
        );
        let report = dir.path().join("report.json");
        let (response, stderr) = run_expand(
            dir.path(),
            &dir.path().join("out.json"),
            &[
                "--execute",
                "--execution-report",
                report.to_str().expect("path"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{change}: {response} {stderr}"
        );
        let raw = read_expanded(&report);
        let host = find_element_by_tag(&raw["tree"], "section").expect("host");
        if expected == "executed" {
            assert_eq!(host["shadowBoundary"]["projection"], "empty-live-region");
            assert_eq!(host["shadowBoundary"]["region"]["live"], "polite");
            assert!(
                response["execution"].get("verification").is_none()
                    || response["execution"]["verification"].is_null(),
                "{change}: {response}"
            );
        } else {
            assert_eq!(host["shadowBoundary"]["projection"], "represented");
            assert_eq!(
                response["execution"]["verification"]["reason"], "shadow-root-unresolved",
                "{change}: {response}"
            );
        }
    }
}

#[test]
fn transient_shadow_content_cannot_borrow_a_settled_light_child_box() {
    let html = r#"<!doctype html><html><head><style>body{margin:0}div{height:20px;width:75px}</style></head><body><main><div></div></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    let script = r#"
const host = document.querySelector('main');
const light = host.firstChild;
const root = host.attachShadow({mode:'open'});
root.textContent='No slot yet';
host.dataset.borrowed=String(light.getBoundingClientRect().width === 75);
root.replaceChildren(document.createElement('slot'));
"#;
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_document_app_fixture(root, html, html, script, &[]);
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("report")],
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("html");
    assert!(
        document.contains("data-borrowed=\"false\""),
        "{document} {response} {stderr}"
    );
}

#[test]
fn shadow_projection_is_bound_to_the_selected_virtual_time() {
    let dir = tempfile::tempdir().expect("dir");
    write_fixture(
        dir.path(),
        &runtime_style_script(
            r#"
        const host=document.createElement('div');
        host.innerHTML='First<span>Second</span>';
        const root=host.attachShadow({mode:'open'});
        root.append(document.createElement('slot'));
        setTimeout(()=>root.textContent='Different',3000);
        setTimeout(()=>root.append(document.createElement('b')),6000);
        window.__duiTarget=host;
    "#,
        ),
    );
    for time in ["500", "3000", "6000"] {
        let out = dir.path().join(format!("time-{time}.json"));
        let (response, stderr) =
            run_expand(dir.path(), &out, &["--execute", "--execute-time-ms", time]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{time} {response} {stderr}"
        );
        if time == "6000" {
            assert_eq!(
                response["execution"]["verification"]["reason"], "shadow-root-unresolved",
                "{response}"
            );
        } else if time == "500" {
            let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            assert_eq!(
                expanded_text(find_element_by_tag(&tree, "main").expect("main")),
                "FirstSecond"
            );
            assert!(
                response["execution"].get("verification").is_none()
                    || response["execution"]["verification"].is_null(),
                "{response}"
            );
        } else {
            assert_ne!(
                response["execution"]["verification"]["reason"], "shadow-root-unresolved",
                "{response}"
            );
            let tree = expanded_root(&out, "src/routes/login.tsx#LoginCard");
            let host = element_with_shadow_root(&tree).expect("host");
            assert_eq!(
                expanded_text(&host["shadowRoot"]["children"][0]),
                "Different"
            );
        }
    }
}

#[test]
fn a_shadow_tree_of_text_is_drawn_and_no_rule_of_the_page_reaches_into_it() {
    let tree = "root.innerHTML='<span part=root class=time>2 hours ago</span>'";
    let page = "sheet.textContent='span,.time{color:rgb(1,2,3)}section{color:rgb(4,5,6)}'";
    let parts = "sheet.textContent='::part(root){color:rgb(1,2,3)}'";
    for (change, is_drawn) in [
        (format!("{tree};{page}"), true),
        (format!("{tree};{parts}"), false),
        (
            format!("{tree};sheet.textContent='::PART(root){{color:red}}'"),
            false,
        ),
        (
            format!("{tree};sheet.textContent='section::PaRt(root){{display:none}}'"),
            false,
        ),
        (format!("{tree};root.firstChild.style.color='red'"), false),
        (
            format!("{tree};root.append(document.createElement('slot'))"),
            false,
        ),
        (
            format!("{tree};root.adoptedStyleSheets=[new CSSStyleSheet()]"),
            false,
        ),
        ("root.innerHTML='<b>2 hours ago</b>'".to_owned(), false),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_fixture(
            dir.path(),
            &runtime_style_script(&format!(
                "const host=document.createElement('section');const root=host.attachShadow({{mode:'open'}});const sheet=document.createElement('style');document.head.append(sheet);{change};window.__duiTarget=host;"
            )),
        );
        let out = dir.path().join("out.json");
        let (response, stderr) = run_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{change}: {response} {stderr}"
        );
        let reason = &response["execution"]["verification"]["reason"];
        assert_eq!(
            reason != "shadow-root-unresolved",
            is_drawn,
            "{change}: {response}"
        );
        let root = expanded_root(&out, "src/routes/login.tsx#LoginCard");
        let host = element_with_shadow_root(&root).expect("host");
        // The picture and its notice read the finished model.
        let node: Node = serde_json::from_value(host.clone()).expect("node");
        assert_eq!(node.has_generated_boxes(), is_drawn, "{change}: {host}");
        if is_drawn {
            let inner = &host["shadowRoot"]["children"][0];
            assert!(style_entries(inner, "color").is_empty(), "{inner}");
            assert!(!style_entries(host, "color").is_empty(), "{host}");
        }
    }
}

#[test]
fn static_document_closed_shadow_on_shipped_host_is_not_light_dom_evidence() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        "document.body.attachShadow({mode:'closed'}).textContent='replacement'",
        r#"<script src="./site.js"></script>"#,
    );
    let (response, stderr) =
        run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"], "shadow-root-unresolved",
        "{response}"
    );
}

fn element_with_shadow_root(node: &Value) -> Option<&Value> {
    if node.get("shadowRoot").is_some_and(|root| !root.is_null()) {
        return Some(node);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(element_with_shadow_root)
}

fn element_with_literal_prop_including_shadow<'a>(
    node: &'a Value,
    name: &str,
    value: &str,
) -> Option<&'a Value> {
    if literal_prop(node, name) == Some(value) {
        return Some(node);
    }
    if let Some(child) = node
        .get("shadowRoot")
        .and_then(|root| root.get("children"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| element_with_literal_prop_including_shadow(child, name, value))
    {
        return Some(child);
    }
    node.get("children")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find_map(|child| element_with_literal_prop_including_shadow(child, name, value))
}

/// Lit leaves comments in each of its roots, and they are no part of what is shown.
#[test]
fn a_comment_beside_or_inside_a_shadow_tree_does_not_drop_the_page() {
    let roots = [
        // Before, between and inside elements, and in a nested root.
        (
            "represented",
            "",
            "<!--a--><b>In<!--b--></b><!--c--><i id=\"deep\"></i><slot></slot>",
        ),
        // The only element of the root is a slot.
        ("default-slot", "", "<!--a--><slot></slot>"),
        // The comment is a child of the host.
        (
            "represented",
            "main.prepend(document.createComment('light'));",
            "<slot></slot>",
        ),
        // A script can also leave a processing instruction or an empty text.
        (
            "represented",
            "root.append(document.createProcessingInstruction('x', 'y'), '');",
            "<slot></slot>",
        ),
    ];
    for (projection, script, markup) in roots {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                "const main=document.querySelector('main');const root=main.attachShadow({{mode:'open'}});
                root.innerHTML='{markup}';{script}
                const deep=root.querySelector('#deep');
                if(deep){{deep.id='';const span=document.createElement('span');deep.replaceWith(span);span.attachShadow({{mode:'open'}}).innerHTML='<!--d--><u>Deep</u>';}}"
            ),
            r#"<script src="./site.js"></script>"#,
        );
        let out = dir.path().join("out.json");
        let report = dir.path().join("report.json");
        let path = report.to_str().expect("path");
        let extra = ["--execute", "--execution-report", path];
        let (response, stderr) = run_static_expand(dir.path(), &out, &extra);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{markup} {script}: {response} {stderr}"
        );
        let raw = read_expanded(&report);
        let main = find_element_by_tag(&raw["tree"], "main").expect("main");
        assert_eq!(main["shadowBoundary"]["projection"], projection, "{markup}");
        let root = expanded_root(&out, "index.html#document");
        let main = find_element_by_tag(&root, "main").expect("expanded main");
        let shown = main["shadowRoot"].to_string();
        assert_eq!(shown.contains("Deep"), markup.contains("deep"), "{shown}");
        assert!(expanded_element_by_id(&root, "tab").is_some());
    }
}
