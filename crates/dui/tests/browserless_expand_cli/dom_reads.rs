//! DOM behaviour of executed scripts: text accessors, ranges, vector factories and events.

use crate::expanded::{expanded_element_text, expanded_text, expanded_text_by_id, report_json};
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};
use crate::runtime_fixture::{runtime_target_prop, runtime_target_script};
use serde_json::{Value, json};
use std::fs;

#[test]
fn live_range_reads_preserve_the_document_but_taint_verification() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const panel = document.body.appendChild(document.createElement('main'));
panel.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
panel.id = 'range-target';
panel.textContent = 'Measuring';
const range = document.createRange();
range.selectNodeContents(panel.firstChild);
const rect = range.getClientRects().item(0);
panel.textContent = Number.isNaN(rect.width) ? 'Unresolved' : 'Measured';
"#,
    );
    let out = directory.path().join("out.json");
    let (response, error) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{error} {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert_eq!(
        expanded_element_text(&model["components"][0]["root"], "range-target")
            .map(expanded_text)
            .as_deref(),
        Some("Unresolved")
    );
}

#[test]
fn script_animations_keep_the_executed_document_and_mark_it_unverified() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const panel = document.body.appendChild(document.createElement('main'));
panel.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
panel.id = 'effect-target';
panel.textContent = 'Starting';
panel.animate([{opacity:0},{opacity:1}],250).finished.then(() => panel.textContent = 'Mounted');
"#,
    );
    let out = directory.path().join("out.json");
    let (response, error) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{error} {response}"
    );
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "script-animation-unverified"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert_eq!(
        expanded_element_text(&model["components"][0]["root"], "effect-target")
            .map(expanded_text)
            .as_deref(),
        Some("Mounted")
    );
}

#[test]
fn detached_svg_factories_transform_points_without_layout_reads() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const svg=document.createElementNS('http://www.w3.org/2000/svg','svg');
const matrix=svg.createSVGMatrix();
const point=svg.createSVGPoint();
point.x='4'; point.y=5;
matrix.e=3; matrix.f=-2;
const scaled=matrix.multiply(svg.createSVGMatrix().scale(2,3));
const mapped=point.matrixTransform(scaled);
const original=mapped.matrixTransform(scaled.inverse());
const independent=svg.createSVGPoint();
const results=[matrix instanceof DOMMatrix, svg.createSVGMatrix().isIdentity,
 point instanceof DOMPoint, mapped instanceof DOMPointReadOnly, point.x===4,
 independent.x===0, independent.w===1, mapped.x===11, mapped.y===13,
 original.x===4, Math.abs(original.y-5)<1e-9,
 DOMPoint.fromPoint(point).matrixTransform(matrix).x===7,
 matrix.transformPoint({x:4,y:5,w:0}).x===4];
const main=document.body.appendChild(document.createElement('main'));
main.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
main.textContent=results.every(Boolean)?'factories passed':results.join(',');
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let html = report["html"].as_str().expect("html");
    assert!(html.contains("factories passed"), "{html}");
    assert_eq!(report["measurementReads"]["count"], 0);
}

#[test]
fn executed_dom_preserves_whitespace_only_text_nodes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.id = 'whitespace-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.appendChild(document.createTextNode('캡처 후 미검증'));
main.appendChild(document.createTextNode(' '));
main.appendChild(document.createTextNode('2'));
document.body.appendChild(main);
"#,
    );
    let out = directory.path().join("executed-whitespace.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(response["execution"]["status"], "executed");
    let expanded = fs::read_to_string(&out).expect("expanded output");
    assert_eq!(
        expanded_text_by_id(
            &expanded,
            "src/routes/login.tsx#LoginCard",
            "whitespace-card"
        )
        .as_deref(),
        Some("캡처 후 미검증 2"),
        "{expanded}"
    );
}

#[test]
fn inner_text_setter_replaces_children_with_spec_line_breaks() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const structure = (host) => [...host.childNodes]
  .map((node) => node.nodeType === 3 ? 'text:' + node.data : node.localName)
  .join('|');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const plain = document.createElement('div');
