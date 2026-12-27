use super::*;

#[test]
fn no_worker_replay_without_the_reviewed_files() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let error = crate::web_api::wpt::run_worker(&[], root, root)
        .expect_err("empty manifest must fail before staging");
    assert!(error.to_string().contains("harness missing"));
}

#[test]
fn require_one_local_classic_worker_and_its_exact_ordered_imports() {
    let source = source();
    let harness = digest(b"harness");
    let (wrapper, entry) = worker::Entry::wrappers("url/a.any", &harness).expect("wrappers");
    let script = digest(entry.script.as_bytes());
    let page = Page {
        source: &source,
        window: "/url/a.any.html".into(),
        worker: "/url/a.any.worker.html".into(),
        expected: identities(&["alpha", "beta"]),
        wrapper,
        entry: Some(entry),
    };
    let app = Path::new("wpt-app");
    let href = format!("{ORIGIN}/url/a.any.worker.html");
    let worker = format!("{ORIGIN}/url/a.any.worker.js");
    let valid = json!({
        "input":{"width":390,"height":844,"baseUrl":href,"isSecureContext":true,
            "root":app,"projectRoot":app,"html":app.join("url/a.any.worker.html")},
        "location":{"href":href},"settledUrl":href,"settled":true,"completedWithoutFatalError":true,
        "failure":null,"moduleError":null,"errors":[],"reportedErrors":[],"loggedErrors":[],"uncaughtErrors":[],
        "missingBrowserApis":["SharedWorker"],
        "documentScripts":{"executedExternalScriptCount":1,"executedInlineScriptCount":1,"failures":[]},
        "network":{"answered":[
            {"type":"script","url":format!("{ORIGIN}/{HARNESS}"),"source":"local-file","file":app.join(HARNESS)},
            {"type":"Worker","url":worker,"source":"local-file","file":app.join("url/a.any.worker.js"),
                "workerId":1,"sha256":script},
            {"type":"worker-import","url":format!("{ORIGIN}/{HARNESS}"),"source":"local-file",
                "file":app.join(HARNESS),"workerId":1,"sha256":harness},
            {"type":"worker-import","url":format!("{ORIGIN}/url/a.any.js"),"source":"local-file",
                "file":app.join("url/a.any.js"),"workerId":1,"sha256":digest(b"example")}
        ],"pending":[],"failed":[],"workers":[
            {"id":1,"name":"","url":worker,"type":"classic","status":"ready","received":0,"sent":8,"errors":0}
        ]}
    });
    let check = |value: &Value| check_run(value, app, app, &page, CELLS[0]);
    assert_eq!(check(&valid).expect("distinct SharedWorker gap"), Some(8));
    let mut available = valid.clone();
    available["missingBrowserApis"] = json!([]);
    assert_eq!(check(&available).expect("no missing API"), Some(8));
    let mut deferred = valid.clone();
    deferred["documentScripts"]["executedDeferredScriptCount"] = json!(1);
    assert!(check(&deferred).is_err());
    for (pointer, broken) in [
        ("/input/baseUrl", json!(format!("{ORIGIN}{}", page.window))),
        ("/input/projectRoot", json!("other-project")),
        ("/input/projectRoot", Value::Null),
        ("/input/html", json!(app.join("url/a.any.html"))),
        ("/missingBrowserApis", Value::Null),
        ("/missingBrowserApis", json!(["Worker"])),
        (
            "/missingBrowserApis",
            json!(["SharedWorker", "Worker.onerror"]),
        ),
        (
            "/missingBrowserApis",
            json!(["SharedWorker", "SharedWorker"]),
        ),
        ("/documentScripts/executedExternalScriptCount", json!(2)),
        ("/documentScripts/executedInlineScriptCount", json!(0)),
        ("/documentScripts/failures", json!(["missing harness"])),
        ("/network/pending", json!([{"type":"Worker"}])),
        ("/network/failed", json!([{"type":"worker-import"}])),
        ("/network/answered/0/type", json!("worker-import")),
        ("/network/answered/1/file", json!(app.join("url/a.any.js"))),
        (
            "/network/answered/1/sha256",
            json!(digest(b"another entry")),
        ),
        (
            "/network/answered/2/sha256",
            json!(digest(b"other harness")),
        ),
        ("/network/answered/3/sha256", json!(digest(b"stale test"))),
        ("/network/answered/3/source", json!("declared")),
        ("/network/answered/3/type", json!("script")),
        ("/network/answered/3/workerId", json!(2)),
        (
            "/network/answered/3/url",
            json!(format!("{ORIGIN}/url/b.any.js")),
        ),
        ("/network/workers", json!([])),
        ("/network/workers/0/id", json!(2)),
        ("/network/workers/0/type", json!("module")),
        ("/network/workers/0/url", json!(href)),
        ("/network/workers/0/status", json!("pending")),
        ("/network/workers/0/name", json!("other")),
        ("/network/workers/0/errors", json!(1)),
        ("/network/workers/0/sent", json!(0)),
        ("/network/workers/0/received", json!(1)),
    ] {
        let mut changed = valid.clone();
        *changed.pointer_mut(pointer).expect("field") = broken;
        assert!(check(&changed).is_err(), "{pointer}");
    }
    let mut reordered = valid.clone();
    reordered["network"]["answered"]
        .as_array_mut()
        .expect("imports")
        .swap(2, 3);
    assert!(check(&reordered).is_err());
    let mut extra = valid.clone();
    extra["network"]["workers"]
        .as_array_mut()
        .expect("workers")
        .push(valid["network"]["workers"][0].clone());
    assert!(check(&extra).is_err());
}

