//! Observers that scroll through the whole page.

use crate::expanded::report_json;
use crate::fixture::{run_execute_with_report, run_expand, run_expand_with_size, write_fixture};

#[test]
fn observer_sweep_shares_unchanged_layout_without_extending_the_snapshot_budget() {
    let directory = tempfile::tempdir().expect("fixture");
    let root = directory.path();
    write_fixture(
        root,
        r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML='<header style="height:4000px"></header>'+
  '<section style="width:140px;height:4px"></section>'.repeat(32)+
  '<footer style="height:900px"></footer>';
let seen=0;
function collect(entries,observer){
  for(const e of entries){
    if (!e.isIntersecting) continue;
    observer.unobserve(e.target);
    if (e.boundingClientRect.width===140) seen++;
  }
  if (seen===32) setTimeout(()=>{
    host.dataset.seen=String(seen);
    for(const el of host.querySelectorAll('section')) el.style.width='200px';
  },900);
}
// Each observer owns two targets. Unchanged sweeps need to share the
// same snapshot across observers until a callback actually runs.
const sections=host.querySelectorAll('section');
for(let i=0;i<sections.length;i+=2){
  const observer=new IntersectionObserver(collect);
  observer.observe(sections[i]);
  observer.observe(sections[i+1]);
}
"#,
    );
    let path = root.join("report.json");
    let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
    assert_eq!(response["execution"]["status"], "executed", "{stderr}");
    let report = report_json(&path);
    let html = report["html"].as_str().expect("document");
    assert!(html.contains("data-seen=\"32\""), "{html}");
    let checks = &report["measurementReads"]["intersections"];
    assert_eq!(checks["unknownChecks"], 0, "{checks}");
    let live = &checks["liveLayout"];
    assert!(live["shared"].as_u64().is_some_and(|n| n > 128), "{checks}");
    assert!(
        live["snapshots"].as_u64().is_some_and(|n| n <= 128),
        "{checks}"
    );
    assert_eq!(live["attemptLimit"], 0);
    assert_eq!(live["layoutLimit"], 0);
    assert_eq!(report["layoutBridge"]["converged"], true);
}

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
fn observer_sweep_reuses_live_layout_across_contained_counter_and_entrance_animations() {
    for (width, height) in [(390.0, 844.0), (1440.0, 920.0)] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_fixture(
            root,
            r##"
const style=document.createElement('style');
style.textContent=`
  body { margin: 0; }
  main[class] { padding-top: 1px; }
  @keyframes fadeInUp {
    0% { opacity: 0; transform: translateY(24px); }
    100% { opacity: 1; transform: translateY(0); }
  }
  .reveal { animation: fadeInUp 700ms ease infinite; }
  [no-intersect] { animation: none; opacity: 0; }
`;
document.head.appendChild(style);
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
// Rewriting exactly the same class string on each scroll leaves even
// attribute selectors unchanged. One snapshot should cover the entire sweep.
host.className='stable';
window.addEventListener('scroll',()=>host.setAttribute('class','stable'));
host.innerHTML=
  '<section class="proof-panel" style="box-sizing:border-box;display:block;width:220px;height:96px;contain:content;overflow:hidden"><span>0</span></section>'+
  '<div style="height:260px"></div>'+
  '<section id="t1" class="reveal" no-intersect style="display:block;width:140px;height:60px"></section>'+
  '<div style="height:220px"></div>'+
  '<img id="t2" class="reveal" no-intersect width="140" height="60" src="/a.png" alt="">'+
  '<div style="height:220px"></div>'+
  '<button id="t3" class="reveal" no-intersect style="display:block;width:140px;height:60px;padding:0;border:0">go</button>'+
  '<div style="height:220px"></div>'+
  '<input id="t4" class="reveal" no-intersect aria-label="email" style="display:block;width:140px;height:60px;padding:0;border:0">'+
  '<div style="height:220px"></div>'+
  '<span id="t5" class="reveal" no-intersect style="display:inline-block;width:140px;height:60px">tag</span>'+
  '<div style="height:220px"></div>'+
  '<a id="t6" class="reveal" no-intersect href="#top" style="display:block;width:140px;height:60px">link</a>'+
  '<div style="height:220px"></div>'+
  '<section id="t7" class="reveal" no-intersect style="display:block;width:140px;height:60px"></section>'+
  '<div style="height:220px"></div>'+
  '<button id="t8" class="reveal" no-intersect style="display:block;width:140px;height:60px;padding:0;border:0">ok</button>'+
  '<div style="height:220px"></div>'+
  '<img id="t9" class="reveal" no-intersect width="140" height="60" src="/b.png" alt="">'+
  '<div style="height:220px"></div>'+
  '<input id="t10" class="reveal" no-intersect aria-label="name" style="display:block;width:140px;height:60px;padding:0;border:0">'+
  '<footer style="height:900px"></footer>';
const counter=host.querySelector('.proof-panel span');
let count=0;
let timer=null;
function startCounter(){
  if(timer!==null) return;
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
  if(entries.some(e=>e.isIntersecting)) startCounter();
}).observe(host.querySelector('.proof-panel'));
const reveals=[...host.querySelectorAll('.reveal')];
const order=[];
const full=[];
const observer=new IntersectionObserver(entries=>{
  for(const entry of entries){
    if(!entry.isIntersecting) continue;
    if(entry.intersectionRatio>=0.5){
      entry.target.removeAttribute('no-intersect');
      if (!entry.target.hasAttribute('style')) {
        entry.target.style.animationDelay='40ms';
        entry.target.style.transitionDelay='40ms';
      }
      order.push(`${entry.target.id}:${entry.target.localName}:${Math.round(entry.boundingClientRect.width)}`);
      full.push(entry.target.id);
      observer.unobserve(entry.target);
    }
  }
  host.dataset.order=order.join(',');
  host.dataset.full=full.join(',');
},{threshold:[0,0.5,1]});
for(const el of reveals) observer.observe(el);
"##,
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
            html.contains(r#"data-counter-finished="yes""#),
            "{width}x{height}: {html}"
        );
        let body = html.split("<body>").nth(1).expect("body");
        assert!(
            !body.contains("no-intersect"),
            "{width}x{height}: every reveal target should lose no-intersect: {body}"
        );
        assert!(
            html.contains(
                r#"data-order="t1:section:140,t2:img:140,t3:button:140,t4:input:140,t5:span:140,t6:a:140,t7:section:140,t8:button:140,t9:img:140,t10:input:140""#
            ),
            "{width}x{height}: {html}"
        );
        assert!(
            html.contains(r#"data-full="t1,t2,t3,t4,t5,t6,t7,t8,t9,t10""#),
            "{width}x{height}: {html}"
        );
        let checks = &report["measurementReads"]["intersections"];
        assert_eq!(checks["targets"], 11, "{width}x{height}: {checks}");
        assert!(
            checks["checks"].as_u64().is_some_and(|n| n > 11),
            "{width}x{height}: repeated deliveries expected: {checks}"
        );
        assert_eq!(checks["unknownChecks"], 0, "{width}x{height}: {checks}");
        assert_eq!(checks["unknownTargets"], 0, "{width}x{height}: {checks}");
        assert_eq!(checks["mixedTargets"], 0, "{width}x{height}: {checks}");
        let live = &checks["liveLayout"];
        assert_eq!(live["snapshots"], 1, "{width}x{height}: {checks}");
        assert!(
            live["shared"].as_u64().is_some_and(|n| n > 0),
            "{width}x{height}: expected shared live intersection checks: {checks}"
        );
        assert_eq!(live["layoutLimit"], 0, "{width}x{height}: {checks}");
        assert_eq!(
            report["layoutBridge"]["converged"], true,
            "{width}x{height}"
        );
    }
}