plain.id = 'plain-target';
const bold = document.createElement('b');
bold.textContent = 'old content';
plain.appendChild(bold);
main.appendChild(plain);
const breaks = document.createElement('div');
breaks.id = 'break-target';
main.appendChild(breaks);
const plainReport = document.createElement('output');
plainReport.id = 'plain-structure';
const breakReport = document.createElement('output');
breakReport.id = 'break-structure';
main.append(plainReport, breakReport);
document.body.appendChild(main);
plain.innerText = 'replacement text';
breaks.innerText = 'alpha\nbeta\r\ngamma\rdelta';
plainReport.textContent = structure(plain);
breakReport.textContent = structure(breaks);
"#,
    );
    let out = directory.path().join("out.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    let root = &model["components"][0]["root"];
    assert_eq!(
        expanded_element_text(root, "plain-structure")
            .map(expanded_text)
            .as_deref(),
        Some("text:replacement text"),
    );
    assert_eq!(
        expanded_element_text(root, "break-structure")
            .map(expanded_text)
            .as_deref(),
        Some("text:alpha|br|text:beta|br|text:gamma|br|text:delta"),
    );
    // The replaced children are gone from the executed tree itself.
    assert_eq!(
        expanded_element_text(root, "plain-target")
            .map(expanded_text)
            .as_deref(),
        Some("replacement text"),
    );
}

#[test]
fn outer_text_replaces_the_element_and_merges_adjacent_text_nodes() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const structure = (host) => [...host.childNodes]
  .map((node) => node.nodeType === 3 ? 'text:' + node.data : node.localName)
  .join('|');
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const host = document.createElement('div');
host.id = 'outer-host';
host.appendChild(document.createTextNode('before'));
const target = document.createElement('span');
target.textContent = 'old';
host.appendChild(target);
host.appendChild(document.createTextNode('after'));
main.appendChild(host);
const report = document.createElement('output');
report.id = 'outer-structure';
main.appendChild(report);
document.body.appendChild(main);
target.outerText = 'mid\nlines';
report.textContent = structure(host) + ':' + !host.contains(target);
"#,
    );
    let out = directory.path().join("out.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert_eq!(
        expanded_element_text(&model["components"][0]["root"], "outer-structure")
            .map(expanded_text)
            .as_deref(),
        Some("text:beforemid|br|text:linesafter:true"),
    );
}

#[test]
fn inner_text_getter_answers_proven_cases_and_marks_rendered_reads_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const visible = document.createElement('div');
visible.textContent = 'visible text';
main.appendChild(visible);
const detachedReport = document.createElement('output');
detachedReport.id = 'detached-result';
main.appendChild(detachedReport);
const visibleReport = document.createElement('output');
visibleReport.id = 'visible-result';
main.appendChild(visibleReport);
document.body.appendChild(main);
const detached = document.createElement('div');
const inner = document.createElement('span');
inner.textContent = 'inside';
detached.appendChild(document.createTextNode('a'));
detached.appendChild(inner);
detachedReport.textContent = detached.innerText;
visibleReport.textContent = visible.innerText;
"#,
    );
    let out = directory.path().join("out.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    // The rendered read is an unresolved layout read, never a textContent stand-in.
    assert_eq!(
        response["execution"]["verification"]["reason"],
        "layout-read-unknown"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    let root = &model["components"][0]["root"];
    assert_eq!(
        expanded_element_text(root, "detached-result")
            .map(expanded_text)
            .as_deref(),
        Some("ainside"),
    );
    assert_eq!(
        expanded_element_text(root, "visible-result")
            .map(expanded_text)
            .as_deref(),
        Some(""),
    );
}

#[test]
fn inner_text_getter_answers_hidden_elements_once_layout_proves_no_box() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const hidden = document.createElement('div');
hidden.style.display = 'none';
const inner = document.createElement('span');
inner.textContent = 'hidden text';
hidden.appendChild(inner);
main.appendChild(hidden);
const report = document.createElement('output');
report.id = 'hidden-result';
main.appendChild(report);
document.body.appendChild(main);
report.textContent = hidden.innerText;
"#,
    );
    let out = directory.path().join("out.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    // Once feedback proves the element has no box, the answer is exact and untainted.
    assert!(
        response["execution"].get("verification").is_none()
            || response["execution"]["verification"].is_null(),
        "{response}"
    );
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert_eq!(
        expanded_element_text(&model["components"][0]["root"], "hidden-result")
            .map(expanded_text)
            .as_deref(),
        Some("hidden text"),
    );
}

