//! What becomes of the elements that scripts add to a static document.

use crate::expanded::{
    collect_elements_by_tag, expanded_element_by_id, expanded_root, expanded_text,
    find_element_by_class, find_element_by_tag, read_expanded,
};
use crate::fixture::{
    run_static_expand, run_static_expand_component, write_static_fixture,
    write_static_heading_fixture_with_head,
};
use serde_json::Value;

const ADDED_IN: &str = "data-dui-added-in";

struct Executed {
    response: Value,
    report: Value,
    root: Value,
}

/// The page that comes out when `script` runs in a document with `markup` in its body.
fn executed(script: &str, markup: &str) -> Executed {
    let dir = tempfile::tempdir().expect("directory");
    let body = format!(r#"{markup}<script src="./site.js"></script>"#);
    write_static_fixture(dir.path(), script, &body);
    let (out, report) = (dir.path().join("out.json"), dir.path().join("report.json"));
    let arguments = [
        "--execute",
        "--execution-report",
        report.to_str().expect("report"),
    ];
    let (response, stderr) = run_static_expand(dir.path(), &out, &arguments);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{script}: {response} {stderr}"
    );
    Executed {
        response,
        report: read_expanded(&report),
        root: expanded_root(&out, "index.html#document"),
    }
}

#[test]
fn an_added_element_is_marked_with_the_shipped_one_around_it() {
    let page = executed(
        r#"const panel = document.getElementById('panel');
           panel.innerHTML = '<p class="label">Total <strong>42</strong></p>';
           panel.querySelector('strong').setAttribute('data-dui-added-in', 'forged');
           document.querySelector('main').setAttribute('data-dui-added-in', 'forged');"#,
        r#"<div id="panel"></div>"#,
    );
    let raw = find_element_by_tag(&page.report["tree"], "strong").expect("strong");
    assert!(raw["shippedXpath"].is_null());
    assert_eq!(raw["provenance"]["runtimeOwner"], "/html[1]/body[1]/div[1]");
    let panel = expanded_element_by_id(&page.root, "panel").expect("panel");
    let added = find_element_by_tag(panel, "strong").expect("added");
    assert_eq!(expanded_text(added), "42");
    assert_eq!(
        added["props"]["data-dui-provenance"]["value"],
        "runtime-created"
    );
    // The place of the panel is not its own place.
    let place = added["props"][ADDED_IN]["value"].as_str().expect("place");
    assert!(place.starts_with("index.html:1:"), "{place}");
    assert_eq!(added["location"]["file"], "browserless-dom.json");
    let main = find_element_by_tag(&page.root, "main").expect("main");
    for shipped in [panel, main] {
        assert!(shipped["props"].get(ADDED_IN).is_none(), "{shipped}");
        assert_eq!(
            shipped["props"]["data-dui-provenance"]["value"],
            "static-html-document"
        );
    }
    assert_eq!(page.report["secondRun"]["same"], true);
    assert!(page.response["execution"]["verification"].is_null());
}

#[test]
fn a_script_may_change_a_static_document_as_it_likes() {
    const ICON: &str = "const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg');svg.append(document.createElementNS(ns,'path'));";
    // (script, tag of an element that it adds)
    for (script, tag) in [
        (
            "const b=document.querySelector('p');b.replaceWith(b.cloneNode(true));",
            "p",
        ),
        (
            "const d=document.createElement('div');d.innerHTML='<b>new</b>';document.body.append(d);",
            "b",
        ),
        (
            "document.querySelector('p').innerHTML='<em>Replacement</em>';",
            "em",
        ),
        (
            "document.querySelector('p').append(Object.assign(document.createElement('input'),{value:'1'}));",
            "input",
        ),
        (
            "const a=document.createElement('a');a.href='/elsewhere';a.textContent='Go';a.onclick=()=>1;document.body.prepend(a);",
            "a",
        ),
        (
            "const l=document.createElement('link');l.rel='prefetch';l.href='/other.html';document.head.append(l);",
            "link",
        ),
        (
            "const s=document.createElement('script');s.type='application/json';document.head.append(s);",
            "script",
        ),
        (
            "const f=document.createElement('fieldset');document.querySelector('p').replaceWith(f);",
            "fieldset",
        ),
        (
            "const d=document.createElement('div');d.append(document.querySelector('main'));document.body.append(d);",
            "div",
        ),
        (
            "const d=document.createElement('div');document.body.append(d);fetch('/missing').catch(()=>{});",
            "div",
        ),
    ] {
        let page = executed(script, "<p>Shipped <i class=\"symbol\"></i></p>");
        let main = find_element_by_tag(&page.report["tree"], "main").expect("main");
        assert_eq!(main["shippedXpath"], "/html[1]/body[1]/main[1]", "{script}");
        // The drawn tree leaves out what only the head holds.
        let elements = collect_elements_by_tag(&page.report["tree"], tag);
        assert!(
            elements
                .iter()
                .any(|node| node["provenance"]["runtimeOnly"] == true),
            "{script} {elements:?}"
        );
        assert_eq!(page.report["secondRun"]["same"], true, "{script}");
    }
    let page = executed(
        &format!("{ICON}document.querySelector('i').replaceWith(svg)"),
        "<p class=\"owner\">Shipped <i class=\"symbol\"></i></p>",
    );
    let owner = find_element_by_class(&page.root, "owner").expect("owner");
    assert!(find_element_by_tag(owner, "i").is_none());
    for tag in ["svg", "path"] {
        let part = find_element_by_tag(owner, tag).expect("part of the icon");
        assert!(part["props"].get(ADDED_IN).is_some(), "{part}");
    }
}

#[test]
fn a_document_that_its_scripts_leave_alone_runs_once() {
    let page = executed(
        "document.querySelector('p').className='seen'",
        "<p>Shipped</p>",
    );
    assert!(page.report.get("secondRun").is_none());
    assert!(!page.root.to_string().contains(ADDED_IN));
}

#[test]
fn a_page_that_comes_out_otherwise_the_second_time_says_what_differs() {
    // No seed reaches an RSA key of this length: its primes come from the system.
    let page = executed(
        r#"const note = document.createElement('p');
           note.id = 'key';
           document.body.append(note);
           crypto.subtle.generateKey(
             { name: 'RSA-PSS', modulusLength: 1032, publicExponent: new Uint8Array([1, 0, 1]), hash: 'SHA-256' },
             true, ['sign', 'verify'],
           ).then((pair) => crypto.subtle.exportKey('jwk', pair.publicKey))
            .then((key) => { note.textContent = key.n; });"#,
        "",
    );
    let second = &page.report["secondRun"];
    assert_eq!(second["same"], false, "{second}");
    assert_eq!(
        second["difference"],
        "/html[1]/body[1]/p[1] has another text"
    );
    assert_eq!(
        page.response["execution"]["verification"]["status"],
        "unverified"
    );
}

#[test]
fn a_static_document_keeps_its_elements_beside_those_that_its_scripts_add() {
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
    assert_eq!(counts["connectedGeneratedCount"], 10, "{counts}");
    assert_eq!(counts["addedElementCount"], 16, "{counts}");
    assert_eq!(counts["reinsertedElementCount"], 6, "{counts}");
    assert_eq!(counts["removedElementCount"], 8, "{counts}");
    assert_eq!(counts["detachedShippedElementCount"], 0, "{counts}");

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
