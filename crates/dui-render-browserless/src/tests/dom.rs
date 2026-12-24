//! DOM behavior the runtime adds or reports as missing.

use super::*;

#[test]
fn dialog_close_preserves_results_and_queues_events_only_for_open_dialogs() {
    let result = run_timer_fixture(
        r#"
const d = document.body.appendChild(document.createElement("dialog"));
const other = document.createElement("dialog");
const order = [];
d.onbeforetoggle = e => {
  order.push([e.type, e.oldState, e.newState, e.source === null, e.cancelable, d.open, d.returnValue].join('/'));
  e.preventDefault();
};
d.ontoggle = e => order.push(e.type + '/' + e.oldState + '/' + e.newState);
d.onclose = e => order.push(e.type + '/' + e.bubbles + '/' + d.returnValue);
d.close("ignored");
d.open = true;
d.close(42);
d.close("ignored again");
order.push([d.hasAttribute("open"), d.returnValue, other.returnValue === ""].join('/'));
Promise.resolve().then(() => order.push("microtask"));
setTimeout(() => { document.body.textContent = order.join("|"); }, 5);
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(
            html.contains("<body>beforetoggle/open/closed/true/false/true/|false/42/true|microtask|toggle/open/closed|close/false/42</body>"),
            "{html} {}", result["errors"]
        );
}

#[test]
fn dialog_close_rechecks_open_state_and_coalesces_only_pending_toggles() {
    let result = run_timer_fixture(
        r#"
const d = document.createElement('dialog');
const log = [];
d.returnValue = 'initial';
d.addEventListener('beforetoggle', () => d.removeAttribute('open'), {once:true});
d.addEventListener('toggle', () => log.push('toggle'));
d.addEventListener('close', () => log.push('close'));
d.open = true;
d.close('discard');
log.push(d.returnValue);
d.open = true;
d.close('kept');
d.open = true;
d.close();
log.push(d.returnValue);
setTimeout(() => { document.body.textContent = log.join('|'); }, 5);
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(
        html.contains("<body>initial|kept|close|toggle|close</body>"),
        "{html} {}",
        result["errors"]
    );
}

#[test]
fn range_geometry_is_empty_only_for_proven_detached_content() {
    let result = run_timer_fixture(
        r#"
const container = document.createElement('div');
container.textContent = 'abc';
const range = document.createRange();
range.selectNodeContents(container.firstChild);
const read = () => {
  const rects = range.getClientRects();
  return [range.getBoundingClientRect().width,rects.length,rects.item(0)?.width ?? 'empty'];
};
const rows = [read()];
document.body.append(container);
rows.push(read());
range.collapse(true);
rows.push(read());
container.remove();
range.selectNodeContents(container.firstChild);
rows.push(read());
document.body.dataset.track = rows.map(row => row.join(',')).join('|');
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(
        html.contains("0,0,empty|NaN,1,NaN|NaN,1,NaN|0,0,empty"),
        "{html}"
    );
    let reads = &result["measurementReads"];
    assert_eq!(reads["count"], 8);
    assert_eq!(reads["lookupCount"], 0);
    assert_eq!(reads["nonFiniteAnswers"]["count"], 4);
    assert_eq!(reads["reads"][0]["api"], "Range.getClientRects");
    assert_eq!(reads["reads"][1]["answer"]["width"], 0);
    assert_eq!(reads["reads"][2]["status"], "unknown");
}

#[test]
fn detached_html_metrics_use_the_live_receiver_without_requesting_layout() {
    let result = run_timer_fixture(
        r#"
const e = document.createElement('div');
e.style.cssText = 'width:120px;height:48px;padding:4px;overflow:scroll';
const read = () => [e.getBoundingClientRect().width,e.getClientRects().length,
  e.clientWidth,e.clientHeight,e.clientLeft,e.clientTop,e.offsetWidth,e.offsetHeight,
  e.offsetLeft,e.offsetTop,e.scrollWidth,e.scrollHeight];
const a = read();
document.body.append(e);
const live = e.offsetWidth;
e.remove();
const b = read();
document.createDocumentFragment().append(e);
const c = read();
document.body.append(e);
document.body.dataset.track = [a,b,c].map(row => row.every(x => x === 0)).concat(live).join(',');
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(html.contains("true,true,true,NaN"), "{html}");
    assert_eq!(result["measurementReads"]["count"], 37);
    assert_eq!(result["measurementReads"]["nonFiniteAnswers"]["count"], 1);
}

#[test]
fn detached_box_proof_excludes_shadow_trees_svg_and_foreign_documents() {
    let result = run_timer_fixture(
        r#"
const host = document.createElement('div');
const shadow = host.attachShadow({mode:'open'}).appendChild(document.createElement('span'));
const svg = document.createElementNS('http://www.w3.org/2000/svg','svg');
const foreign = document.implementation.createHTMLDocument('').createElement('div');
const connected = document.body.appendChild(document.createElement('span'));
Object.defineProperty(connected, 'isConnected', {value:false});
document.body.dataset.track = [shadow,svg,foreign,connected].map(e => e.getBoundingClientRect().width).join(',');
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(html.contains("NaN,NaN,NaN,NaN"), "{html}");
    assert_eq!(result["measurementReads"]["nonFiniteAnswers"]["count"], 4);
}

#[test]
fn svg_font_size_presentation_yields_to_css_and_tracks_mutations() {
    let result = run_timer_fixture(
        r#"
document.body.innerHTML = '<style>svg{font-size:12px}.label{font:17px sans-serif}</style><svg><text font-size="11"><tspan>sample</tspan></text></svg>';
const text = document.querySelector('text');
const child = text.firstElementChild;
const size = getComputedStyle(child);
const values = [getComputedStyle(text).fontSize, size.getPropertyValue('font-size')];
text.setAttribute('font-size', '13.5px');
values.push(size.fontSize);
text.classList.add('label');
values.push(size.fontSize);
child.setAttribute('font-size', '14');
values.push(size.fontSize);
child.style.fontSize = '19px';
values.push(size.fontSize);
child.style.removeProperty('font-size');
document.styleSheets[0].insertRule('tspan { font-size: 20px !important }', 0);
values.push(size.fontSize);
document.styleSheets[0].deleteRule(0);
values.push(size.fontSize);
child.removeAttribute('font-size');
text.classList.remove('label');
values.push(size.fontSize);
text.removeAttribute('font-size');
values.push(size.fontSize);
document.body.dataset.sizes = values.join(',');
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(
        html.contains("data-sizes=\"11px,11px,13.5px,17px,14px,19px,20px,14px,13.5px,12px\""),
        "{html}"
    );
}

#[test]
fn svg_font_size_resolves_relative_attributes_without_mutating_the_document() {
    let result = run_timer_fixture(
        r#"
document.body.innerHTML = '<svg style="font-size:12px"><text font-size="1.5em">a<tspan font-size="50%">c</tspan></text><text font-size="0">b</text><text font-size="2rem">d</text><text font-size="bogus">e</text></svg><div font-size="11">c</div>';
const before = document.body.innerHTML;
const values = [...document.querySelectorAll('text,tspan,div')].map(e => getComputedStyle(e).fontSize);
document.body.dataset.unchanged = String(before === document.body.innerHTML);
document.body.dataset.sizes = values.join(',');
"#,
    );
    let html = result["html"].as_str().expect("html");
    assert!(html.contains("data-unchanged=\"true\""), "{html}");
    assert!(
        html.contains("data-sizes=\"18px,9px,0px,32px,12px,16px\""),
        "{html}"
    );
}

#[test]
fn feature_detected_missing_browser_apis_are_reported_without_library_matching() {
    let output = run_timer_fixture(
        r#"if (typeof SharedWorker === 'undefined') {
  document.body.setAttribute('data-shared-worker', 'missing');
}
if (typeof window.MessageChannel === 'undefined') {
  document.body.setAttribute('data-message-channel', 'missing');
}
if (typeof BroadcastChannel === 'undefined') {
  document.body.setAttribute('data-broadcast-channel', 'missing');
}"#,
    );
    let missing = output["missingBrowserApis"]
        .as_array()
        .expect("missingBrowserApis");
    assert!(
        missing.iter().any(|name| name == "SharedWorker"),
        "{missing:?}"
    );
    assert!(
        !missing.iter().any(|name| name == "MessageChannel"),
        "{missing:?}"
    );
    assert!(
        !missing.iter().any(|name| name == "BroadcastChannel"),
        "{missing:?}"
    );
}

#[test]
fn missing_browser_api_diagnostics_preserve_window_feature_detection() {
    let output = run_timer_fixture(&order_recorder(
        r#"const owner = document.defaultView;
if (owner instanceof Window && owner instanceof EventTarget) mark('window');
if (!Object.hasOwn(owner, 'SharedWorker')) mark('absent');
if (!('LaunchParams' in owner)) mark('guarded');
if ('SharedWorker' in owner) new owner.SharedWorker('unexpected');
else mark('fallback');
if (owner.SharedWorker === undefined) mark('undefined');
try { SharedWorker; } catch (error) { mark(error.name); }
const element = document.createElement('div');
element.id = 'SharedWorker';
document.body.append(element);
if ('SharedWorker' in owner && owner.SharedWorker === element) mark('named');
element.remove();
owner.SharedWorker = class {};
if ('SharedWorker' in owner && new SharedWorker() instanceof owner.SharedWorker) mark('installed');"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "window;absent;guarded;fallback;undefined;ReferenceError;named;installed;",
        "{output}"
    );
    let missing = output["missingBrowserApis"]
        .as_array()
        .expect("missingBrowserApis");
    assert!(
        missing.iter().any(|name| name == "LaunchParams"),
        "{missing:?}"
    );
    assert_eq!(
        missing
            .iter()
            .filter(|name| *name == "SharedWorker")
            .count(),
        1,
        "{missing:?}"
    );
}

#[test]
fn editing_command_probes_report_absence_without_touching_the_clipboard() {
    let output = run_timer_fixture(&order_recorder(
        r#"const query = Document.prototype.queryCommandSupported;
for (const name of ['cut', 'copy', 'paste', 'undo', 'unknown']) {
  if (document.queryCommandSupported(name) === false) mark(name);
}
for (const test of [
  () => query.call({}, 'copy'),
  () => document.queryCommandSupported(),
  () => document.queryCommandSupported(Symbol()),
]) {
  try { test(); } catch (error) { if (error instanceof TypeError) mark('type'); }
}
document.queryCommandSupported({toString() { mark('converted'); return 'copy'; }});
if (!('execCommand' in document) && typeof navigator.clipboard.writeText === 'function') mark('async');"#,
    ));
    assert_eq!(
        order_attribute(&output),
        "cut;copy;paste;undo;unknown;type;type;type;converted;async;",
        "{output}"
    );
    assert_eq!(
        output["clipboard"],
        serde_json::json!({"reads": [], "writes": []})
    );
    assert!(
        output["missingBrowserApis"]
            .as_array()
            .expect("API evidence")
            .iter()
            .any(|name| name == "Document.execCommand")
    );
}
