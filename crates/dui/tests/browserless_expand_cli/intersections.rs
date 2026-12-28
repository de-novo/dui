//! Intersection observers.

use crate::document_fixture::{run_document_app_expand, write_document_app_fixture};
use crate::expanded::report_json;
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};

#[test]
fn hidden_lazy_image_intersection_is_known_not_intersecting() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const hidden = document.createElement('div');
hidden.style.display = 'none';
const image = document.createElement('img');
image.setAttribute('loading', 'lazy');
image.setAttribute('width', '160');
image.setAttribute('height', '160');
image.setAttribute('src', '/hidden.png');
hidden.appendChild(image);
root.appendChild(hidden);
document.body.appendChild(root);
"#,
    );
    let out = directory.path().join("hidden-lazy.json");
    let report = directory.path().join("hidden-lazy-report.json");
    let (response, stderr) = run_execute_with_report(directory.path(), &out, &report);
    assert_eq!(response["status"], "ok", "{stderr} {response}");
    let report = report_json(&report);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    let lazy = reads
        .iter()
        .find(|entry| entry["api"] == "lazy-image")
        .expect("lazy image read");
    assert_eq!(lazy["status"], "known", "{reads:?}");
    assert_eq!(
        report["measurementReads"]["nonFiniteAnswers"]["count"], 0,
        "{}",
        report["measurementReads"]
    );
    let image = report["images"]
        .as_array()
        .expect("images")
        .iter()
        .find(|entry| entry["loading"] == "lazy")
        .expect("lazy image evidence");
    assert_eq!(image["intersection"], "not-intersecting", "{image}");
}

