//! MessageChannel and explicit MessagePort queues across built page realms.
//! The application records only events that actually ran in the bounded job.
use dui_ports::{BrowserlessExecutionJob, Renderer};
use dui_render_browserless::BrowserlessRenderer;
use serde_json::{Value, json};

#[path = "worker_ports/fixtures.rs"]
mod fixtures;
#[path = "worker_ports/lifecycle.rs"]
mod lifecycle;

#[track_caller]
fn observe(page: &str, worker: &str, expected: Value) -> Value {
    let dir = tempfile::tempdir().expect("artifact root");
    fixtures::build(dir.path(), page, worker);
    let job = BrowserlessExecutionJob {
        html: dir.path().join("index.html"),
        artifact_root: dir.path().to_path_buf(),
        base_url: "https://dui.invalid/".into(),
        document_scripts: true,
        state: json!({"environment": {}}),
        ..Default::default()
    };
    let report = BrowserlessRenderer::new()
        .execute_browserless(&job)
        .expect("execute application")
        .output;
    assert_eq!(report["completedWithoutFatalError"], true, "{report}");
    assert_eq!(report["settled"], true, "{report}");
    assert_eq!(report["errors"], json!([]), "{}", report["html"]);
    assert_eq!(report["network"]["failed"], json!([]), "{report}");
    assert_eq!(report["network"]["pending"], json!([]), "{report}");
    let text = report["html"]
        .as_str()
        .and_then(|html| html.split_once(r#"<pre id="out">"#))
        .and_then(|(_, tail)| tail.split_once("</pre>"))
        .map(|(text, _)| text)
        .expect("output element");
    let actual: Value = serde_json::from_str(text)
        .unwrap_or_else(|error| panic!("missing event evidence: {error}\n{report}"));
    assert_eq!(actual, expected, "{}", report["network"]);
    report
}

#[test]
fn listeners_wait_for_start_and_another_port_can_enable_the_queue() {
    observe(
        fixtures::PAUSED,
        "",
        json!(["sync", "enable", 1, "tick1", 2, "tick2", 3, "tick3"]),
    );
}

#[test]
fn a_transferred_queue_starts_disabled_even_if_the_old_port_was_running() {
    observe(
        fixtures::MOVES,
        "",
        json!([[true, true, true], "start", 1, 2, 3, 4]),
    );
}

#[test]
fn data_and_frozen_ports_share_one_graph_in_transfer_list_order() {
    observe(
        fixtures::ALIASES,
        "",
        json!([
            [0, "DataCloneError"],
            [
                2,
                true,
                true,
                true,
                true,
                true,
                true,
                8,
                true,
                true,
                true,
                "TypeError",
                true,
                true,
                null,
                "",
                ""
            ],
            "first",
            "second"
        ]),
    );
}

#[test]
fn conversion_and_clone_failures_leave_buffers_and_ports_available() {
    observe(
        fixtures::INVALID,
        "",
        json!([
            "finished",
            [
                "DataCloneError",
                "DataCloneError",
                "DataCloneError",
                "TypeError",
                "DataCloneError",
                "DataCloneError",
                "DataCloneError",
                "Error",
                11
            ],
            "read",
            [11, 0, "DataCloneError", true],
            "still live",
            "survived"
        ]),
    );
}

#[test]
fn nested_getters_can_move_a_port_before_the_outer_transfer_commits() {
    observe(
        fixtures::REENTRANT,
        "",
        json!([["DataCloneError", 8, true], "inner transfer", "ping"]),
    );
}

#[test]
fn closing_a_sender_keeps_written_data_and_still_serializes_further_transfers() {
    observe(
        fixtures::CLOSE,
        "",
        json!([
            [
                "DataCloneError",
                "ok",
                "DataCloneError",
                0,
                "ok",
                "DataCloneError"
            ],
            "written",
            "done"
        ]),
    );
}

#[test]
fn trusted_delivery_and_implicit_start_do_not_call_user_overrides() {
    observe(
        fixtures::INTERFACES,
        "",
        json!([
            [
                true,
                true,
                true,
                "[object MessagePort]",
                1,
                0,
                false,
                null,
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError",
                "TypeError"
            ],
            [true, true, true, 2, true, false, false, true, true]
        ]),
    );
}

#[test]
fn fresh_and_nested_frames_receive_local_wrappers_and_detached_frames_stay_silent() {
    observe(
        fixtures::FRAMES,
        "",
        json!([
            [true, true, true, true, true, true],
            [true, true, true, true, true, true],
            ["fresh", true]
        ]),
    );
}

#[test]
fn a_module_worker_can_relay_a_port_and_send_a_new_one_before_evaluation_finishes() {
    let report = observe(
        fixtures::EXCHANGE,
        fixtures::ECHO,
        json!([
            0,
            [
                [true, true, true, true, true, 42, true],
                true,
                true,
                true,
                true,
                true
            ],
            "queued",
            "after",
            "reply:local"
        ]),
    );
    let worker = &report["network"]["workers"][0];
    assert_eq!(worker["received"], 1);
    assert_eq!(worker["sent"], 1);
    assert_eq!(worker["status"], "ready");
}

#[test]
fn disposing_a_worker_cancels_its_replies_but_not_an_independent_paused_packet() {
    for kind in ["classic", "module"] {
        for action in ["live", "terminate", "remove"] {
            let page = format!(
                "const kind = '{kind}', action = '{action}';\n{}",
                fixtures::DISPOSAL
            );
            let live = action == "live";
            let replies = if live {
                json!([[
                    "port-fresh",
                    "port-written",
                    "worker-fresh",
                    "worker-later",
                    "worker-ready"
                ]])
            } else {
                json!([["port-written", "worker-ready"]])
            };
            let report = observe(&page, fixtures::WRITER, replies);
            let worker = &report["network"]["workers"][0];
            assert_eq!(worker["status"], if live { "ready" } else { "terminated" });
            assert_eq!(worker["received"], if live { 2 } else { 1 });
            assert_eq!(worker["sent"], if live { 3 } else { 1 });
        }
    }
}
