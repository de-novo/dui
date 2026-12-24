//! What scripts may add to a static document without losing its proof.

use crate::expanded::{
    collect_elements_by_tag, expanded_element_by_id, expanded_root, expanded_text,
    find_element_by_class, find_element_by_tag, read_expanded, style_entries,
};
use crate::fixture::{
    run_static_expand, run_static_expand_component, write_static_fixture,
    write_static_heading_fixture_with_head,
};
use serde_json::Value;
use std::fs;

#[test]
fn static_document_accepts_runtime_resource_hint_links_in_head_only() {
    const LEAF: &str = "const d=document.createElement('div');d.setAttribute('style','width:1px');document.body.append(d);";
    // (script, status, resource hints, runtime-only leaves)
    for (script, expected, hints, leaves) in [
        (
            "const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/other.html');document.head.append(l);".to_owned(),
            "executed",
            1,
            0,
        ),
        (
            "const l=document.createElement('link');l.rel='Preconnect dns-prefetch';l.setAttribute('href','https://cdn.example');l.setAttribute('crossorigin','');document.head.append(l);".to_owned(),
            "executed",
            1,
            0,
        ),
        (
            format!("const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/examples.html');document.head.append(l);{LEAF}"),
            "executed",
            1,
            1,
        ),
        (
            "const l=document.createElement('link');l.rel='prefetch stylesheet';l.setAttribute('href','/other.css');document.head.append(l);".to_owned(),
            "execution-failed",
            0,
            0,
        ),
        (
            "const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/other.html');l.media='print';document.head.append(l);".to_owned(),
            "execution-failed",
            0,
            0,
        ),
        (
            "const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/other.html');document.body.append(l);".to_owned(),
            "execution-failed",
            0,
            0,
        ),
        // A pending hint request still leaves other runtime additions unproven.
        (
            format!("const l=document.createElement('link');l.rel='prefetch';l.setAttribute('href','/other.html');document.head.append(l);{LEAF}"),
            "execution-failed",
            0,
            0,
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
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
        assert_eq!(
            response["execution"]["status"], expected,
            "{script} {response} {stderr}"
        );
        if expected == "executed" {
            let evidence: Value =
                serde_json::from_slice(&fs::read(report).expect("report")).expect("json");
            let scripts = &evidence["documentScripts"];
            assert_eq!(scripts["runtimeResourceHintCount"], hints, "{script}");
            assert_eq!(scripts["runtimeOnlyLeafCount"], leaves, "{script}");
            // A link is never rendered, so only the drawn leaf can leave the screen unverified.
            assert_eq!(
                response["execution"]["verification"]["reason"].as_str(),
                (leaves > 0).then_some("runtime-only-document-elements"),
                "{script} {response}"
            );
            let pending = evidence["network"]["pending"].as_array().expect("pending");
            let answered = evidence["network"]["answered"].as_array().expect("answered");
            if script.contains("/other.html") {
                assert!(
                    pending.iter().any(|entry| entry["type"] == "prefetch"
                        && entry["url"].as_str().is_some_and(|url| url.ends_with("/other.html"))),
                    "{script} {evidence}"
                );
            }
            if script.contains("/examples.html") {
                assert!(pending.is_empty(), "{script} {evidence}");
                assert!(
                    answered.iter().any(|entry| entry["type"] == "prefetch"
                        && entry["source"] == "local-file"),
                    "{script} {evidence}"
                );
            }
            assert!(
                expanded_text(&expanded_root(&out, "index.html#document")).contains("Static"),
                "{script}"
            );
        }
    }
}

const ADD_ACCESSIBILITY: &str = r#"
    const group = document.createElement('nav');
    const link = document.createElement('a');
    link.href='#tab';link.textContent='Go to tab';
    group.append(link);document.body.prepend(group);
    const statusBox = document.createElement('div');
    statusBox.setAttribute('role','status');statusBox.setAttribute('aria-live','polite');
    document.body.append(statusBox);
"#;

#[test]
fn static_document_keeps_runtime_fragment_navigation_and_live_status_without_source_claims() {
    let dir = tempfile::tempdir().expect("directory");
    write_static_fixture(
        dir.path(),
        ADD_ACCESSIBILITY,
        r#"<style>#tab{width:27px}</style><script src="./site.js"></script>"#,
    );
    let out = dir.path().join("out.json");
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
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    assert_eq!(
        response["execution"]["verification"]["status"],
        "unverified"
    );
    assert_eq!(raw["documentScripts"]["runtimeAccessibilityCount"], 3);
    let root = expanded_root(&out, "index.html#document");
    let nav = find_element_by_tag(&root, "nav").expect("nav");
    let link = find_element_by_tag(nav, "a").expect("runtime link");
    assert_eq!(expanded_text(link), "Go to tab");
    assert_eq!(link["location"]["file"], "browserless-dom.json");
    let original = find_element_by_tag(&root, "button").expect("button");
    // Static extraction marks attributes opaque when scripts can change them.
    // The worker can prove identity without attributing runtime CSS to HTML.
    let button = find_element_by_tag(&raw["tree"], "button").expect("shipped button");
    assert_eq!(button["shippedXpath"], "/html[1]/body[1]/main[1]/button[1]");
    let generated = find_element_by_tag(&raw["tree"], "nav").expect("generated nav");
    assert!(generated["shippedXpath"].is_null());
    assert_eq!(generated["provenance"]["runtimeOnly"], true);
    assert_eq!(button["provenance"]["label"], "static-html-document");
    assert!(
        style_entries(original, "marginTop")
            .iter()
            .any(|d| d["value"]["value"].as_f64() == Some(10.0)
                && d["from"]["location"]["file"] == "browserless-dom.json"),
        "{original}"
    );
    assert_eq!(
        find_element_by_tag(&root, "div").expect("status")["props"]["role"]["value"],
        "status"
    );
}

#[test]
fn static_document_accessibility_metadata_cannot_authorize_other_additions() {
    for edit in [
        "link.href='/elsewhere#tab'",
        "link.setAttribute('target','_blank')",
        "link.setAttribute('onclick','return false')",
        "link.setAttribute('data-dui-component','forged')",
        "group.append(document.createElement('button'))",
        "group.append(document.querySelector('main a'))",
        "group.append(link.cloneNode(true))",
        "group.append('other content')",
        "statusBox.textContent='new content'",
        "statusBox.attachShadow({mode:'closed'})",
        "document.querySelector('main').remove()",
        "fetch('/missing').catch(()=>{})",
    ] {
        let dir = tempfile::tempdir().expect("directory");
        write_static_fixture(
            dir.path(),
            &format!("{ADD_ACCESSIBILITY}{edit}"),
            r#"<script src="./site.js"></script>"#,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{edit}: {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
    }
}

#[test]
fn static_document_standard_additive_mutations_keep_execution_proof() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_heading_fixture_with_head(
        dir.path(),
        r#"const progressContainer = document.createElement('div');
progressContainer.className = 'progress-container';
const progressBar = document.createElement('div');
progressBar.className = 'progress-bar';
progressBar.id = 'progress-value';
progressContainer.appendChild(progressBar);
document.body.appendChild(progressContainer);

for (const heading of document.querySelectorAll('#article h2')) {
  heading.classList.add('group');
  const link = document.createElement('a');
  link.className = 'heading-link';
  link.href = `#${heading.id}`;
  const span = document.createElement('span');
  span.ariaHidden = 'true';
  span.textContent = '#';
  link.appendChild(span);
  heading.appendChild(link);
}

for (const codeBlock of document.querySelectorAll('pre')) {
  const copyButton = document.createElement('button');
  copyButton.className = 'copy-code';
  copyButton.innerHTML = 'Copy';
  codeBlock.setAttribute('tabindex', '0');
  codeBlock.appendChild(copyButton);

  const wrapper = document.createElement('div');
  wrapper.style.position = 'relative';
  codeBlock.parentNode.insertBefore(wrapper, codeBlock);
  wrapper.appendChild(codeBlock);
}

document.documentElement.setAttribute('data-theme', 'light');
document.documentElement.classList.toggle('dark', false);
document.querySelector("meta[name='theme-color']")?.setAttribute('content', 'rgb(255, 255, 255)');"#,
        r#"<article id="article"><h1>Generated post</h1><h2 id="section-1">Section 1</h2><p>Copied text 1.</p><pre><code><span>const one = 1;</span></code></pre><h2 id="section-2">Section 2</h2><p>Copied text 2.</p><pre><code><span>const two = 2;</span></code></pre></article><script src="./site.js"></script>"#,
        "<h1>Example page</h1>",
        r#"<meta name="theme-color" content="white">"#,
    );
    let out = dir.path().join("out.json");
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
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    let counts = &raw["documentScripts"];
    assert_eq!(counts["unprovenMutationCount"], 0, "{counts}");
    assert_eq!(counts["connectedGeneratedCount"], 10, "{counts}");
    assert_eq!(counts["runtimeContainerCount"], 10, "{counts}");
    assert_eq!(counts["addedElementCount"], 16, "{counts}");
    assert_eq!(counts["reinsertedElementCount"], 6, "{counts}");
    assert_eq!(counts["removedElementCount"], 8, "{counts}");
    assert_eq!(counts["detachedShippedElementCount"], 0, "{counts}");
    assert_eq!(counts["reinsertedGeneratedElementCount"], 0, "{counts}");

    let site_out = dir.path().join("site-out.json");
    let site_report = dir.path().join("site-report.json");
    let (site_response, site_stderr) = run_static_expand_component(
        dir.path(),
        "index.html#document",
        &site_out,
        &[
            "--execute",
            "--execute-root",
            dir.path().join("static-project").to_str().expect("project"),
            "--execute-site-prefix",
            "/site/v2/",
            "--execution-report",
            site_report.to_str().expect("site report"),
        ],
    );
    let site_raw = read_expanded(&site_report);
    assert_eq!(
        site_response["execution"]["status"], "executed",
        "{site_response} {site_stderr} {}",
        site_raw["documentScripts"]
    );
    assert_eq!(
        site_raw["routing"]["documentBinding"]["retainedBody"], true,
        "{site_raw}"
    );

    let root = expanded_root(&out, "index.html#document");
    let progress = expanded_element_by_id(&root, "progress-value").expect("progress");
    assert_eq!(progress["tag"], "div");
    assert_eq!(expanded_text(progress), "");
    let article = expanded_element_by_id(&root, "article").expect("article");
    let links: Vec<&Value> = article["children"]
        .as_array()
        .expect("article children")
        .iter()
        .filter_map(|child| {
            if child["tag"] == "h2" {
                child["children"]
                    .as_array()?
                    .iter()
                    .find(|n| n["tag"] == "a")
            } else {
                None
            }
        })
        .collect();
    assert_eq!(links.len(), 2, "{article}");
    assert!(links.iter().all(|link| expanded_text(link) == "#"));
    let buttons = collect_elements_by_tag(&root, "button");
    assert!(
        buttons.iter().any(|button| expanded_text(button) == "Copy"),
        "{root}"
    );
    let pres = collect_elements_by_tag(&root, "pre");
    assert_eq!(pres.len(), 2, "{root}");
    assert!(
        pres.iter()
            .all(|pre| pre["props"]["tabindex"]["value"] == "0"),
        "{pres:?}"
    );
}

#[test]
fn static_document_additive_mutations_still_reject_replacement_unknown_provenance_and_resources() {
    for (name, extra) in [
        (
            "replacement",
            "const first=document.querySelector('pre');first.replaceWith(first.cloneNode(true));",
        ),
        (
            "unknown provenance",
            "const foreign=document.createElement('div');foreign.innerHTML='<span>unproven</span>';document.body.append(foreign);",
        ),
        (
            "unresolved resource",
            "fetch('/missing-resource').catch(()=>{})",
        ),
    ] {
        let dir = tempfile::tempdir().expect("dir");
        let script = format!(
            "const wrapper=document.createElement('div');const codeBlock=document.querySelector('pre');codeBlock.parentNode.insertBefore(wrapper,codeBlock);wrapper.appendChild(codeBlock);{extra}"
        );
        write_static_fixture(
            dir.path(),
            &script,
            r#"<article id="article"><h1>Generated post</h1><pre><code>const one = 1;</code></pre></article><script src="./site.js"></script>"#,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{name}: {response} {stderr}"
        );
        assert_eq!(
            response["execution"]["fallback"], "static-labelled",
            "{name}"
        );
    }
}

#[test]
fn static_document_preserves_runtime_container_markup_without_shipped_claims() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        r#"const panel=document.getElementById('panel');
           panel.innerHTML='<p class="label">Total <strong>42</strong></p><p><code>ok</code></p>';
           const overlay = document.createElement('div');
           overlay.className='shade';
           document.querySelector('main').append(overlay);"#,
        r#"<div id="panel"></div><script src="./site.js"></script>"#,
    );
    let out = dir.path().join("out.json");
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
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "runtime-only-document-elements"
    );
    assert_eq!(raw["documentScripts"]["runtimeContainerCount"], 5);
    let strong = find_element_by_tag(&raw["tree"], "strong").expect("strong");
    assert!(strong["shippedXpath"].is_null());
    assert_eq!(strong["provenance"]["runtimeOnly"], true);
    assert_eq!(strong["provenance"]["mechanism"], "innerHTML");
    assert_eq!(
        strong["provenance"]["runtimeOwner"],
        "/html[1]/body[1]/div[1]"
    );
    let root = expanded_root(&out, "index.html#document");
    let amount = find_element_by_tag(&root, "strong").expect("amount");
    assert_eq!(expanded_text(amount), "42");
    assert_eq!(amount["location"]["file"], "browserless-dom.json");
    assert_eq!(
        expanded_text(find_element_by_tag(&root, "code").expect("code")),
        "ok"
    );
    assert_eq!(
        expanded_text(find_element_by_tag(&root, "button").expect("button")),
        "Static"
    );
}