#[test]
fn unimplemented_accessor_writes_are_recorded_in_missing_browser_apis() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const span = document.createElement('span');
span.textContent = 'content';
main.appendChild(span);
document.body.appendChild(main);
span.inert = true;
span.spellcheck = true;
span.innerText = 'implemented';
span.accessKey = 'k';
span.title = 'reflected';
const observer = new IntersectionObserver(() => {}, { root: span, threshold: 0.5 });
observer.observe(span);
const echo = document.createElement('output');
echo.id = 'accessor-echo';
echo.textContent = [
  `inert=${span.inert}/${span.hasAttribute('inert')}/${Object.hasOwn(span, 'inert')}`,
  `expando=${Object.hasOwn(span, 'spellcheck')}`,
  `root=${observer.root === span} margin=${observer.rootMargin} len=${observer.thresholds.length}`,
].join(' ');
main.appendChild(echo);
"#,
    );
    let out = directory.path().join("out.json");
    let report = directory.path().join("report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report.to_str().expect("report path"),
        ],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let info: Value =
        serde_json::from_slice(&fs::read(report).expect("report")).expect("report json");
    let missing: Vec<&str> = info["missingBrowserApis"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        missing.contains(&"HTMLElement.spellcheck"),
        "spellcheck write must be recorded: {missing:?}"
    );
    for forbidden in [
        "HTMLElement.inert",
        "HTMLElement.innerText",
        "HTMLElement.accessKey",
        "HTMLElement.title",
    ] {
        assert!(
            !missing.contains(&forbidden),
            "{forbidden} is implemented and must not be recorded: {missing:?}"
        );
    }
    let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
    assert!(
        expanded_text(&model["components"][0]["root"]).contains("implemented"),
        "the implemented innerText setter still applies"
    );
    let echo = expanded_element_text(&model["components"][0]["root"], "accessor-echo")
        .map(expanded_text)
        .expect("accessor echo element");
    assert_eq!(
        echo, "inert=true/true/false expando=true root=true margin=0px 0px 0px 0px len=1",
        "inert reflects its attribute and only the missing setter creates an own property"
    );
    for forbidden in [
        "IntersectionObserver.root",
        "IntersectionObserver.rootMargin",
        "IntersectionObserver.thresholds",
    ] {
        assert!(
            !missing.contains(&forbidden),
            "{forbidden} is established by the runtime implementation, not by application code: {missing:?}"
        );
    }
}

#[test]
fn viewport_scroll_fires_at_the_document_and_bubbles_to_the_window() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        &runtime_target_script(
            r#"
window.addEventListener('scroll', (event) => {
  target.setAttribute('data-scroll-target', event.target === document ? 'document' : String(event.target));
  target.setAttribute('data-scroll-contains', String(typeof event.target.contains));
}, { capture: true });
window.scrollTo(0, 10);
"#,
        ),
    );
    let out = directory.path().join("viewport-scroll.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    assert_eq!(
        runtime_target_prop(&out, "data-scroll-target").as_deref(),
        Some("document")
    );
    assert_eq!(
        runtime_target_prop(&out, "data-scroll-contains").as_deref(),
        Some("function")
    );
}

#[test]
fn a_run_with_values_no_seed_reaches_is_unverified() {
    for (algorithm, unseeded) in [
        ("{name:'ECDSA',namedCurve:'P-256'}", json!(null)),
        (
            "{name:'RSA-PSS',modulusLength:1032,publicExponent:new Uint8Array([1,0,1]),hash:'SHA-256'}",
            json!(["RSA-PSS generateKey"]),
        ),
    ] {
        let directory = tempfile::tempdir().expect("tempdir");
        write_fixture(
            directory.path(),
            &format!(
                r#"
const panel = document.body.appendChild(document.createElement('main'));
panel.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
crypto.subtle.generateKey({algorithm}, true, ['sign','verify']).then(() => panel.textContent = 'Mounted');
"#
            ),
        );
        let out = directory.path().join("out.json");
        let (response, error) = run_expand(directory.path(), &out, &["--execute"]);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{error} {response}"
        );
        assert_eq!(
            response["execution"]["verification"]["reason"].as_str(),
            unseeded.is_array().then_some("random-values-unseeded"),
            "{algorithm} {response}"
        );
        let model: Value = serde_json::from_slice(&fs::read(out).expect("output")).expect("model");
        assert_eq!(
            model["executedDocument"]["determinism"]["unseeded"],
            unseeded
        );
    }
}
