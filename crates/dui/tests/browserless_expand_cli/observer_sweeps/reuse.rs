//! What an observer sweep reuses of an earlier layout.

use crate::expanded::report_json;
use crate::fixture::{run_execute_with_report, run_expand, write_fixture};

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