fn run_vector_fixture(change: &str, expected: bool) {
    let dir = tempfile::tempdir().expect("dir");
    let program = format!(
        r#"
        const old = document.querySelector('i'), owner=old.parentElement;
        const ns = 'http://www.w3.org/2000/svg';
        const svg = document.createElementNS(ns, 'svg');
        svg.setAttribute('viewBox','0 0 16 16');
        svg.setAttribute('aria-hidden','true');
        svg.setAttribute('focusable','false');
        svg.setAttribute('role','img');
        const path = document.createElementNS(ns,'path');
        path.setAttribute('fill','currentColor');
        path.setAttribute('d','M0 0L12 5L1 6Z');
        svg.append(path);
        {change}
    "#
    );
    write_static_fixture(
        dir.path(),
        &program,
        r#"<button class="vector-owner">Return <i class="symbol"></i><span>home</span></button><p>Elsewhere</p><script src="./site.js"></script>"#,
    );
    let out = dir.path().join("out.json");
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
    let raw = read_expanded(&report);
    if !expected {
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change} {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
        return;
    }
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "runtime-only-document-elements"
    );
    assert_eq!(raw["documentScripts"]["runtimeIconCount"], 1);
    let svg = find_element_by_tag(&raw["tree"], "svg").expect("svg");
    assert_eq!(
        svg["provenance"]["replaced"],
        "/html[1]/body[1]/button[1]/i[1]"
    );
    let root = expanded_root(&out, "index.html#document");
    let parent = find_element_by_class(&root, "vector-owner").expect("button");
    assert_eq!(
        parent["props"]["data-dui-provenance"]["value"],
        "static-html-document"
    );
    assert!(expanded_text(parent).contains("home"));
    for tag in ["svg", "path"] {
        let node = find_element_by_tag(parent, tag).expect("generated vector");
        assert_eq!(
            node["props"]["data-dui-provenance"]["value"],
            "runtime-created"
        );
        assert_ne!(node["id"], parent["id"]);
    }
    assert!(find_element_by_tag(parent, "i").is_none());
}

