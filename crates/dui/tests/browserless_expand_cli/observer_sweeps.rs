//! Observers that scroll through the whole page.

mod reuse;

use crate::expanded::report_json;
use crate::fixture::{run_execute_with_report, run_expand, run_expand_with_size, write_fixture};

#[test]
fn observer_sweep_proves_text_mutations_inside_fixed_contained_sections() {
    for (width, height) in [(390.0, 844.0), (1440.0, 920.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_fixture(
            root,
            r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<header style="height:760px"></header>'+
  '<section class="proof-panel" style="box-sizing:border-box;display:block;width:220px;height:96px;contain:content;overflow:hidden"><span>0</span></section>'+
  '<div style="height:980px"></div>'+
  '<section class="target" style="width:140px;height:28px"></section>'.repeat(2)+
  '<img class="target" width="140" height="28" src="/image.png" alt="">'+
  '<button class="target" style="width:140px;height:28px;padding:0;border:0">target</button>'+
  '<input class="target" aria-label="target" style="width:140px;height:28px;padding:0;border:0">'+
  '<span class="target" style="display:inline-block;width:140px;height:28px">target</span>'+
  '<footer style="height:1600px"></footer>';
const counter=host.querySelector('.proof-panel span');
let count=0;
let timer=null;
function startCounter(){
  if (timer!==null) return;
  timer=setInterval(()=>{
    count+=1;
    counter.textContent=String(count);
    if(count===36){
      clearInterval(timer);
      host.dataset.counterFinished='yes';
    }
  },20);
}
new IntersectionObserver(entries=>{
  if(entries.some(entry=>entry.isIntersecting)) startCounter();
}).observe(host.querySelector('.proof-panel'));
const targets=[...host.querySelectorAll('.target')];
const seen=[];
const observer=new IntersectionObserver(entries=>{
  for(const entry of entries){
    if(!entry.isIntersecting) continue;
    seen.push(`${entry.target.localName}:${Math.round(entry.boundingClientRect.width)}`);
    observer.unobserve(entry.target);
  }
  host.dataset.seen=seen.join(',');
},{threshold:[0,0.5]});
for(const target of targets) observer.observe(target);
"#,
        );
        let path = root.join("report.json");
        let width_arg = width.to_string();
        let height_arg = height.to_string();
        let report_arg = path.to_str().expect("path").to_owned();
        let (response, stderr) = run_expand(
            root,
            &root.join("expanded.json"),
            &[
                "--execute",
                "--execution-report",
                &report_arg,
                "--width",
                &width_arg,
                "--height",
                &height_arg,
            ],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let html = report["html"].as_str().expect("document");
        assert!(
            html.contains("data-counter-finished=\"yes\""),
            "{html}\n{}",
            report["measurementReads"]
        );
        for expected in [
            "section:140",
            "img:140",
            "button:140",
            "input:140",
            "span:140",
        ] {
            assert!(
                html.contains(expected),
                "{width}x{height}: {expected} in {html}"
            );
        }
        let checks = &report["measurementReads"]["intersections"];
        assert_eq!(checks["unknownChecks"], 0, "{width}x{height}: {checks}");
        assert_eq!(
            checks["liveLayout"]["layoutLimit"].as_u64().unwrap_or(0),
            0,
            "{width}x{height}: {checks}"
        );
        assert_eq!(
            report["layoutBridge"]["converged"], true,
            "{width}x{height}"
        );
    }
}

#[test]
fn observer_scrolled_root_preserves_thresholds_and_unsupported_uncertainty() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const style=document.createElement('style');
style.textContent=`
  body { margin: 0; }
  * { box-sizing: border-box; }
  .scroller { display: block; overflow: auto; contain: content; width: 240px; height: 120px; position: relative; }
  .list { display: flex; flex-direction: column; gap: 10px; padding: 0; min-height: 100%; height: max-content; }
  .row { display: block; flex: none; width: 100%; height: 60px; }
  .abs-scroller { display: block; overflow: auto; contain: content; width: 240px; height: 120px; position: relative; }
  .abs { position: absolute; top: 10px; left: 0; width: 40px; height: 40px; }
  .bad-root { content-visibility: auto; width: 120px; height: 80px; }
`;
document.head.appendChild(style);
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.innerHTML=
  '<div class="scroller"><div class="list">'+
    '<section id="r1" class="row"></section>'+
    '<section id="r2" class="row"></section>'+
    '<section id="r3" class="row"></section>'+
    '<section id="r4" class="row"></section>'+
  '</div></div>'+
  '<div class="abs-scroller"><div id="abs" class="abs"></div><div style="height:300px"></div></div>'+
  '<section id="bad-target" style="width:40px;height:40px"></section><div class="bad-root"></div>';
const scroller=host.querySelector('.scroller');
const absScroller=host.querySelector('.abs-scroller');
const r3=host.querySelector('#r3');
const r4=host.querySelector('#r4');
const abs=host.querySelector('#abs');
const events=[];
const obs=new IntersectionObserver(entries=>{
  for(const e of entries){
    events.push(`${e.target.id}:${e.isIntersecting ? 1 : 0}:${Math.round(e.intersectionRatio*100)}`);
  }
},{root:scroller,threshold:[0,0.5,1]});
obs.observe(r3);
obs.observe(r4);
new IntersectionObserver(entries=>{
  for(const e of entries){
    events.push(`${e.target.id}:${e.isIntersecting ? 1 : 0}:${Math.round(e.intersectionRatio*100)}`);
  }
},{root:absScroller}).observe(abs);
// Invalid units fail at construction. A valid margin through the unmeasured
// intermediate scroll clip must still produce unknown geometry.
new IntersectionObserver(()=>{},{root:host.querySelector('.bad-root')}).observe(host.querySelector('#bad-target'));
try { new IntersectionObserver(()=>{},{root:scroller,rootMargin:'2em'}); }
catch (error) { if (error instanceof DOMException) host.dataset.invalid=error.name; }
new IntersectionObserver(()=>{},{rootMargin:'2px'}).observe(r3);
setTimeout(()=>{ scroller.scrollTo(0, 60); absScroller.scrollTo(0, 40); }, 10);
setTimeout(()=>{ scroller.scrollTo(0, 120); }, 20);
setTimeout(()=>{ scroller.scrollTo(0, 150); }, 30);
setTimeout(()=>{ host.dataset.events=events.join(','); }, 40);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    // r3 starts at y=140 inside a 120px scroller:
    assert!(html.contains("data-invalid=\"SyntaxError\""), "{html}");
    // scrollTop=0 -> not intersecting; scrollTop=60 -> 40/60=67%; scrollTop=120 -> 100%.
    assert!(
        html.contains("r3:0:0") && html.contains("r3:1:67") && html.contains("r3:1:100"),
        "expected threshold transitions inside scrolled root: {html}"
    );
    assert!(
        !html.contains("abs:1"),
        "position:absolute inside scrolled root must stay unknown, never intersecting: {html}"
    );
    let checks = &report["measurementReads"]["intersections"];
    assert!(
        checks["unknownByReason"]["target"]
            .as_u64()
            .is_some_and(|n| n >= 1),
        "expected unknown target reason for absolute descendant: {checks}"
    );
    assert!(
        checks["unknownByReason"]["root"]
            .as_u64()
            .is_some_and(|n| n >= 1),
        "expected unknown root reason for content-visibility root: {checks}"
    );
    assert!(
        checks["unknownByReason"]["margin"]
            .as_u64()
            .is_some_and(|n| n >= 1),
        "expected unknown margin reason for an intermediate clip: {checks}"
    );
    assert_eq!(
        report["layoutBridge"]["converged"], true,
        "{}",
        report["layoutBridge"]
    );
}

#[test]
fn observer_second_app_repeated_deliveries_at_mobile_and_desktop() {
    for (width, height) in [(390.0, 844.0), (1440.0, 920.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_fixture(
            root,
            r#"
const style=document.createElement('style');
style.textContent=`
  body { margin: 0; }
  @keyframes slideUp {
    from { opacity: 0; transform: translateY(16px); }
    to { opacity: 1; transform: translateY(0); }
  }
  .card { display: block; width: 280px; height: 80px; margin-bottom: 180px; }
  .is-hidden { opacity: 0; }
  .is-visible { opacity: 1; color: #111111; }
  .is-animated { animation: slideUp 400ms ease infinite; }
`;
document.head.appendChild(style);
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.innerHTML=
  '<nav style="display:block;height:64px"></nav>'+
  Array.from({length:8},(_,i)=>`<article id="card-${i+1}" class="card is-hidden"></article>`).join('')+
  '<aside id="unsupported" style="content-visibility:auto;width:120px;height:40px"></aside>'+
  '<footer style="height:900px"></footer>';
const cards=[...host.querySelectorAll('.card')];
const revealed=[];
const progress=[];
const revealObs=new IntersectionObserver(entries=>{
  for(const e of entries){
    if(!e.isIntersecting) continue;
    e.target.classList.remove('is-hidden');
    e.target.classList.add('is-visible');
    revealed.push(e.target.id);
    revealObs.unobserve(e.target);
  }
  host.dataset.revealed=revealed.join(',');
},{threshold:[0]});
const progressObs=new IntersectionObserver(entries=>{
  for(const e of entries){
    if(e.isIntersecting && e.intersectionRatio>=0.5){
      e.target.classList.add('is-animated');
      progress.push(e.target.id);
      progressObs.unobserve(e.target);
    }
  }
  host.dataset.progress=progress.join(',');
},{threshold:[0,0.25,0.5,1]});
for(const card of cards){
  revealObs.observe(card);
  progressObs.observe(card);
}
revealObs.observe(host.querySelector('#unsupported'));
"#,
        );
        let path = root.join("report.json");
        let width_arg = width.to_string();
        let height_arg = height.to_string();
        let report_arg = path.to_str().expect("path").to_owned();
        let (response, stderr) = run_expand(
            root,
            &root.join("expanded.json"),
            &[
                "--execute",
                "--execution-report",
                &report_arg,
                "--width",
                &width_arg,
                "--height",
                &height_arg,
            ],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let html = report["html"].as_str().expect("document");
        assert!(
            html.contains(
                r#"data-revealed="card-1,card-2,card-3,card-4,card-5,card-6,card-7,card-8""#
            ),
            "{width}x{height}: {} {html}",
            report["measurementReads"]["intersections"]
        );
        assert!(
            html.contains(
                r#"data-progress="card-1,card-2,card-3,card-4,card-5,card-6,card-7,card-8""#
            ),
            "{width}x{height}: {html}"
        );
        let checks = &report["measurementReads"]["intersections"];
        // 8 proven cards + 1 intentionally unsupported target = 9 distinct targets.
        assert_eq!(checks["targets"], 9, "{width}x{height}: {checks}");
        assert!(
            checks["checks"].as_u64().is_some_and(|n| n > 18),
            "{width}x{height}: expected repeated deliveries across two observers: {checks}"
        );
        // The unsupported target must remain explicitly visible as an unknown target (never hidden).
        assert_eq!(checks["unknownTargets"], 1, "{width}x{height}: {checks}");
        assert_eq!(checks["mixedTargets"], 0, "{width}x{height}: {checks}");
        let live = &checks["liveLayout"];
        assert_eq!(live["layoutLimit"], 0, "{width}x{height}: {checks}");
        assert!(
            live["shared"].as_u64().is_some_and(|n| n > 0),
            "{width}x{height}: expected live layout sharing across paint/transform class toggles: {checks}"
        );
        assert_eq!(
            report["layoutBridge"]["converged"], true,
            "{width}x{height}"
        );
    }
}

#[test]
fn observer_limit_rejects_new_attributes_and_rechecks_restored_documents() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<section style="height:100px;width:130px"></section><footer style="height:4000px"></footer>';
const target=host.firstChild;
const widths=[];
const observer=new IntersectionObserver(([e])=>widths.push(e.boundingClientRect.width));
observer.observe(target);
for(let i=0;i<10;i++){
  target.style.width=(140+i)+'px';
  if(i===8) target.setAttribute('data-extra','');
  window.scrollTo(0,i%2===0?1:300);
}
target.removeAttribute('data-extra');
target.style.width='140px';
window.scrollTo(0,300);
window.scrollTo(0,1);
observer.disconnect();
if(widths.length) target.remove();
host.dataset.widths=widths.join(',');
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let checks = &report["measurementReads"]["intersections"];
    let live = &checks["liveLayout"];
    assert_eq!(live["skippedSerialization"], 2, "{checks}");
    assert!(
        live["layoutLimit"].as_u64().is_some_and(|n| n > 2),
        "{checks}"
    );
    let html = report["html"].as_str().expect("document");
    assert!(
        html.contains("data-widths=\"140,141,142,143,144,145,140\""),
        "{html}"
    );
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn observer_sweep_rechecks_after_callback_changes_the_next_target() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<header style="height:900px"></header><section style="width:140px;height:8px"></section><section style="width:140px;height:8px"></section><footer style="height:900px"></footer>';
const [first,second]=host.querySelectorAll('section');
const observer=new IntersectionObserver(entries=>{
  if (!entries[0].isIntersecting) return;
  observer.disconnect();
  second.style.width='185px';
  host.dataset.batch=entries.map(e=>e.boundingClientRect.width).join(',');
  setTimeout(()=>{first.style.width=second.style.width='200px'},900);
});
observer.observe(first);
observer.observe(second);
new IntersectionObserver(([e],self)=>{
  if (!e.isIntersecting) return;
  self.disconnect();
  host.dataset.second=String(e.boundingClientRect.width);
}).observe(second);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    assert!(html.contains(r#"data-batch="140,140""#), "{html}");
    assert!(html.contains("data-second=\"185\""), "{html}");
    assert_eq!(report["layoutBridge"]["converged"], true);
}

#[test]
fn same_path_observer_measures_before_its_own_late_update() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host = document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<header style="height:900px"></header><section style="width:140px;height:35px">Start</section><footer style="height:900px"></footer>';
const target=host.querySelector('section');
const observer=new IntersectionObserver(([entry])=>{
  if (!entry.isIntersecting) return;
  host.dataset.initial=String(entry.boundingClientRect.width);
  observer.unobserve(target);
  setTimeout(()=>{target.style.width='200px';target.textContent='Finished'},900);
});
observer.observe(target);
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    assert!(
        html.contains("data-initial=\"140\"") && html.contains("Finished"),
        "{html}"
    );
    assert_eq!(
        report["layoutBridge"]["converged"], true,
        "{}",
        report["layoutBridge"]["limitEvidence"]
    );
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("reads");
    assert!(!reads.is_empty());
    assert!(
        reads
            .iter()
            .all(|r| r["readTime"] == true && r["answer"]["width"] == 140),
        "{reads:?}"
    );
}

#[test]
fn observer_pretty_inline_runs_distinguish_paint_and_metric_uncertainty() {
    for (tag, declaration, known) in [
        ("code", "outline:auto", true),
        ("em", "outline:auto", true),
        ("em", "font-size:28px", false),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        // An undecided pseudo-class makes the declaration winner uncertain.
        let script = format!(
            r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.head.appendChild(document.createElement('style')).textContent=
  'p {{text-wrap:pretty;line-height:1.5}} {tag}:fullscreen {{{declaration}}}';
host.innerHTML='<section><p>First words <{tag}>middle words</{tag}> last words</p></section>';
new IntersectionObserver(entries=>{{
  host.dataset.delivered=entries.map(e=>e.target.localName).join(',');
}}).observe(host.querySelector('section'));
"#
        );
        write_fixture(root, &script);
        let path = root.join("report.json");
        let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let checks = &report["measurementReads"]["intersections"];
        assert_eq!(checks["targets"], 1, "{tag} {declaration}: {checks}");
        assert_eq!(checks["unknownChecks"], u64::from(!known), "{checks}");
        assert_eq!(
            report["html"]
                .as_str()
                .expect("document")
                .contains(r#"data-delivered="section""#),
            known,
            "{tag} {declaration}: {checks}"
        );
    }
}

/// The page of #2762: the height of a pretty paragraph with `line-height: normal` is known, so
/// it and the blocks around it are reached.
#[test]
fn observer_reaches_a_pretty_paragraph_of_normal_line_height() {
    std::thread::scope(|scope| {
        for (width, height) in [("390", "844"), ("1440", "920")] {
            scope.spawn(move || {
                let directory = tempfile::tempdir().expect("fixture");
                let root = directory.path();
                write_fixture(
                    root,
                    r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
const words=Array.from({length:60},(_,i)=>['alpha','be','gamma','deltas','of'][i%5]).join(' ');
host.innerHTML='<div style="height:1200px"></div><p style="width:300px;text-wrap:pretty">'+words+
  '</p><div style="height:1200px"></div>';
new IntersectionObserver(entries=>{
  if(entries.some(entry=>entry.isIntersecting)) host.dataset.paragraph='seen';
}).observe(host.querySelector('p'));
"#,
                );
                let path = root.join("report.json");
                let (response, stderr) = run_expand(
                    root,
                    &root.join("expanded.json"),
                    &[
                        "--execute",
                        "--execution-report",
                        path.to_str().expect("path"),
                        "--width",
                        width,
                        "--height",
                        height,
                    ],
                );
                assert_eq!(response["execution"]["status"], "executed", "{stderr}");
                let report = report_json(&path);
                let html = report["html"].as_str().expect("document");
                assert!(
                    html.contains("data-paragraph=\"seen\""),
                    "{width}: {}",
                    report["measurementReads"]
                );
            });
        }
    });
}

#[test]
fn observer_does_not_borrow_layout_coordinates_from_a_filled_ancestor() {
    // A zero-duration animation can retain a transform. The descendant
    // has a layout box, but its visual position needs keyframe evidence.
    let template = r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.head.appendChild(document.createElement('style')).textContent=`
  @keyframes shift { from { transform: translateY(20px) } to { transform: translateY(2000px) } }
  .panel { animation: shift 500ms both }
  a { display:block; width:80px; height:20px }
`;
host.innerHTML='<section class="panel" style="animation-duration:0s"><a id="child">A</a></section>'+
  '<a id="sibling">B</a><div style="height:2400px"></div>';
const calls=[];
const observer=new IntersectionObserver(entries=>{
  calls.push(entries.map(e=>e.target.id+':'+Number(e.isIntersecting)).join(','));
  host.dataset.calls=calls.join('|');
});
observer.observe(host.querySelector('#child'));
observer.observe(host.querySelector('#sibling'));
"#;
    for (width, height) in [(390, 844), (1440, 920)] {
        for (endpoint, timing, expected) in [
            (
                "2000px",
                "shift 500ms both",
                Some((
                    2008.0,
                    "child:0,sibling:1|sibling:0|child:1|child:0,sibling:1",
                )),
            ),
            (
                "0.00px",
                "shift 0s both",
                Some((8.0, "child:1,sibling:1|child:0,sibling:0|child:1,sibling:1")),
            ),
            ("2000px", "shift 500ms 1s both", None),
            ("2000px", "shift 500ms both paused", None),
            ("50%", "shift 500ms both", None),
            ("2000px", "shift 500ms both !important", None),
        ] {
            let directory = tempfile::tempdir().expect("fixture");
            let root = directory.path();
            let script = template
                .replace("2000px", endpoint)
                .replace("shift 500ms both", timing);
            write_fixture(root, &script);
            let path = root.join("report.json");
            let (response, stderr) = run_expand_with_size(
                root,
                &root.join("expanded.json"),
                width,
                height,
                &[
                    "--execute",
                    "--execution-report",
                    path.to_str().expect("path"),
                ],
            );
            assert_eq!(response["execution"]["status"], "executed", "{stderr}");
            let report = report_json(&path);
            let html = report["html"].as_str().expect("document");
            let checks = &report["measurementReads"]["intersections"];
            assert_eq!(checks["targets"], 2, "{checks}");
            assert_eq!(checks["mixedTargets"], 0, "{checks}");
            if let Some((top, calls)) = expected {
                assert_eq!(
                    report["measurementReads"]["reads"][0]["answer"]["top"], top,
                    "{timing} {endpoint}: {checks}"
                );
                assert!(html.contains(&format!(r#"data-calls="{calls}""#)), "{html}");
                assert_eq!(checks["unknownChecks"], 0);
            } else {
                assert!(
                    html.contains(r#"data-calls="sibling:1|sibling:0|sibling:1""#),
                    "{html}"
                );
                assert_eq!(checks["unknownTargets"], 1, "{checks}");
                assert!(
                    checks["unknownChecks"].as_u64().is_some_and(|n| n > 1),
                    "{checks}"
                );
            }
        }
    }
}

#[test]
fn observer_samples_only_the_proven_initial_translation_at_virtual_time_zero() {
    let template = r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.head.appendChild(document.createElement('style')).textContent=`
  ROOT_RULE
  @keyframes slide { from { transform:translateY(.75rem) } to { transform:translateY(0) } }
  @media (width >= 48rem) { .panel:not([disabled]) { animation:slide 500ms both EASING } }
  .panel { height:40px }
  a {display:block;width:80px;height:20px}
`;
host.innerHTML='<section class="panel"><a>A</a><a>B</a></section><a>C</a>';
function observeLinks(){
// Removing delivered links forces the bridge to recover the live snapshot.
const obs=new IntersectionObserver(entries=>{
  for(const e of entries) if(e.target.closest('.panel')) e.target.remove();
});
for(const a of host.querySelectorAll('a')) obs.observe(a);
new IntersectionObserver((entries,self)=>{
  self.disconnect();
  host.querySelector('.panel').setAttribute('disabled','');
}).observe(host.lastElementChild);
}
START_OBSERVER
"#;
    for (width, easing, root_rule, later, top) in [
        (1440, "ease", "html { font-size:24px }", false, None),
        (1440, "ease", "", true, None),
        (390, "ease", "", false, Some(8)),
        (1440, "ease", "", false, Some(20)),
        (1440, "step-start", "", false, None),
        (1440, "1s", "", false, Some(20)),
        (1440, "-1s", "", false, None),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_fixture(
            root,
            &template
                .replace("EASING", easing)
                .replace("ROOT_RULE", root_rule)
                .replace(
                    "START_OBSERVER",
                    if later {
                        "setTimeout(observeLinks, 10);"
                    } else {
                        "observeLinks();"
                    },
                ),
        );
        let path = root.join("report.json");
        let (response, stderr) = run_expand_with_size(
            root,
            &root.join("expanded.json"),
            width,
            920,
            &[
                "--execute",
                "--execute-virtual-clock",
                "--execution-report",
                path.to_str().expect("path"),
            ],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let reads = &report["measurementReads"]["reads"];
        if let Some(y) = top {
            assert_eq!(reads[0]["readTime"], true, "{reads}");
            assert_eq!(
                reads[0]["answer"]["top"].as_f64(),
                Some(f64::from(y)),
                "{reads}"
            );
            assert_eq!(
                reads[1]["answer"]["top"].as_f64(),
                Some(f64::from(y + 20)),
                "{reads}"
            );
        } else {
            assert_eq!(reads[0]["status"], "unknown", "{reads}");
            assert_eq!(reads[1]["status"], "unknown", "{reads}");
        }
        assert_eq!(reads[2]["answer"]["top"].as_f64(), Some(48.0), "{reads}");
    }
}

/// Two cards that enter with an animation, one at the top and one below the window. What an
/// observer says about them is all that the script changes.
const CARDS_STYLE: &str = "
  body { margin:0 }
  @keyframes enter { from { opacity:0; transform:translateY(START) } to { opacity:1; transform:translateY(0) } }
  .card { height:40px; STYLE }
  .card.in { animation-play-state:running }
";
const CARDS_MARKUP: &str = r#"<div id="top" class="card">A</div><div style="height:1200px"></div><div id="below" class="card">B</div><div style="height:1200px"></div>"#;
const CARDS_BUILT: &str = "
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.innerHTML=`CARDS_MARKUP`;
";
const CARDS_SHEET: &str =
    "document.head.appendChild(document.createElement('style')).textContent=`CARDS_STYLE`;";
const CARDS: &str = r#"
const seen=[];
function watch(){
  const observer=new IntersectionObserver(entries=>{
    for(const e of entries) if(e.isIntersecting){
      observer.unobserve(e.target);
      e.target.classList.add('in');
      seen.push(e.target.id);
    }
    host.dataset.seen=seen.join(' ');
  });
  for(const card of host.querySelectorAll('.card')) observer.observe(card);
}
WATCH
"#;

/// The place of the first card at its first check, `None` for an unknown one. Checks that both
/// cards are then found, or that nothing is taken for visible.
#[track_caller]
fn check_cards(start: &str, style: &str, watch: &str, first: Option<f64>) {
    check_cards_of(true, start, style, watch, first);
}

/// The script adds the cards. Their style sheet is `added` by it or a file of the build.
#[track_caller]
fn check_cards_of(added: bool, start: &str, style: &str, watch: &str, first: Option<f64>) {
    for (width, height) in [(390, 844), (1440, 920)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let css = (CARDS_STYLE.replace("START", start)).replace("STYLE", style);
        let cards = CARDS.replace("WATCH", watch);
        let build = CARDS_BUILT.replace("CARDS_MARKUP", CARDS_MARKUP);
        let sheet = (CARDS_SHEET.replace("CARDS_STYLE", &css)).repeat(usize::from(added));
        write_fixture(root, &format!("{sheet}{build}{cards}"));
        if !added {
            let page = root.join("project/dist/index.html");
            let html = std::fs::read_to_string(&page).expect("page");
            let link = r#"<link rel="stylesheet" href="/assets/cards.css"></head>"#;
            let html = html.replace("</head>", link);
            std::fs::write(root.join("project/dist/assets/cards.css"), &css).expect("sheet");
            std::fs::write(page, html).expect("page");
        }
        let path = root.join("report.json");
        let report_path = path.to_str().expect("path");
        let (response, stderr) = run_expand_with_size(
            root,
            &root.join("expanded.json"),
            width,
            height,
            &["--execute", "--execution-report", report_path],
        );
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let html = report["html"].as_str().expect("document");
        let checks = &report["measurementReads"]["intersections"];
        let read = &report["measurementReads"]["reads"][0];
        let case = format!("{start} {style} {watch} at {width}: {checks}");
        assert_eq!(checks["targets"], 2, "{case}");
        assert_eq!(read["answer"]["top"].as_f64(), first, "{case}: {read}");
        match first {
            Some(top) => {
                assert_eq!(checks["unknownChecks"], 0, "{case}");
                let both = html.contains(r#"data-seen="top below""#);
                assert!(both || top > f64::from(height), "{case}: {html}");
            }
            None => {
                assert_eq!(checks["unknownTargets"], 2, "{case}");
                assert!(!html.contains("data-seen"), "{case}: {html}");
            }
        }
    }
}

#[test]
fn an_entrance_animation_is_checked_where_it_starts_on_a_page_that_does_not_change() {
    // The second page starts far below the window. Its final place would be inside.
    for (start, timing, first) in [
        (".75rem", "1s both", Some(12.0)),
        ("1000px", "1s both", Some(1000.0)),
        (".75rem", "1s 200ms both", Some(12.0)),
        // Nothing holds the first keyframe during this delay.
        (".75rem", "1s 200ms forwards", Some(0.0)),
        (".75rem", "1s -200ms both", None),
    ] {
        check_cards(
            start,
            &format!("animation:enter {timing}"),
            "watch();",
            first,
        );
    }
    // The elements move by then.
    let late = "setTimeout(watch,10);";
    check_cards(".75rem", "animation:enter 1s both", late, None);
}

#[test]
fn an_entrance_animation_that_waits_for_its_check_is_checked_where_it_starts() {
    let own = "transform:translateY(40px)";
    let curve = "cubic-bezier(.4,0,.2,1)";
    for (start, style, first) in [
        (
            "40px",
            format!("{own};animation:enter 1s {curve} forwards;animation-play-state:paused"),
            Some(40.0),
        ),
        ("12px", format!("{own};animation:enter 1s both"), Some(12.0)),
        // Nothing holds the first keyframe during this delay, so its own place counts.
        (
            "12px",
            format!("{own};animation:enter 1s .2s forwards"),
            Some(40.0),
        ),
        (
            "12px",
            "transform:scale(.9);animation:enter 1s .2s forwards".into(),
            None,
        ),
        // The delay comes from the shorthand or from its own declaration. Here both give 40px.
        (
            "40px",
            format!("{own};animation:enter 1s forwards;animation-delay:.1s"),
            Some(40.0),
        ),
        // And here they do not.
        (
            "12px",
            format!("{own};animation:enter 1s forwards;animation-delay:.1s"),
            None,
        ),
        (
            "12px",
            "animation:enter 1s both;animation-delay:-.1s".into(),
            None,
        ),
        // Without a duration a transition starts only after a delay above zero. The script
        // added the style sheet, so nothing else rules one out.
        (
            "12px",
            "animation:enter 1s both;transition-delay:0s".into(),
            Some(12.0),
        ),
        (
            "12px",
            "animation:enter 1s both;transition-delay:.1s".into(),
            None,
        ),
        (
            "12px",
            "animation:enter 1s both;transition:all .3s 0s".into(),
            None,
        ),
        // An important declaration stands above the animation.
        (
            "12px",
            format!("{own}!important;animation:enter 1s both"),
            None,
        ),
        (
            "12px",
            "transform:none!important;animation:enter 1s both".into(),
            None,
        ),
        (
            "12px",
            "animation:enter 1s steps(2,jump-start) both".into(),
            None,
        ),
        ("12px", "animation:enter 1s linear(.5,1) both".into(), None),
    ] {
        check_cards(start, &style, "watch();", first);
    }
}

/// A script can give each element of a row its own delay.
#[test]
fn an_entrance_animation_with_an_inline_delay_is_checked_where_it_starts() {
    for (timing, inline, first) in [
        ("1s both", "animationDelay='60ms'", Some(12.0)),
        (
            "1s both",
            "cssText='animation-delay:0ms;transition-delay:0ms'",
            Some(12.0),
        ),
        // Without a backwards fill the delay decides, and an important rule could replace it.
        ("1s forwards", "animationDelay='60ms'", None),
        ("1s both", "animationDelay='-60ms'", None),
        (
            "1s both",
            "cssText='animation-delay:60ms;transition-delay:60ms'",
            None,
        ),
        ("1s both", "animationDuration='2s'", None),
    ] {
        let watch =
            format!("for(const c of host.querySelectorAll('.card')) c.style.{inline};watch();");
        check_cards("12px", &format!("animation:enter {timing}"), &watch, first);
    }
}

/// A transition holds a changed value back, and the layout knows only the new one. It is ruled
/// out only when nothing changed that a placing style can depend on.
#[test]
fn an_entrance_animation_with_a_transition_is_checked_only_without_a_placing_change() {
    let base = "transform:translateY(12px);animation:enter 1s both;transition:all .3s";
    for (rules, change, first) in [
        ("", "", Some(12.0)),
        (".on{color:red}", "top.classList.add('on')", Some(12.0)),
        (
            "",
            "top.style.cssText='animation-delay:60ms;transition-delay:60ms'",
            Some(12.0),
        ),
        // The own value changes through another one.
        (".on{--x:4px}", "top.classList.add('on')", None),
        (".on{font-size:30px}", "host.classList.add('on')", None),
        // Another property moves the box, its ancestor or what stands before it.
        (".on{margin-top:4px}", "top.classList.add('on')", None),
        (".on{padding-top:4px}", "host.classList.add('on')", None),
        (
            ".on{height:4px}",
            "host.lastChild.classList.add('on')",
            None,
        ),
        // A change that is taken back is one.
        (
            ".on{height:4px}",
            "top.classList.add('on');top.classList.remove('on')",
            None,
        ),
        ("", "top.style.marginTop='4px'", None),
        // Style sheets and what decides about them.
        (
            "",
            "document.head.appendChild(document.createElement('style'))",
            None,
        ),
        ("", "document.head.querySelector('link').media='all'", None),
        (
            "",
            "document.styleSheets[0].insertRule('p{color:red}')",
            None,
        ),
        // States that no attribute names.
        (
            ".card:focus{height:44px}",
            "top.tabIndex=0;top.focus();top.blur()",
            None,
        ),
        ("", "host.lastChild.attachShadow({mode:'closed'})", None),
    ] {
        let style = format!("{base}}} {rules} .z{{color:red");
        let watch = format!("const top=host.querySelector('#top');{change};watch();");
        check_cards_of(false, "12px", &style, &watch, first);
    }
}