fn trace() -> Value {
    json!([
        {"type":"start"},
        {"type":"test_state","test":[0,"alpha",3,0,null]},
        {"type":"test_state","test":[0,"alpha",2,1,"Test timed out"]},
        {"type":"result","test":[0,"alpha",0,4,null]},
        {"type":"test_state","test":[1,"beta",3,0,null]},
        {"type":"test_state","test":[1,"beta",2,1,"Test timed out"]},
        {"type":"result","test":[1,"beta",1,4,"observed mismatch"]},
        {"type":"complete","status":0,"tests":[
            [0,"alpha",0,4,null],[1,"beta",1,4,"observed mismatch"]
        ]}
    ])
}

fn attach(mut tree: Value, wire: &str) -> Value {
    tree["attributes"]["data-worker"] = json!(wire);
    tree["props"]["data-worker"] = json!({"kind":"literal","value":wire});
    tree
}

fn verify(tree: Value, wire: &Value) -> Result {
    let root = attach(tree, &wire.to_string());
    let tests = Tree::Execution.read(&root, &identities(&["alpha", "beta"]))?;
    let sent = wire.as_array().expect("wire array").len() as u64;
    worker::reconcile(&root, &root, sent, &tests)
}

#[test]
fn worker_transcript_cannot_be_grafted_onto_a_window_document() {
    let source = source();
    let (wrapper, entry) = worker::Entry::wrappers("url/a.any", "harness").expect("wrappers");
    let observer = node("script", &[], vec![text(&entry.observer)]);
    let page = Page {
        wrapper,
        entry: Some(entry),
        ..window(&source)
    };
    let window = document(attach(table(), &trace().to_string()));
    for tree in [Tree::Execution, Tree::Model] {
        assert!(tree.read_document(&window, &page).is_err());
        let mut worker = window.clone();
        worker["children"][2] = observer.clone();
        tree.read_document(&worker, &page).expect("worker observer");
        worker["children"][2]["children"][0] = text("placeholder");
        assert!(tree.read_document(&worker, &page).is_err());
    }
}

