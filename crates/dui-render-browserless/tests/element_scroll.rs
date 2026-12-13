use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::json;
use std::fs;

#[test]
fn element_scroll_uses_local_metrics_and_withholds_unproven_effects() {
    let dir = tempfile::tempdir().expect("fixture");
    let html = dir.path().join("index.html");
    let measurements = dir.path().join("measurements.json");
    let box_data = json!({"x":12,"y":40,"width":105,"height":80,
        "scrollWidth":300,"scrollHeight":320,"clientWidth":100,"clientHeight":80});
    fs::write(
        &measurements,
        json!({"round":1,"boxes":{
            "/html[1]/body[1]/div[1]": box_data,
            "/html[1]/body[1]/div[2]": box_data,
            "/html[1]/body[1]/div[3]": box_data,
            "/html[1]/body[1]/div[4]":{"x":0,"y":0,"width":100,"height":80,"clientHeight":80},
            "/html[1]/body[1]/div[1]/span[1]":{"x":25,"y":60,"width":20,"height":10}
        }})
        .to_string(),
    )
    .expect("measurements");
    fs::write(dir.path().join("app.js"),r#"
const [el, rtl, visible, partial] = document.querySelectorAll('div');
window.scrollTo(3, 5);
const events = [];
const log = () => document.body.dataset.events = events.join(',');
document.addEventListener('scroll', () => { events.push('bubbled'); log(); });
el.addEventListener('scroll', e => { events.push(e.target === el && !e.bubbles ? 'local' : 'wrong'); log(); });
const positions = [];
const capture = () => positions.push(el.scrollLeft, el.scrollTop);
const completion = el.scrollTo(500, 900);
capture();
el.scrollTo({top:240});
el.scrollBy({left:-45});
capture();
el.scroll({top:-20,behavior:'instant'});
capture();
el.scrollBy(-555, 15);
capture();
positions.push(window.scrollX, window.scrollY, document.querySelector('span').getBoundingClientRect().top);
const child = el.querySelector('span');
child.style.position = 'sticky';
if (Number.isNaN(child.getBoundingClientRect().top)) document.body.dataset.sticky = 'unknown';
positions.push(events.length);
positions.push((await completion).interrupted);
try { await el.scrollTo({behavior:'invalid'}); } catch (e) { positions.push(e.name); }
try { await el.scroll(42); } catch (e) { positions.push(e.name); }
const unexpected = () => document.body.dataset.unproven = 'done';
el.scrollTo({behavior:'smooth',top:500}).then(unexpected);
rtl.scrollTo(20,20).then(unexpected);
visible.scrollTo(20,20).then(unexpected);
partial.scrollTo({top:10}).then(unexpected);
el.scrollBy({left:NaN}).then(unexpected);
document.documentElement.scrollTo(20,20).then(unexpected);
document.querySelector('section').scrollBy(10,10).then(unexpected);
capture();
document.body.dataset.result = positions.join(',');
"#).expect("compiled client");
    fs::write(&html,r#"<!doctype html><html><head><script type="module" src="./app.js"></script></head><body>
<div style="overflow:auto"><span>Child</span></div><div style="overflow:auto;direction:rtl"></div><div></div><div style="overflow:hidden"></div><section></section></body></html>"#).expect("document");
    let output = BrowserlessRenderer::new()
        .execute_browserless(&BrowserlessExecutionJob {
            artifact_root: dir.path().to_owned(),
            html,
            width: 800,
            height: 600,
            measurement_feedback: Some(measurements),
            document_scripts: true,
            state: json!({"environment": {}}),
            ..BrowserlessExecutionJob::default()
        })
        .expect("execution")
        .output;
    assert_eq!(output["completedWithoutFatalError"], true, "{output}");
    let html = output["html"].as_str().expect("html");
    assert!(
        html.contains(
            r#"data-result="200,240,155,240,155,0,0,15,3,5,40,0,false,TypeError,TypeError,0,15""#
        ),
        "{html}"
    );
    assert!(html.contains(r#"data-events="local""#), "{html}");
    assert!(!html.contains("data-unproven"), "{html}");
    assert_eq!(output["measurementReads"]["unresolvedScrolls"], 7);
    assert_eq!(output["measurementReads"]["elementScrollMoved"], true);
    assert!(html.contains(r#"data-sticky="unknown""#), "{html}");
    assert_eq!(output["measurementReads"]["nonFiniteAnswers"]["count"], 1);
}