#[test]
fn decorative_vector_replacement_keeps_runtime_identity() {
    run_vector_fixture("old.replaceWith(svg)", true);
    run_vector_fixture("owner.insertBefore(svg,old);old.remove()", true);
}

#[test]
fn decorative_vector_replacement_rejects_ambiguous_or_active_subtrees() {
    for change in [
        "old.replaceWith(svg.cloneNode(true))",
        "owner.append(svg);old.remove()",
        "old.replaceWith(svg);document.querySelector('p').append(svg)",
        "old.replaceWith(svg);document.querySelector('p').remove()",
        "old.replaceWith(svg);svg.setAttribute('onclick','x()')",
        "old.replaceWith(svg);path.setAttribute('fill','url(#external)')",
        "old.replaceWith(svg);svg.setAttribute('data-dui-execution-xpath','/fake')",
        "old.replaceWith(svg);svg.setAttribute('focusable','true')",
        "old.replaceWith(svg);svg.append(document.createElementNS(ns,'use'))",
        "old.replaceWith(svg);svg.append(document.createElementNS(ns,'foreignObject'))",
        "old.replaceWith(svg);svg.firstChild.append('unaccounted')",
        "old.replaceWith(svg);fetch('/missing').catch(()=>{})",
        "old.replaceWith(svg);old.textContent='lost'",
    ] {
        run_vector_fixture(change, false);
    }
}

