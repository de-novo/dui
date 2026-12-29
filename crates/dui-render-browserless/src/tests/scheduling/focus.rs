//! A focus check belongs to the current document and may run arbitrary
//! listeners. Their mutations and explicit cancellations survive replay.
use super::*;
use serde_json::json;

#[test]
fn shadow_mutations_keep_their_time_across_focus_and_timer_checkpoints() {
    for (trigger, event) in [
        (
            "field.focus(); field.disabled = true; setTimeout(change, 600);",
            "timer",
        ),
        (
            "field.onblur = change; setTimeout(() => { field.focus(); field.disabled = true; }, 600);",
            "blur",
        ),
        (
            "setTimeout(() => {}, 100); setTimeout(change, 600);",
            "earlier timer",
        ),
    ] {
        let out = run_timer_fixture(&format!(
            r#"const host = document.body.appendChild(document.createElement('div'));
host.id = 'host';
const root = host.attachShadow({{mode:'open'}});
const marker = root.appendChild(document.createElement('div'));
marker.id = 'marker';
const field = document.body.appendChild(document.createElement('input'));
function change() {{
    marker.className = 'changed';
    Promise.resolve().then(() => {{
        const added = marker.appendChild(document.createElement('span'));
        added.id = 'added';
    }});
}}
{trigger}"#
        ));
        let host = tree_node_with_id(&out["tree"], "host").expect("shadow host");
        let marker = &host["shadowBoundary"]["children"][0];
        let child = &marker["children"][0];
        assert_eq!(marker["attributes"]["class"], "changed", "{event}: {host}");
        assert_eq!(child["attributes"]["id"], "added", "{event}: {host}");
        assert_eq!(marker["timeDependent"], true, "{event}: {host}");
        assert_eq!(child["timeDependent"], true, "{event}: {host}");
    }
}

#[test]
fn an_explicit_blur_abort_after_a_scheduled_response_is_not_a_timeout() {
    let out = run_selected_fixture(
        focus_timers::ABORT_ON_BLUR,
        json!({
            "resources":{"/ready":{"status":200,"body":[]}},
            "_duiReplay":{"observe":true,"schedule":{
                "paths":["/ready"],
                "sources":[null,"fetch","event-source","web-socket","timeout","interval"],
                "kinds":[null,"response","open","message","disconnect","tick"],
                "tasks":[{"channel":1,"token":1,"index":0,"source":1,"kind":1,
                    "delay":600,"data":null,"signal":"response","state":0}]
            }}
        }),
        &[],
    );
    let html = out["html"].as_str().expect("html");
    assert!(
        html.contains(r#"data-aborted="true""#),
        "{html} {}",
        out["network"]
    );
    assert!(
        html.contains(r#"data-rejected="lost-focus""#),
        "{html} {}",
        out["network"]
    );
    assert_eq!(out["network"]["pending"], json!([]));
}

#[test]
fn an_unanswered_request_keeps_its_late_timer_timeout_pending() {
    let out = run_timer_fixture(
        r#"const controller = new AbortController();
fetch('/waiting', {signal: controller.signal}).catch(() => document.body.dataset.rejected = 'yes');
setTimeout(() => { controller.abort('late'); document.body.dataset.timer = 'yes'; }, 600);"#,
    );
    let html = out["html"].as_str().expect("html");
    assert!(html.contains(r#"data-timer="yes""#), "{html}");
    assert!(!html.contains("data-rejected"), "{html}");
    assert_eq!(
        out["network"]["pending"].as_array().expect("pending").len(),
        1
    );
}

#[test]
fn selecting_the_shown_time_keeps_the_same_blur_reaction() {
    let script = focus_timers::LATE_FOCUS;
    for selection in [
        json!({"selection":"shown"}),
        json!({"selection":"time","timeMs":600}),
    ] {
        let out = run_selected_fixture(script, json!({"executionTime":selection}), &[]);
        let html = out["html"].as_str().expect("html");
        assert_eq!(
            out["timeStates"]["selection"]["timeMs"], 600,
            "{}",
            out["timeStates"]
        );
        assert!(
            html.contains(r#"data-visible="blurred""#),
            "{selection}: {html}"
        );
        assert!(html.contains(r#"data-done="yes""#), "{selection}: {html}");
    }
}
