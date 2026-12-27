use super::*;

mod dedicated;

fn identities(names: &[&str]) -> inputs::Expected {
    inputs::Expected {
        subtests: names.len(),
        sha256: digest(b"example"),
        names_sha256: digest(&serde_json::to_vec(names).expect("serialize subtest names")),
    }
}

fn text(value: &str) -> Value {
    json!({"kind":"text","value":value,"parts":[{"kind":"literal","value":value}]})
}

fn node(tag: &str, attrs: &[(&str, &str)], children: Vec<Value>) -> Value {
    let mut value =
        json!({"kind":"element","tag":tag,"attributes":{},"props":{},"children":children});
    for &(key, data) in attrs {
        value["attributes"][key] = json!(data);
        value["props"][key] = json!({"kind":"literal","value":data});
    }
    value
}

fn table() -> Value {
    table_with_second("Fail", "fail")
}

fn table_with_second(second: &str, second_class: &str) -> Value {
    let mut rows = vec![];
    let mut totals = vec![];
    for (name, label, class) in [("alpha", "Pass", "pass"), ("beta", second, second_class)] {
        let span = node("span", &[("class", class)], vec![text(label)]);
        let label_node = node(
            "label",
            &[],
            vec![node("input", &[], vec![]), text("1 "), span],
        );
        totals.push(node("div", &[], vec![label_node]));
        let details = node(
            "details",
            &[],
            vec![node("table", &[], vec![node("tr", &[], vec![])])],
        );
        rows.push(node(
            "tr",
            &[("class", &format!("overall-{class}"))],
            vec![
                node("td", &[("class", class)], vec![text(label)]),
                text(""),
                node("td", &[], vec![text(name)]),
                node(
                    "td",
                    &[],
                    vec![
                        text(if class == "fail" {
                            "observed mismatch"
                        } else {
                            ""
                        }),
                        node("pre", &[], vec![text("stack")]),
                        details,
                    ],
                ),
            ],
        ));
    }
    let ok = node("span", &[("class", "ok")], vec![text("OK")]);
    let summary = node(
        "section",
        &[("id", "summary")],
        vec![
            node("section", &[], vec![node("p", &[], vec![ok])]),
            node("p", &[], vec![text("Found "), text("2 tests")]),
            node("div", &[], totals),
        ],
    );
    let results = node(
        "table",
        &[("id", "results")],
        vec![node("tbody", &[], rows)],
    );
    node("div", &[("id", "log")], vec![summary, results])
}

#[test]
fn reconcile_observations_without_counting_nested_assertions() {
    let expected = identities(&["alpha", "beta"]);
    let model = table();
    let tests = Tree::Execution.read(&model, &expected).expect("execution");
    assert_eq!(
        Tree::Model.read(&model, &expected).expect("materialized"),
        tests
    );
    assert_eq!(tests.len(), 2);
    assert_eq!(tests[1].status, "Fail");
    assert_eq!(json!(tests[1])["message"], "observed mismatch");
    assert!(inputs::check_names(&expected, &["alpha"]).is_err());
    assert!(inputs::check_names(&expected, &["beta", "alpha"]).is_err());
    assert!(inputs::check_names(&identities(&["beta", "beta"]), &["beta", "beta"]).is_err());
}

#[test]
fn reject_incomplete_inconsistent_or_nonliteral_results() {
    let expected = identities(&["alpha", "beta"]);
    for (pointer, broken) in [
        (
            "/children/0/children/0/children/0/children/0/attributes/class",
            json!("error"),
        ),
        ("/children/0/children/1/children/1/value", json!("3 tests")),
        (
            "/children/0/children/2/children/0/children/0/children/1/value",
            json!("2 "),
        ),
        (
            "/children/1/children/0/children/0/attributes/class",
            json!("overall-fail"),
        ),
        (
            "/children/1/children/0/children/0/children/2/children/0/value",
            json!("beta"),
        ),
        (
            "/children/1/children/0/children/1/children/0/children/0/value",
            json!("Pass"),
        ),
    ] {
        let mut root = table();
        *root.pointer_mut(pointer).expect("test mutation") = broken;
        assert!(Tree::Execution.read(&root, &expected).is_err(), "{pointer}");
        assert!(Tree::Model.read(&root, &expected).is_ok(), "{pointer}");
    }
    let mut root = table();
    let extra = root["children"][1].clone();
    root["children"]
        .as_array_mut()
        .expect("sections")
        .push(extra);
    assert!(Tree::Model.read(&root, &expected).is_err());
    let mut root = table();
    root["children"][1]["children"][0]["children"][0]["children"][2]["children"][0]["parts"][0]["kind"] =
        json!("unresolved");
    assert!(Tree::Model.read(&root, &expected).is_err());
    assert!(Tree::Execution.read(&root, &expected).is_ok());
}

fn source() -> Source {
    Source {
        source: "url/a.any.js".into(),
        kind: "testharness".into(),
        git_blob: "a".repeat(40),
        specs: Default::default(),
        excluded_by: Default::default(),
        urls: vec![],
    }
}

