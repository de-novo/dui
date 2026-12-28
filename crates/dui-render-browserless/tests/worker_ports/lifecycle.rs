use super::{fixtures, json, observe};

#[test]
fn onmessage_assignment_starts_delivery_and_onmessageerror_does_not() {
    observe(
        fixtures::ACTIVATION,
        "",
        json!(["start", [1, true, true], [2, true, true]]),
    );
}

#[test]
fn disposal_preserves_a_queued_packet_and_the_queue_of_the_port_it_carries() {
    let report = observe(
        fixtures::CARRIED,
        fixtures::NESTED_WRITER,
        json!(["ready", [true, true, true, true], "inner"]),
    );
    let worker = &report["network"]["workers"][0];
    assert_eq!(worker["status"], "terminated");
    assert_eq!(worker["sent"], 1);
}

#[test]
fn worker_port_listeners_checkpoint_and_report_in_the_receiving_global() {
    let report = observe(
        fixtures::ERROR_PAGE,
        fixtures::ERROR_WORKER,
        json!(["checkpoint", ["caught", true, "listener"]]),
    );
    let worker = &report["network"]["workers"][0];
    assert_eq!(worker["errors"], 0);
    assert_eq!(worker["received"], 1);
    assert_eq!(worker["sent"], 2);
}

#[test]
fn a_worker_closing_itself_finishes_the_current_task_and_its_microtasks() {
    let report = observe(
        fixtures::CLOSE_PAGE,
        fixtures::CLOSING_WORKER,
        json!([[
            "port-before",
            "port-current",
            "port-microtask",
            "worker-done"
        ]]),
    );
    let worker = &report["network"]["workers"][0];
    assert_eq!(worker["status"], "closed");
    assert_eq!(worker["sent"], 1);
}

#[test]
fn a_disabled_queue_is_bounded_before_any_buffer_or_port_is_neutered() {
    let report = observe(
        r#"
const full = new MessageChannel();
for (let i = 0; i < 8192; ++i) full.port1.postMessage(i);
const spare = new MessageChannel(), bytes = new ArrayBuffer(8);
record([attempt(() => full.port1.postMessage(0,[bytes,spare.port1])),bytes.byteLength]);
full.port2.close();
spare.port2.onmessage = e => record(e.data);
spare.port1.postMessage("still live");
"#,
        "",
        json!([["QuotaExceededError", 8], "still live"]),
    );
    assert_eq!(report["missingBrowserApis"], json!(["MessagePort"]));
}