#[test]
fn observer_reuse_invalidates_on_layout_selector_mutated_subtree_and_uncontained_text() {
    // 1. Attribute selector shifting a later sibling must invalidate reuse and report true shifted y.
    // Compare a fresh [style] match with the same attribute added after a proven read.
    let delay = "host.style.animationDelay='40ms';";
    let sibling_delay = "first.style.animationDelay='40ms';";
    for (selector, setup, mutation) in [
        ("#first[style] ~", sibling_delay, ""),
        ("#first[style] ~", "", sibling_delay),
        ("[style]", delay, ""),
        ("[style]", "", delay),
        (
            r#"[data-shift="on"]"#,
            "",
            "host.setAttribute('data-shift','on');",
        ),
        (
            ".unused",
            "",
            "first.style.animationDelay='40ms';first.style.height='300px';",
        ),
    ] {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        let script = r#"
const style=document.createElement('style');
style.textContent=`
  body { margin: 0; }
  @keyframes fadeIn { 0% { opacity: 0; transform: translateY(10px); } 100% { opacity: 1; transform: translateY(0); } }
  .anim { animation: fadeIn 500ms infinite; }
  [no-intersect] { animation: none; opacity: 0; }
  #first { display:block; width:140px; height:60px; }
  SELECTOR .later { margin-top: 240px; }
`;
document.head.appendChild(style);
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.innerHTML=
  '<section id="first" class="anim" no-intersect></section>'+
  '<div style="height:820px"></div>'+
  '<section id="second" class="later anim" no-intersect style="display:block;width:140px;height:60px"></section>'+
  '<footer style="height:1200px"></footer>';
const first=host.querySelector('#first');
SETUP
const second=host.querySelector('#second');
const obs=new IntersectionObserver(entries=>{
  for(const e of entries){
    if(!e.isIntersecting) continue;
    e.target.removeAttribute('no-intersect');
    if(e.target===first){
      MUTATION
      obs.unobserve(first);
    }else{
      host.dataset.secondPageTop=String(Math.round(e.boundingClientRect.top+window.scrollY));
      obs.unobserve(second);
    }
  }
});
obs.observe(first);
obs.observe(second);
"#.replace("SETUP", setup).replace("SELECTOR", selector).replace("MUTATION", mutation);
        write_fixture(root, &script);
        let path = root.join("report.json");
        let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let html = report["html"].as_str().expect("document");
        // Each mutation moves the second target from 880 to 1120.
        assert!(
            html.contains(r#"data-second-page-top="1120""#),
            "shifted target must not reuse pre-shift geometry ({selector}, setup={setup}): {html}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }

    // 2. Re-observing a target whose own subtree started a transform animation stays honestly unknown
    //    while unrelated siblings keep reusing the proven live snapshot.
    {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_fixture(
            root,
            r#"
const style=document.createElement('style');
style.textContent=`
  body { margin: 0; }
  @keyframes lift { 0% { opacity: 0; transform: translateY(20px); } 100% { opacity: 1; transform: translateY(0); } }
  .anim { animation: lift 700ms infinite; }
  [no-intersect] { animation: none; opacity: 0; }
`;
document.head.appendChild(style);
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
host.innerHTML=
  '<section id="first" class="anim" no-intersect style="display:block;width:140px;height:60px">'+
    '<div id="child" style="width:80px;height:20px"></div>'+
  '</section>'+
  '<div style="height:1000px"></div>'+
  '<section id="later" class="anim" no-intersect style="display:block;width:140px;height:60px"></section>'+
  '<footer style="height:1200px"></footer>';
const first=host.querySelector('#first');
const child=host.querySelector('#child');
const later=host.querySelector('#later');
let firstCalls=0;
const obs=new IntersectionObserver(entries=>{
  for(const e of entries){
    if(e.target===first && e.isIntersecting){
      firstCalls+=1;
      first.removeAttribute('no-intersect');
      // Deliberately keep observing `first` so later scroll steps re-check it while animated.
    }
    if(e.target===later && e.isIntersecting){
      later.removeAttribute('no-intersect');
      host.dataset.laterWidth=String(Math.round(e.boundingClientRect.width));
      obs.unobserve(later);
    }
  }
  host.dataset.firstCalls=String(firstCalls);
});
obs.observe(first);
obs.observe(child);
obs.observe(later);
"#,
        );
        let path = root.join("report.json");
        let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let html = report["html"].as_str().expect("document");
        assert!(html.contains(r#"data-later-width="140""#), "{html}");
        assert!(html.contains(r#"data-first-calls="1""#), "{html}");
        let checks = &report["measurementReads"]["intersections"];
        // Both `first` and its descendant `child` lose proven geometry after `no-intersect` is removed.
        assert!(
            checks["mixedTargets"].as_u64().is_some_and(|n| n >= 2),
            "mutated target and descendant must be invalidated and stay mixed/unknown: {checks}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
    }

    // 3. Uncontained text mutations must NOT reuse snapshots and must honestly hit layoutLimit.
    {
        let directory = tempfile::tempdir().expect("fixture");
        let root = directory.path();
        write_fixture(
            root,
            r#"
const host=document.body.appendChild(document.createElement('main'));
host.setAttribute('data-dui-component','src/routes/login.tsx#LoginCard');
document.body.style.margin='0';
host.innerHTML=
  '<section class="uncontained" style="display:block;width:220px;height:40px"><span>0</span></section>'+
  '<section id="probe" style="display:block;width:140px;height:40px"></section>'+
  '<footer style="height:2400px"></footer>';
const span=host.querySelector('.uncontained span');
const probe=host.querySelector('#probe');
let deliveries=0;
const obs=new IntersectionObserver(([e])=>{
  deliveries+=1;
  host.dataset.deliveries=String(deliveries);
});
obs.observe(probe);
for(let i=1;i<=10;i++){
  span.textContent=String(i);
  window.scrollTo(0,i%2===0?1:300);
}
obs.disconnect();
if(deliveries) probe.remove();
"#,
        );
        let path = root.join("report.json");
        let (response, stderr) = run_execute_with_report(root, &root.join("expanded.json"), &path);
        assert_eq!(response["execution"]["status"], "executed", "{stderr}");
        let report = report_json(&path);
        let checks = &report["measurementReads"]["intersections"];
        assert!(
            checks["liveLayout"]["layoutLimit"]
                .as_u64()
                .is_some_and(|n| n > 0),
            "uncontained text mutations must invalidate reuse and hit layoutLimit: {checks}"
        );
        assert!(
            checks["unknownChecks"].as_u64().is_some_and(|n| n > 0),
            "uncontained mutations past budget must remain unknown: {checks}"
        );
        assert_eq!(report["layoutBridge"]["converged"], true);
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
// Unsupported root & unsupported rootMargin must remain explicitly unknown.
new IntersectionObserver(()=>{},{root:host.querySelector('.bad-root')}).observe(host.querySelector('#bad-target'));
new IntersectionObserver(()=>{},{root:scroller,rootMargin:'2em'}).observe(r3);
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
        "expected unknown margin reason for em rootMargin: {checks}"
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
        (1440, "1s", "", false, None),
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