fn window(source: &Source) -> Page<'_> {
    Page {
        source,
        window: "/url/a.any.html".into(),
        worker: "/url/a.any.worker.html".into(),
        expected: identities(&["alpha", "beta"]),
        wrapper: "".into(),
        entry: None,
    }
}

fn document(log: Value) -> Value {
    let harness = node("script", &[("src", &format!("/{HARNESS}"))], vec![]);
    let test = node("script", &[("src", "/url/a.any.js")], vec![]);
    node("html", &[], vec![log, harness, test])
}

#[test]
fn window_rejects_worker_evidence_in_either_tree_even_with_identical_results() {
    let source = source();
    let page = window(&source);
    let root = document(table());
    for tree in [Tree::Execution, Tree::Model] {
        tree.read_document(&root, &page).expect("Window");
        for (pointer, value) in [
            ("/kind", json!("placeholder")),
            ("/children/0/kind", json!("text")),
            ("/children/1/tag", json!("span")),
            ("/children/2", node("script", &[], vec![text("worker")])),
        ] {
            let mut changed = root.clone();
            *changed.pointer_mut(pointer).expect("document field") = value;
            assert!(tree.read_document(&changed, &page).is_err(), "{pointer}");
        }
        for (key, value) in [
            ("attributes", json!("[]")),
            ("attributes", Value::Null),
            ("props", json!({"kind":"literal","value":"[]"})),
            ("props", json!({"kind":"unresolved"})),
        ] {
            let mut changed = root.clone();
            changed["children"][0][key]["data-worker"] = value;
            assert!(tree.read_document(&changed, &page).is_err(), "{key}");
        }
    }
}

#[test]
fn successful_process_exit_cannot_hide_the_wrong_page_or_missing_resources() {
    let source = source();
    let page = window(&source);
    let href = format!("{ORIGIN}{}", page.window);
    let app = Path::new("wpt-app");
    let scripts = [HARNESS, &source.source]
        .map(|s| json!({"type":"script","url":format!("{ORIGIN}/{s}"),"source":"local-file","file":app.join(s)}));
    let valid = json!({
        "input":{"width":390,"height":844,"baseUrl":href,"isSecureContext":true,
            "root":app,"projectRoot":app,"html":app.join("url/a.any.html")},
        "location":{"href":href},"settledUrl":href,"settled":true,"completedWithoutFatalError":true,
        "failure":null,"moduleError":null,"errors":[],"reportedErrors":[],"loggedErrors":[],"uncaughtErrors":[],
        "missingBrowserApis":[],
        "documentScripts":{"executedExternalScriptCount":2,"executedInlineScriptCount":0,"failures":[]},
        "network":{"answered":scripts,"pending":[],"failed":[]}
    });
    let check = |execution: &Value| check_run(execution, app, app, &page, CELLS[0]);
    check(&valid).expect("complete");
    assert!(check_run(&valid, app, app, &page, CELLS[1]).is_err());
    let mut nested = valid.clone();
    let project = Path::new("project");
    nested["input"]["projectRoot"] = json!(project);
    check_run(&nested, app, project, &page, CELLS[0]).expect("mapped project");
    for (pointer, broken) in [
        ("/failure", json!("timeout")),
        ("/input/root", json!("wrong")),
        ("/input/root", json!("wpt-app/.")),
        ("/input/projectRoot", json!("other")),
        ("/input/projectRoot", json!("wpt-app/")),
        ("/input/html", json!("wpt-app/other.html")),
        ("/input/html", json!("wpt-app/url/./a.any.html")),
        ("/network/answered/0/file", json!("wrong")),
        ("/errors", json!(["page"])),
        ("/settled", json!(false)),
        ("/location/href", json!("about:blank")),
        ("/missingBrowserApis", json!(["Worker"])),
        ("/missingBrowserApis", json!(["SharedWorker"])),
        ("/network/answered/0/type", json!("image")),
        ("/network/answered/1/source", json!("other")),
        ("/documentScripts/executedExternalScriptCount", json!(1)),
        ("/network/answered", json!([])),
        ("/network/failed", json!(["script"])),
        ("/network/pending", json!(["worker"])),
    ] {
        let mut mutated = valid.clone();
        *mutated.pointer_mut(pointer).expect("test mutation") = broken;
        assert!(check(&mutated).is_err(), "{pointer}");
    }
    for position in 0..2 {
        for (field, value) in [
            ("workerId", json!(1)),
            ("workerId", Value::Null),
            ("sha256", json!("stale")),
        ] {
            let mut mixed = valid.clone();
            mixed["network"]["answered"][position][field] = value;
            assert!(check(&mixed).is_err(), "{position} {field}");
        }
    }
    let mut mixed = valid;
    mixed["network"]["workers"] = json!([{"id":1}]);
    assert!(check(&mixed).is_err());
}

