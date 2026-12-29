//! Check the action boundary through the application-facing worker bundle.
use super::{
    Value, order_attribute, order_recorder, run_prepared_fixture, viewport::run_sweep_fixture,
};
use serde_json::json;

fn probe(body: &str) -> Value {
    run_prepared_fixture(
        &order_recorder(body),
        json!({"environment":{"resources":{}}}),
        &[],
        Some("steps"),
        None,
    )
}

#[test]
fn drive_observes_finished_tasks_and_stops_when_no_action_remains() {
    let out = probe(
        r#"
        let step = 0;
        setTimeout(() => mark('boot'), 10);
        window.steps = {
          __duiProbeInternalDrive() {
            mark('step' + (++step));
            if (step === 3) return false;
            setTimeout(() => Promise.resolve().then(() => mark('render' + step)), 5);
            return true;
          },
          __duiProbeInternalFinalize() { mark('end'); }
        };"#,
    );
    assert_eq!(
        order_attribute(&out),
        "boot;step1;render1;step2;render2;step3;end;"
    );
    assert_eq!(out["timerDrain"]["remaining"], 0);
    assert_eq!(
        out["viewportScrollThrough"],
        json!({"scrolled":false,"scrollHeight":0,"positions":0})
    );
}

#[test]
fn a_throwing_action_still_finalizes_and_reports_both_exceptions() {
    let out = probe(
        r#"
        window.steps = {
            __duiProbeInternalDrive(){
                mark('drive');
                if (performance.now() === 0) {
                    setTimeout(() => mark('completed'), 17);
                    return true;
                }
                throw new Error('stopped');
            },
            __duiProbeInternalFinalize(){mark('end');throw new Error('incomplete');}
        };"#,
    );
    assert_eq!(order_attribute(&out), "drive;completed;drive;end;");
    assert_eq!(out["timerDrain"]["virtualNow"], 17);
    let faults = out["uncaughtErrors"].as_array().expect("uncaught");
    assert_eq!(faults.len(), 2, "{faults:?}");
    assert_eq!(faults[0]["type"], "route-probe-drive-error");
    assert_eq!(faults[0]["message"], "stopped");
    assert_eq!(faults[1]["type"], "route-probe-finalize-error");
    assert_eq!(faults[1]["message"], "incomplete");
    assert_eq!(out["timerDrain"]["remaining"], 0);
}

#[test]
fn an_endless_route_probe_is_bounded_and_then_finalized() {
    let out = probe(
        r#"
        let step = 0;
        window.steps = {
            __duiProbeInternalDrive() { return ++step; },
            __duiProbeInternalFinalize() { mark('count=' + step); },
        };"#,
    );
    assert_eq!(order_attribute(&out), "count=128;");
}

#[test]
fn the_final_scroll_returns_to_the_top_after_timers_at_each_stop() {
    let out = run_sweep_fixture(
        &order_recorder(
            r#"
        new IntersectionObserver(()=>{}).observe(document.getElementById('far'));
        document.addEventListener('scroll', () => {
          const position = scrollY;
          mark('at' + position);
          setTimeout(() => mark('read' + scrollY), 5);
        });"#,
        ),
        json!({"environment":{"resources":{}}}),
    );
    assert_eq!(
        order_attribute(&out),
        "at300;read300;at600;read600;at900;read900;at0;read0;"
    );
    assert_eq!(
        out["viewportScrollThrough"],
        json!({"scrolled":true,"positions":4,"scrollHeight":1500})
    );
}

#[test]
fn reverse_host_completion_preserves_call_order_rejections_and_nested_work() {
    let root = tempfile::tempdir().expect("worker files");
    let html = root.path().join("index.html");
    std::fs::write(&html, "<body></body>").expect("document");
    // These promises belong to the host, outside the page's virtual queue.
    let result = std::process::Command::new("node")
        .current_dir(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../adapters/browserless-execute"
        ))
        .args([
            "--input-type=module",
            "--eval",
            r#"
import { hostTaskBoundary, hostWork } from './time/instant-host.mts';
const a = Promise.withResolvers(), b = Promise.withResolvers();
const order = [];
await hostTaskBoundary();
order.push('quiet');
hostWork(a.promise).then(value => {
  order.push(value);
  const nested = Promise.withResolvers();
  hostWork(nested.promise).then(value => order.push(value));
  setImmediate(() => nested.resolve('nested'));
});
hostWork(b.promise).catch(error => order.push(error.message));
b.reject(new Error('second'));
setImmediate(() => a.resolve('first'));
await hostTaskBoundary();
order.push('done');
console.log(JSON.stringify(order));
"#,
            "--",
            "worker.mjs",
            "--html",
        ])
        .arg(&html)
        .output()
        .expect("exercise the worker's host task boundary");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let order: Value = serde_json::from_slice(&result.stdout).expect("host results");
    assert_eq!(order, json!(["quiet", "first", "second", "nested", "done"]));
}