#[test]
fn runtime_annotations_preserve_shipped_text_and_keep_runtime_locations() {
    let dir = tempfile::tempdir().expect("dir");
    write_static_fixture(
        dir.path(),
        r#"for (const owner of document.querySelectorAll('label,legend,h2,figcaption,th')) {
          const hint = document.createElement(owner.localName === 'label' ? 'span' : 'small');
          hint.className = 'note';
          hint.textContent = ' (optional)';
          owner.append(hint);
        }"#,
        r##"<fieldset><legend>Shipping</legend><label>Name <span>here</span> <a href="#help">Help</a></label></fieldset>
        <h2>Address</h2><figure><figcaption>Map</figcaption></figure>
        <table><tr><th>City</th></tr></table><script src="./site.js"></script>"##,
    );
    let out = dir.path().join("out.json");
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
    let raw = read_expanded(&report);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr} {}",
        raw["documentScripts"]
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "runtime-only-document-elements"
    );
    assert_eq!(raw["documentScripts"]["runtimeContainerCount"], 5);
    let label = find_element_by_tag(&raw["tree"], "label").expect("label");
    let last = label["children"]
        .as_array()
        .expect("children")
        .last()
        .expect("note");
    assert_eq!(last["provenance"]["runtimeOwner"], label["shippedXpath"]);
    assert_eq!(last["provenance"]["runtimeAnnotation"], true);
    assert!(last["shippedXpath"].is_null());
    let root = expanded_root(&out, "index.html#document");
    let label = find_element_by_tag(&root, "label").expect("label");
    let text = expanded_text(label);
    assert!(
        text.contains("Name") && text.contains("Help") && text.contains("(optional)"),
        "{text}"
    );
    let hint = find_element_by_class(label, "note").expect("note");
    assert_eq!(hint["location"]["file"], "browserless-dom.json");
    assert_eq!(
        label["props"]["data-dui-provenance"]["value"],
        "static-html-document"
    );
    assert_eq!(
        hint["props"]["data-dui-provenance"]["value"],
        "runtime-created"
    );
    assert_ne!(label["id"], hint["id"]);
}