#[test]
fn page_sweep_excludes_only_contents_that_cannot_escape_a_scrollport() {
    for (container, content, should_scroll) in [
        ("overflow:auto;height:100px", "height:1800px", false),
        (
            "overflow:hidden;height:100px;position:relative",
            "position:absolute;top:1600px;left:0;height:20px",
            false,
        ),
        (
            "overflow:hidden;height:100px",
            "position:absolute;top:1600px;left:0;height:20px",
            true,
        ),
        ("overflow:hidden;height:1300px", "height:2200px", true),
        ("overflow:visible;height:100px", "height:1800px", true),
    ] {
        let html = format!(
            r#"<!doctype html><html><head><style>
body{{margin:0}}section{{{container}}}div{{{content}}}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#
        );
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_document_app_fixture(
            root,
            &html,
            &html,
            r#"
const host = document.querySelector('main');
host.innerHTML = '<section><div></div></section>';
const watcher = new IntersectionObserver(() => {});
watcher.observe(host.firstChild);
document.addEventListener('scroll',()=> { host.dataset.moved='yes' });
"#,
            &[],
        );
        let path = root.join("report.json");
        let (response, stderr) = run_document_app_expand(
            root,
            "index.html#document",
            &root.join("expanded.json"),
            &["--execution-report", path.to_str().expect("path")],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let scroll = &report["viewportScrollThrough"];
        assert_eq!(
            scroll["scrolled"], should_scroll,
            "{container} {content}: {scroll}"
        );
        assert_eq!(
            report["html"]
                .as_str()
                .expect("html")
                .contains("data-moved=\"yes\""),
            should_scroll
        );
        if container.contains("1300px") {
            assert_eq!(scroll["scrollHeight"].as_f64(), Some(1300.));
        }
    }
}

#[test]
fn intersection_delivery_tracks_sorted_threshold_crossings_not_ratio_drift() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    let html = r#"<!doctype html><html><head><style>
body{margin:0}section{width:100px;height:100px}aside{height:1200px}footer{height:0}
</style></head><body><main></main><script type="module" src="/assets/index.js"></script></body></html>"#;
    write_document_app_fixture(
        root,
        html,
        html,
        r#"
const host = document.querySelector('main');
host.innerHTML = '<section></section><aside></aside><footer></footer>';
const target = host.firstChild;
const trace = [];
const thresholds = [0.75,0.25,0];
const watcher = new IntersectionObserver(([e]) => {
  trace.push((e.isIntersecting ? 'in' : 'out') + Math.round(e.intersectionRatio * 10000));
}, {threshold:thresholds});
const initial = new IntersectionObserver(([e]) => {
  host.dataset.point = String(e.isIntersecting) + '/' + e.intersectionRatio;
  initial.disconnect();
});
initial.observe(host.lastChild);
const point = new IntersectionObserver(([e]) => {
  host.dataset.edge = String(e.isIntersecting) + '/' + e.intersectionRatio;
  point.disconnect();
}, {rootMargin:'0px 0px 380px 0px'});
point.observe(host.lastChild);
for (const v of [-1,1.1,NaN]) {
  try { new IntersectionObserver(()=>{}, {threshold:v}); }
  catch (e) { host.dataset.invalid = (host.dataset.invalid || '') + e.name; }
}
watcher.observe(target);
queueMicrotask(() => {
  for (const y of [10,25,25.01,35,75,75.01,100,101,0]) window.scrollTo(0,y);
  watcher.disconnect();
  host.dataset.events = trace.join(',');
  host.dataset.sorted = watcher.thresholds.join(',');
  host.dataset.input = thresholds.join(',');
});
"#,
        &[],
    );
    let path = root.join("report.json");
    let (response, stderr) = run_document_app_expand(
        root,
        "index.html#document",
        &root.join("expanded.json"),
        &["--execution-report", path.to_str().expect("path")],
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    for expected in [
        r#"data-events="in10000,in7499,in2499,out0,in10000""#,
        r#"data-point="false/0""#,
        r#"data-edge="true/1""#,
        r#"data-invalid="RangeErrorRangeErrorTypeError""#,
        r#"data-sorted="0,0.25,0.75""#,
        r#"data-input="0.75,0.25,0""#,
    ] {
        assert!(document.contains(expected), "{expected} {document}");
    }
    let checks = &report["measurementReads"]["intersections"];
    assert_eq!(checks["checks"], 12, "{checks}");
    assert_eq!(checks["unknownChecks"], 0, "{checks}");
}

#[test]
fn intersection_registrations_discard_cancelled_callbacks_and_reset_history() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const target = host.appendChild(document.createElement('div'));
target.style.cssText = 'width:163px;height:30px';
const clone = target.cloneNode(true);
clone.style.width = '197px';
const events = [];
let phase = 'cancelled';
const watcher = new IntersectionObserver(([entry]) => {
  events.push([phase, entry.target === target ? 'original' : 'copy', entry.boundingClientRect.width].join('/'));
  host.dataset.events = events.join(',');
  if (events.length === 1) {
    watcher.disconnect();
    phase = 'restart';
    watcher.observe(target);
  } else if (events.length === 2) {
    watcher.unobserve(target);
    target.replaceWith(clone);
    phase = 'replacement';
    watcher.observe(clone);
  }
});
watcher.observe(target);
watcher.unobserve(target);
queueMicrotask(() => { phase = 'initial'; });
watcher.observe(target);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    assert!(
        document.contains("initial/original/163,restart/original/163,replacement/copy/197"),
        "{document}"
    );
    let checks = &report["measurementReads"]["intersections"];
    assert_eq!(checks["targets"], 2, "{checks}");
    assert_eq!(checks["unknownTargets"], 0);
    assert_eq!(checks["mixedTargets"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn intersection_unobserve_preserves_the_sweep_for_scroll_listeners() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.style.height='1800px';
// Trigger a layout replay independently of the cancelled observation.
host.dataset.measured = String(host.clientHeight);
let peak = 0;
window.addEventListener('scroll', () => {
  peak = Math.max(peak,scrollY);
  if (peak > 0 && scrollY === 0) host.dataset.returned = 'yes';
});
const observer = new IntersectionObserver(() => { host.dataset.late = 'yes'; });
observer.observe(host);
observer.unobserve(host);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let document = report["html"].as_str().expect("document");
    assert!(!document.contains("data-late"), "{document}");
    assert!(document.contains("data-returned"), "{document}");
}

#[test]
fn moved_observers_keep_scroll_geometry_across_late_timer_mutations() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const spacer = document.body.appendChild(document.createElement('main'));
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
const item = host.appendChild(document.createElement('div'));
item.style.cssText='width:142px;height:30px';
const section = host.appendChild(document.createElement('section'));
section.style.cssText='width:180px;height:50px';
const tail = host.appendChild(document.createElement('footer'));
tail.style.height='1300px';
new ResizeObserver(([entry]) => {
  host.dataset.values = [entry.contentRect.width,item.clientWidth].join(',');
  setTimeout(()=>{item.style.opacity = '0.8';}, 900);
}).observe(item);
const observer = new IntersectionObserver(([entry]) => {
  if (entry.isIntersecting) {
    setTimeout(()=>{section.style.opacity='0.5';}, 900);
  }
});
observer.observe(section);
setTimeout(() => spacer.remove(), 40);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert_eq!(report["layoutBridge"]["converged"], true, "{reads:?}");
    assert_eq!(
        report["viewportScrollThrough"]["scrolled"], true,
        "{reads:?}"
    );
    assert!(
        reads
            .iter()
            .any(|r| r["api"] == "clientWidth" && r["answer"] == 142),
        "{reads:?}"
    );
    assert_eq!(
        report["viewportScrollThrough"]["scrollHeight"].as_f64(),
        Some(1380.0)
    );
    assert!(report["html"].as_str().expect("html").contains("142,142"));
    let observations = reads
        .iter()
        .filter(|r| r["api"] == "IntersectionObserver")
        .collect::<Vec<_>>();
    assert!(observations.len() >= 3, "{observations:?}");
    assert!(
        observations
            .iter()
            .all(|r| r["readTime"] == true && r["answer"]["width"] == 180),
        "{observations:?}"
    );
    assert_eq!(observations[0]["answer"]["top"], 30);
    assert!(
        observations
            .iter()
            .any(|r| r["answer"]["top"].as_f64().is_some_and(|v| v < 0.0))
    );
    assert_eq!(
        observations.last().expect("return to origin")["answer"]["top"],
        30
    );
}

#[test]
fn intersection_evidence_outlives_the_sample_and_stops_at_the_selected_time() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const svg = document.createElementNS('http://www.w3.org/2000/svg','text');
svg.textContent='x';
host.appendChild(svg);
for(let i=0;i<1030;i++) svg.getComputedTextLength();
const target=host.appendChild(document.createElement('div'));
target.style.cssText='width:64px;height:32px';
const late=host.appendChild(document.createElement('div'));
late.style.cssText='width:64px;height:32px';
const cancel = new IntersectionObserver(()=>{});
// The intermediate clip is unresolved when a valid margin is applied.
// The same target without that margin still has measured evidence.
host.style.overflow = 'hidden';
cancel.observe(late);cancel.disconnect();
setTimeout(()=>{
  new IntersectionObserver(()=>{host.dataset.seen='yes'}).observe(target);
  new IntersectionObserver(()=>{}, {rootMargin:'1px'}).observe(target);
},1000);
setTimeout(()=>{new IntersectionObserver(()=>{}, {rootMargin:'1px'}).observe(late)},2000);
"#,
    );
    for (time, targets) in [("500", 0), ("1000", 1), ("2000", 2)] {
        let path = root.join("report.json");
        let (response, stderr) = run_expand(
            root,
            &root.join("expanded.json"),
            &[
                "--execute",
                "--execute-time-ms",
                time,
                "--execution-report",
                path.to_str().expect("report"),
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let report = report_json(&path);
        let reads = &report["measurementReads"];
        assert_eq!(reads["reads"].as_array().expect("rows").len(), 1024);
        if targets == 0 {
            assert!(reads.get("intersections").is_none());
            continue;
        }
        let stats = &reads["intersections"];
        assert_eq!(stats["targets"], targets, "{stats}");
        assert_eq!(stats["unknownTargets"], targets, "{stats}");
        assert_eq!(stats["mixedTargets"], 1, "{stats}");
        assert_eq!(
            stats["unknownByReason"]["margin"], stats["unknownChecks"],
            "{stats}"
        );
        assert!(stats["unknownChecks"].as_i64().expect("count") >= targets);
        assert!(
            report["html"]
                .as_str()
                .expect("html")
                .contains("data-seen=\"yes\"")
        );
    }
}

#[test]
fn intersection_evidence_groups_unproven_targets_and_roots_separately() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const uncertain = host.appendChild(document.createElement('div'));
uncertain.style.cssText='width:20px;height:20px;content-visibility:auto';
const known = host.appendChild(document.createElement('div'));
known.style.display = 'none';
const mark = () => host.dataset.wrong='yes';
new IntersectionObserver(mark).observe(uncertain);
new IntersectionObserver(mark, {root:uncertain}).observe(known);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let stats = &report["measurementReads"]["intersections"];
    assert_eq!(stats["unknownTargets"], 2, "{stats}");
    assert_eq!(stats["mixedTargets"], 0);
    assert_eq!(stats["checks"], stats["unknownChecks"]);
    let reasons = &stats["unknownByReason"];
    assert_eq!(reasons["margin"], 0);
    assert!(reasons["root"].as_u64().is_some_and(|n| n > 0), "{stats}");
    assert_eq!(reasons["root"], reasons["target"]);
    assert!(
        !report["html"]
            .as_str()
            .expect("html")
            .contains("data-wrong")
    );
}

#[test]
fn intersection_initial_batch_keeps_order_and_isolates_new_registrations() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.innerHTML='<div id="a" hidden></div><div id="b" hidden></div><div id="c" hidden></div><div id="u" style="content-visibility:auto;width:20px;height:20px"></div>';
const [a,b,c,u]=host.children;
const calls=[];
const observer=new IntersectionObserver((entries,self)=>{
  calls.push(entries.map(e=>e.target.id).join(''));
  host.dataset.calls=calls.join(',');
  self.disconnect();
  if(calls.length===1) self.observe(c);
});
observer.observe(a);
observer.disconnect();
observer.observe(a);
observer.observe(b);
observer.observe(b);
observer.observe(u);
observer.unobserve(a);
observer.observe(a);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    assert!(html.contains(r#"data-calls="ba,c""#), "{html}");
    let stats = &report["measurementReads"]["intersections"];
    assert_eq!(stats["checks"], 4, "{stats}");
    assert_eq!(stats["unknownTargets"], 1, "{stats}");
    assert_eq!(report["layoutBridge"]["converged"], true);
}