#[test]
fn require_two_matching_executions_even_when_the_first_produced_a_table() {
    let output = Path::new("model.json");
    let valid = json!({
        "status":"ok", "component":"page", "output":output,
        "execution":{"status":"executed","verification":null,
            "evidence":{"secondRun":{"same":true,"difference":null}}}
    });
    let metrics = &valid["execution"]["evidence"];
    let report = json!({"metrics":metrics,"secondRun":metrics["secondRun"]});
    check_expansion(&valid, &report, "page", output).expect("repeat matched");
    for (pointer, broken) in [
        ("/output", json!("other.json")),
        ("/output", json!("./model.json")),
        ("/component", json!("different")),
        ("/execution/status", json!("static-labelled")),
        (
            "/execution/verification",
            json!({"status":"unverified","reason":"executed-runs-differ"}),
        ),
        ("/execution/evidence/secondRun", Value::Null),
        ("/execution/evidence/secondRun/same", json!(false)),
        (
            "/execution/evidence/secondRun/difference",
            json!("worker failed"),
        ),
    ] {
        let mut changed = valid.clone();
        *changed.pointer_mut(pointer).expect("test field") = broken;
        assert!(
            check_expansion(&changed, &report, "page", output).is_err(),
            "{pointer}"
        );
    }
    let mut missing = valid;
    missing["execution"]
        .as_object_mut()
        .expect("execution")
        .remove("verification");
    assert!(check_expansion(&missing, &report, "page", output).is_err());
}

#[test]
fn summary_metrics_and_saved_repeat_must_agree() {
    let output = Path::new("model.json");
    let repeat = json!({"same":true,"difference":null});
    let metrics = json!({"secondRun":repeat,"elementCount":21});
    let run = json!({"status":"ok","component":"page","output":output,
        "execution":{"status":"executed","verification":null,"evidence":metrics}});
    let report = json!({"metrics":metrics,"secondRun":repeat});
    check_expansion(&run, &report, "page", output).expect("one expansion");
    for (pointer, broken) in [
        ("/secondRun", Value::Null),
        ("/secondRun/same", json!(false)),
        ("/secondRun/difference", json!("worker failed")),
        ("/metrics", Value::Null),
        ("/metrics/secondRun/same", json!(false)),
        ("/metrics/secondRun/difference", json!("late exception")),
        ("/metrics/elementCount", json!(23)),
    ] {
        let mut changed = report.clone();
        *changed.pointer_mut(pointer).expect("test field") = broken;
        assert!(
            check_expansion(&run, &changed, "page", output).is_err(),
            "{pointer}"
        );
    }
}

#[test]
fn reject_ambiguous_evidence_and_a_model_from_another_url_or_environment() {
    for input in [
        r#"{"failure":"error","failure":null}"#,
        r#"{"execution":{"status":"unverified","status":"executed"}}"#,
        r#"[{"name":"different","n\u0061me":"expected"}]"#,
    ] {
        assert!(evidence::from_str(input).is_err(), "{input}");
    }
    let deterministic = json!({"locale":"en-US","timezone":"UTC","seed":12,"fixedNow":300});
    let root = std::env::temp_dir().join("WPT #1 한글");
    let served = url::Url::from_directory_path(&root).expect("absolute path");
    let execution = json!({"input":{"fixedNow":300,"seed":12,"root":root},"determinism":deterministic,
        "settledUrl":"https://dui.invalid/first.any.html"});
    let valid = json!({"environment":{"language":"en-US"},
        "diagnostics":[{"code":"browserless-execution"},{"code":"browserless-execution-evidence"}],
        "executedDocument":{"url":execution["settledUrl"],"servedRoot":served.as_str(),"determinism":deterministic}});
    check_model(&valid, &execution).expect("same page");
    for (pointer, broken) in [
        (
            "/executedDocument/url",
            json!("https://dui.invalid/second.any.html"),
        ),
        ("/executedDocument/determinism/seed", json!(13)),
        ("/executedDocument/determinism/fixedNow", json!(301)),
        ("/executedDocument/determinism/locale", json!("ko-KR")),
        ("/executedDocument/servedRoot", json!("file:///another/")),
        ("/executedDocument/servedRoot", Value::Null),
        ("/diagnostics", Value::Null),
        ("/diagnostics", json!([])),
        ("/diagnostics/0/code", json!("executed-runs-differ")),
        ("/diagnostics/1/code", json!("browserless-execution")),
        ("/environment/language", json!("ko-KR")),
    ] {
        let mut changed = valid.clone();
        *changed.pointer_mut(pointer).expect("test field") = broken;
        assert!(check_model(&changed, &execution).is_err(), "{pointer}");
    }
    for code in [
        "executed-runs-differ",
        "layout-read-unknown",
        "future-warning",
    ] {
        let mut changed = valid.clone();
        changed["diagnostics"]
            .as_array_mut()
            .expect("diagnostics")
            .push(json!({"code":code}));
        assert!(check_model(&changed, &execution).is_err(), "{code}");
    }
}