#[test]
fn runtime_annotation_rejects_replacements_ambiguous_owners_and_active_content() {
    for change in [
        "owner.firstChild.data='Edited';owner.append(hint)",
        "owner.textContent='Original';owner.append(hint)",
        "owner.prepend(hint)",
        "owner.append(hint.cloneNode(true))",
        "hint.innerHTML='<em>Other</em>';owner.append(hint)",
        "hint.setAttribute('onclick','return false');owner.append(hint)",
        "hint.setAttribute('data-dui-execution-xpath','/html[1]');owner.append(hint)",
        "owner.append(hint);hint.attachShadow({mode:'closed'})",
        "owner.append(hint);fetch('/absent').catch(()=>{})",
        "owner.append(Object.assign(document.createElement('button'),{textContent:'Go'}))",
        "owner.append(hint);document.querySelector('h2').append(hint)",
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                "const owner=document.querySelector('label'),hint=document.createElement('span');hint.textContent='Hint';{change}"
            ),
            r#"<label>Original</label><h2>Other</h2><script src="./site.js"></script>"#,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change}: {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
    }
}

#[test]
fn static_document_runtime_container_cannot_hide_changes_or_active_content() {
    for change in [
        "existing.innerHTML='<b>Replacement</b>'",
        "panel.innerHTML='<p><button>Submit</button></p>'",
        "panel.innerHTML='<p><span onclick=\"alert(1)\">Go</span></p>'",
        "panel.innerHTML='<p data-dui-execution-xpath=\"/html[1]\">Pretend</p>'",
        "panel.innerHTML='<p><img src=\"missing.png\"></p>'",
        "panel.innerHTML='<p>One</p>';panel.firstChild.attachShadow({mode:'closed'})",
        "panel.innerHTML='<p>One</p>';panel.append(panel.firstChild.cloneNode(true))",
        "panel.innerHTML='<p>One</p>';existing.append(panel.firstChild)",
        "panel.innerHTML='<p>One</p>';panel.innerHTML='<p>Two</p>'",
        "panel.innerHTML='<p>One</p>';fetch('/pending').catch(()=>{})",
        "const box=document.createElement('div');box.className='box';box.innerText='New';box.textContent='New';existing.append(box)",
        "const box=document.createElement('div');box.className='box';existing.append(box.cloneNode(true))",
        "const box=document.createElement('div');box.className='box';box.setAttribute('tabindex','0');existing.append(box)",
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                "const panel=document.getElementById('panel'),existing=document.querySelector('main');{change}"
            ),
            r#"<div id="panel"></div><script src="./site.js"></script>"#,
        );
        let (response, stderr) =
            run_static_expand(dir.path(), &dir.path().join("out.json"), &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change}: {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
    }
}