#[test]
fn reconcile_worker_results_and_diagnostics_for_the_pinned_synchronous_tests() {
    verify(table(), &trace()).expect("real assertion failure remains observable");
    for (code, status, class) in [
        (2, "Timeout", "timeout"),
        (3, "Not Run", "notrun"),
        (
            4,
            "Optional Feature Unsupported",
            "optionalfeatureunsupported",
        ),
    ] {
        let mut wire = trace();
        wire[6]["test"] = json!([1, "beta", code, 4, null]);
        wire[7]["tests"][1] = wire[6]["test"].clone();
        let root = table_with_second(status, class);
        verify(root.clone(), &wire).expect("observed non-pass");
        let tests = Tree::Model
            .read(&root, &identities(&["alpha", "beta"]))
            .expect("model");
        assert_eq!(tests[1].status, status);
    }
}

#[test]
fn a_table_alone_or_an_inconsistent_delivery_cannot_prove_a_worker() {
    let tests = Tree::Execution
        .read(&table(), &identities(&["alpha", "beta"]))
        .expect("table");
    let wire = trace().to_string();
    let root = attach(table(), &wire);
    assert!(worker::reconcile(&table(), &table(), 8, &tests).is_err());
    assert!(worker::reconcile(&root, &table(), 8, &tests).is_err());
    assert!(worker::reconcile(&root, &root, 7, &tests).is_err());
    assert!(worker::reconcile(&root, &root, 9, &tests).is_err());
    let mut model = root.clone();
    model["props"]["data-worker"]["kind"] = json!("unresolved");
    assert!(worker::reconcile(&root, &model, 8, &tests).is_err());
    let stale = attach(table(), &wire.replace("alpha", "other"));
    assert!(worker::reconcile(&root, &stale, 8, &tests).is_err());
    let duplicate = attach(
        table(),
        &wire.replace(r#""status":0"#, r#""status":1,"status":0"#),
    );
    assert!(worker::reconcile(&duplicate, &duplicate, 8, &tests).is_err());
}

#[test]
fn reject_missing_duplicate_misordered_or_contradictory_worker_messages() {
    for (pointer, broken) in [
        ("/0/type", json!("unknown")),
        ("/1/test/0", json!(1)),
        ("/1/test/1", json!("other")),
        ("/1/test/4", json!("unexpected failure")),
        ("/1/test/4", json!("")),
        ("/2/test/2", json!(0)),
        ("/2/test/4", Value::Null),
        ("/2/test/4", json!("changed timeout")),
        ("/3/test/0", json!(1)),
        ("/3/test/1", json!("beta")),
        ("/3/test/2", json!(1)),
        ("/3/test/3", json!(1)),
        ("/6/test/4", json!("suppressed")),
        ("/7/status", json!(2)),
        ("/7/status", Value::Null),
        ("/7/tests", json!([])),
        ("/7/tests/0/2", json!(1)),
        ("/7/tests/1/4", Value::Null),
    ] {
        let mut wire = trace();
        *wire.pointer_mut(pointer).expect("message field") = broken;
        assert!(verify(table(), &wire).is_err(), "{pointer}");
    }
    for position in 0..8 {
        let mut wire = trace();
        wire.as_array_mut().expect("messages").remove(position);
        assert!(verify(table(), &wire).is_err(), "dropped {position}");
        let mut wire = trace();
        let dup = wire[position].clone();
        wire.as_array_mut().expect("messages").insert(position, dup);
        assert!(verify(table(), &wire).is_err(), "duplicated {position}");
    }
    let mut changed = trace();
    changed[3]["test"][4] = json!("");
    changed[7]["tests"][0][4] = json!("");
    assert!(
        verify(table(), &changed).is_err(),
        "unexpected pass message"
    );
    let mut changed = trace();
    changed[6]["test"][2] = json!(0);
    changed[7]["tests"][1][2] = json!(0);
    assert!(
        verify(table(), &changed).is_err(),
        "both messages hide a failure"
    );
    let mut changed = trace();
    changed[6]["test"][4] = Value::Null;
    changed[7]["tests"][1][4] = Value::Null;
    assert!(
        verify(table(), &changed).is_err(),
        "both messages hide a diagnostic"
    );
}
