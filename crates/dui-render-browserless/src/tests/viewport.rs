//! Viewport scrolling, the sweep and intersection delivery.

use super::*;

#[test]
fn intersection_observer_continuations_finish_before_post_settle_timers() {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(&build).expect("build");
    let measurements = directory.path().join("measurements.json");
    fs::write(
        &measurements,
        serde_json::to_vec_pretty(&serde_json::json!({
            "round": 1,
            "boxes": {
                "/html[1]/body[1]/div[1]": {"x": 0, "y": 800, "width": 800, "height": 100}
            },
            "lookups": []
        }))
        .expect("measurements json"),
    )
    .expect("measurements");
    let html = build.join("index.html");
    fs::write(
        &html,
        r#"<!doctype html><html><head></head><body><div id="target">target</div></body></html>"#,
    )
    .expect("html");
    fs::write(
        build.join("app.js"),
        r#"const target = document.getElementById('target');
const observer = new IntersectionObserver((entries) => {
  if (!entries.length || !entries[0].isIntersecting) return;
  Promise.resolve()
    .then(() => Promise.resolve())
    .then(() => {
      const marker = document.createElement('div');
      marker.id = 'scroll-marker';
      marker.textContent = 'scroll mutation';
      document.body.appendChild(marker);
    });
  setTimeout(() => {
    document.body.setAttribute('data-' + 'late-timer', 'yes');
  }, 1000);
});
observer.observe(target);
"#,
    )
    .expect("module");
    let job = BrowserlessExecutionJob {
        served: false,
        served_address: None,
        time_zone: dui_ports::TimeZone::Utc,
        fixed_now: None,
        artifact_root: build.clone(),
        html,
        module: Some("app.js".into()),
        project_root: None,
        base_url: "https://dui.local/".into(),
        width: 800,
        height: 600,
        state: serde_json::json!({"environment": {"resources": {}}}),
        bootstrap_js: None,
        measurement_feedback: Some(measurements),
        probe_global: None,
        document_scripts: true,
        shell_classic_scripts: false,
        timeout: Duration::from_secs(10),
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    };
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer.execute_browserless(&job).expect("execution");
    assert_eq!(output.output["settled"], true, "{}", output.output);
    assert_eq!(
        output.output["viewportScrollThrough"]["scrolled"],
        serde_json::json!(true),
        "{}",
        output.output["viewportScrollThrough"]
    );
    let html = output.output["html"].as_str().expect("html");
    assert!(html.contains(r#"id="scroll-marker""#), "{html}");
    assert!(html.contains("data-late-timer"), "{html}");
    assert!(
        output.output["timeStates"]["offered"]
            .as_array()
            .expect("offered time states")
            .iter()
            .any(|state| state["id"] == serde_json::json!("t1000")),
        "{}",
        output.output["timeStates"]
    );
    let marker = tree_node_with_id(&output.output["tree"], "scroll-marker")
        .expect("scroll marker in serialized tree");
    assert!(
        marker.get("timeDependent").is_none(),
        "scroll mutation was stamped as time-dependent: {marker}"
    );
}

#[test]
fn animation_frame_requested_by_a_scroll_listener_belongs_to_the_scroll_frame() {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(&build).expect("build");
    let measurements = directory.path().join("measurements.json");
    fs::write(
        &measurements,
        serde_json::to_vec_pretty(&serde_json::json!({
            "round": 1,
            "boxes": {
                "/html[1]/body[1]/div[1]": {"x": 0, "y": 0, "width": 800, "height": 40},
                "/html[1]/body[1]/div[2]": {"x": 0, "y": 40, "width": 800, "height": 40},
                "/html[1]/body[1]/div[3]": {"x": 0, "y": 1400, "width": 800, "height": 100}
            },
            "lookups": []
        }))
        .expect("measurements json"),
    )
    .expect("measurements");
    let html = build.join("index.html");
    fs::write(
            &html,
            r#"<!doctype html><html><head></head><body><div id="bar">bar</div><div id="animated">animated</div><div id="far">far</div></body></html>"#,
        )
        .expect("html");
    fs::write(
        build.join("app.js"),
        r#"const bar = document.getElementById('bar');
const animated = document.getElementById('animated');
let queued = false;
const update = () => {
  if (window.scrollY > 60) bar.classList.add('scrolled');
  else bar.classList.remove('scrolled');
  queued = false;
  if (window.scrollY > 60 && !animated.hasAttribute('data-step')) {
    requestAnimationFrame(() => animated.setAttribute('data-step', 'next-frame'));
  }
};
document.addEventListener('scroll', () => {
  bar.dataset.positions = (bar.dataset.positions || '') + scrollY + ',';
  if (!queued) {
    queued = true;
    requestAnimationFrame(update);
  }
}, { passive: true });
update();
new IntersectionObserver(() => {}).observe(document.getElementById('far'));
// A quiet no-op timer past the settle window: the viewport scroll-through then runs
// after settle, as it does after any page's boot timers.
setTimeout(() => {}, 600);
"#,
    )
    .expect("module");
    let job = BrowserlessExecutionJob {
        served: false,
        served_address: None,
        time_zone: dui_ports::TimeZone::Utc,
        fixed_now: None,
        artifact_root: build.clone(),
        html,
        module: Some("app.js".into()),
        project_root: None,
        base_url: "https://dui.local/".into(),
        width: 800,
        height: 600,
        state: serde_json::json!({"environment": {"resources": {}}}),
        bootstrap_js: None,
        measurement_feedback: Some(measurements),
        probe_global: None,
        document_scripts: true,
        shell_classic_scripts: false,
        timeout: Duration::from_secs(10),
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    };
    let mut renderer = BrowserlessRenderer::new();
    let output = renderer.execute_browserless(&job).expect("execution");
    assert_eq!(output.output["settled"], true, "{}", output.output);
    assert_eq!(
        output.output["viewportScrollThrough"]["scrolled"],
        serde_json::json!(true),
        "{}",
        output.output["viewportScrollThrough"]
    );
    // HTML "update the rendering": scroll steps fire `scroll`, then the same update
    // runs the animation frame callbacks requested so far. The listener's frame is
    // part of each scroll, so the restored top position leaves no `scrolled` class
    // and no time-dependent value behind.
    let bar = tree_node_with_id(&output.output["tree"], "bar").expect("bar in tree");
    assert!(
        bar.get("timeDependent").is_none(),
        "scroll-frame callback was stamped as time-dependent: {bar}"
    );
    assert_eq!(bar["attributes"]["data-positions"], "300,600,900,0,");
    assert_eq!(bar["attributes"]["class"], serde_json::json!(""), "{bar}");
    // A frame requested from that frame callback is the next frame of an animation:
    // it is a later state and stays time-dependent.
    let animated = tree_node_with_id(&output.output["tree"], "animated").expect("animated in tree");
    assert_eq!(
        animated.get("timeDependent"),
        Some(&serde_json::json!(true)),
        "{animated}"
    );
}

pub(super) fn run_sweep_fixture(script: &str, state: serde_json::Value) -> serde_json::Value {
    let directory = tempfile::tempdir().expect("fixture");
    let build = directory.path().join("build");
    fs::create_dir_all(&build).expect("build");
    let measurements = directory.path().join("measurements.json");
    fs::write(
        &measurements,
        serde_json::to_vec_pretty(&serde_json::json!({
            "round": 1,
            "boxes": {
                "/html[1]/body[1]/div[1]": {"x": 0, "y": 0, "width": 800, "height": 40},
                "/html[1]/body[1]/div[2]": {"x": 0, "y": 40, "width": 800, "height": 40},
                "/html[1]/body[1]/div[3]": {"x": 0, "y": 1400, "width": 800, "height": 100}
            },
            "lookups": []
        }))
        .expect("measurements json"),
    )
    .expect("measurements");
    let html = build.join("index.html");
    fs::write(
            &html,
            r#"<!doctype html><html><head></head><body><div id="bar">bar</div><div id="clock">clock</div><div id="far">far</div></body></html>"#,
        )
        .expect("html");
    fs::write(build.join("app.js"), script).expect("module");
    let job = BrowserlessExecutionJob {
        served: false,
        served_address: None,
        time_zone: dui_ports::TimeZone::Utc,
        fixed_now: None,
        artifact_root: build.clone(),
        html,
        module: Some("app.js".into()),
        project_root: None,
        base_url: "https://dui.local/".into(),
        width: 800,
        height: 600,
        state,
        bootstrap_js: None,
        measurement_feedback: Some(measurements),
        probe_global: None,
        document_scripts: true,
        shell_classic_scripts: false,
        timeout: Duration::from_secs(10),
        wall_backstop: None,
        memory_cap_bytes: 512 * 1024 * 1024,
        output_size_cap_bytes: 64 * 1024 * 1024,
        opened_with: None,
        cancellation: None,
    };
    let mut renderer = BrowserlessRenderer::new();
    renderer
        .execute_browserless(&job)
        .expect("execution")
        .output
}

#[test]
fn work_caused_by_the_viewport_sweep_is_not_a_time_state() {
    let script = r#"const bar = document.getElementById('bar');
document.addEventListener('scroll', () => {
  setTimeout(() => { bar.dataset.at = String(scrollY); }, 100);
  setTimeout(() => setTimeout(() => { bar.dataset.chained = 'yes'; }, 50), 100);
}, { passive: true });
new IntersectionObserver(() => {}).observe(document.getElementById('far'));
setTimeout(() => { document.getElementById('clock').dataset.tick = 'app'; }, 2000);
"#;
    let output = run_sweep_fixture(
        script,
        serde_json::json!({"environment": {"resources": {}}}),
    );
    assert_eq!(output["settled"], true, "{output}");
    assert_eq!(output["viewportScrollThrough"]["scrolled"], true);
    let times = &output["timeStates"];
    let offered: Vec<_> = times["offered"]
        .as_array()
        .expect("times")
        .iter()
        .map(|state| state["timeMs"].clone())
        .collect();
    assert_eq!(
        offered,
        [serde_json::json!(500), serde_json::json!(2000)],
        "{times}"
    );
    assert_eq!(times["capped"], false);
    assert_eq!(times["beyondHorizon"], false);
    // The sweep's listeners still ran and changed the combined document.
    let bar = tree_node_with_id(&output["tree"], "bar").expect("bar in tree");
    assert_eq!(bar["attributes"]["data-at"], "0", "{bar}");
    assert_eq!(bar["attributes"]["data-chained"], "yes", "{bar}");
    assert_eq!(
        bar.get("timeDependent"),
        Some(&serde_json::json!(true)),
        "{bar}"
    );
    let selected = run_sweep_fixture(
        script,
        serde_json::json!({"environment": {"resources": {}}, "executionTime": {"selection": "time", "timeMs": 2100}}),
    );
    assert_eq!(
        selected["timeStates"]["selectionError"], "not-an-offered-due-time",
        "{}",
        selected["timeStates"]
    );
}

#[test]
fn unchanged_viewport_does_not_start_a_timed_screen() {
    let result = run_timer_fixture(&order_recorder(
        r#"
mark('boot');
window.addEventListener('scroll', () => setTimeout(() => mark('spurious'), 1200));
window.scrollTo(0, 0);
window.scrollTo({left: -2});
window.scrollTo({});
"#,
    ));
    assert_eq!(order_attribute(&result), "boot;");
    assert_eq!(
        result["timeStates"]["offered"]
            .as_array()
            .expect("states")
            .len(),
        1
    );
}

#[test]
fn unsupported_viewport_scroll_does_not_report_instant_motion() {
    let result = run_timer_fixture(&order_recorder(
        r#"
window.addEventListener('scroll', () => mark(scrollX + ',' + scrollY));
window.scrollTo({left: 2, top: 3, behavior: 'instant'});
window.scrollTo({left: 2, behavior: 'smooth'});
window.scrollTo({top: 40, behavior: 'smooth'});
window.scrollTo(0, Infinity);
window.scrollTo({left: NaN});
mark('final:' + pageXOffset + ',' + pageYOffset);
"#,
    ));
    assert_eq!(order_attribute(&result), "2,3;final:2,3;");
    assert_eq!(result["measurementReads"]["unresolvedScrolls"], 3);
}

#[test]
fn viewport_scroll_preserves_omitted_axes_and_reentrant_listener_context() {
    let result = run_timer_fixture(&order_recorder(
        r#"
window.addEventListener('scroll', e => {
  if (e.target !== document) throw Error('target');
  mark(scrollX + ',' + scrollY);
  if (scrollY === 15) {
    scrollTo({top: 18});
    requestAnimationFrame(() => mark('frame'));
  }
});
setTimeout(() => {
  scrollTo(4, 6);
  scrollTo({top: 15});
  scrollTo({top: 18});
  scrollTo({left: 0});
}, 800);
"#,
    ));
    assert_eq!(order_attribute(&result), "4,6;4,15;4,18;0,18;frame;");
    let times = result["timeStates"]["offered"].as_array().expect("states");
    assert_eq!(times.len(), 2, "{times:?}");
    assert_eq!(times[1]["timeMs"], 800);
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
        serde_json::json!({"environment":{"resources":{}}}),
    );
    assert_eq!(
        order_attribute(&out),
        "at300;read300;at600;read600;at900;read900;at0;read0;"
    );
    assert_eq!(
        out["viewportScrollThrough"],
        serde_json::json!({"scrolled":true,"positions":4,"scrollHeight":1500})
    );
}