#[test]
fn static_document_runtime_leaves_cannot_prove_new_content_or_replacements() {
    for change in [
        "box.textContent='new content'",
        "box.attachShadow({mode:'closed'}).textContent='hidden from light DOM'",
        "box.attachShadow({mode:'open'}).textContent='shadow content'",
        "Promise.resolve().then(()=>box.remove())",
        "box.setAttribute('data-dui-component','pretend')",
        "document.getElementById('tab').replaceWith(box)",
        "document.body.append(box.cloneNode(true))",
        "box.append(document.createElement('script'))",
        "document.body.append(document.createElement('iframe'))",
        "const meta=document.createElement('meta');meta.httpEquiv='refresh';meta.content='0';document.head.append(meta)",
        "fetch('/unrecorded').catch(()=>{})",
    ] {
        let dir = tempfile::tempdir().expect("dir");
        write_static_fixture(
            dir.path(),
            &format!(
                "const box=document.createElement('div');box.style.width='3px';document.body.append(box);{change}"
            ),
            r#"<script src="./site.js"></script>"#,
        );
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "execution-failed",
            "{change}: {response} {stderr}"
        );
        assert_eq!(response["execution"]["fallback"], "static-labelled");
    }
}

#[test]
fn a_font_the_browser_refuses_too_is_no_unresolved_resource() {
    // (file served as the font, status)
    for (font, expected) in [("not a font", "executed"), ("", "execution-failed")] {
        let dir = tempfile::tempdir().expect("dir");
        // Without the file, the request has no answer at all.
        let name = if font.is_empty() {
            "https://fonts.example/a.woff2"
        } else {
            "/a.woff2"
        };
        write_static_fixture(
            dir.path(),
            &format!(
                "new FontFace('A', 'url({name})').load().catch(() => {{}});const d=document.createElement('div');d.setAttribute('style','width:1px');document.body.append(d);"
            ),
            r#"<script src="./site.js"></script>"#,
        );
        if !font.is_empty() {
            fs::write(dir.path().join("static-project/a.woff2"), font).expect("font");
        }
        let out = dir.path().join("out.json");
        let (response, stderr) = run_static_expand(dir.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], expected,
            "{name} {response} {stderr}"
        );
    }
}
