//! The same compiled router runs from a build and an explicit loopback
//! origin. Paths, query values and application state stay out of the graph.
use super::{App, Value, expanded_text_by_id, fs, json, live, report_json};

fn plan() -> Value {
    serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/history.json"
    ))
    .expect("plan")
}

fn no_private_data(output: &Value) {
    let encoded = output.to_string();
    for field in ["private-", "replayFromBase", "history.state", "?sort="] {
        assert!(!encoded.contains(field), "unexpected {field}");
    }
}

fn check_visits(graph: &Value, expected: &Value) {
    let trace = &graph["replays"][0]["trace"];
    let pages = trace["pages"].as_array().expect("visits");
    let steps = trace["replay"]["steps"].as_array().expect("steps");
    assert_eq!(pages[0]["controls"][0]["kind"], "link");
    let positions: Vec<_> = pages
        .iter()
        .map(|page| {
            let h = &page["history"];
            assert_eq!(h["document"], 1);
            json!([h["entry"], h["index"], h["length"]])
        })
        .collect();
    assert_eq!(expected["positions"], json!(positions));
    let mut moves = Vec::new();
    for (i, step) in steps.iter().enumerate() {
        let mut at = &pages[i]["history"];
        for change in step["navigation"].as_array().expect("navigation") {
            assert_eq!(&change["from"], at);
            at = &change["to"];
            moves.push(&change["kind"]);
        }
        assert_eq!(at, &pages[i + 1]["history"]);
        let edge = &graph["transitions"][i];
        assert_eq!(edge["from"], json!({"replay":"r0","visit":i}));
        assert_eq!(edge["to"], json!({"replay":"r0","visit":i + 1}));
        assert_eq!(edge["step"], format!("replay/steps/{i}"));
        assert_eq!(step["outcome"], "changed");
    }
    assert_eq!(expected["moves"], json!(moves));
    let query = &steps[1]["navigation"][0];
    assert_eq!(query["pathChanged"], false);
    assert_eq!(query["queryChanged"], true);
    assert_eq!(query["fragmentChanged"], false);
    assert_eq!(steps[6]["navigation"][0]["fragmentChanged"], true);
    assert_eq!(steps[3]["navigation"][0]["queryChanged"], false);
    assert_eq!(pages[3]["markupSha256"], pages[4]["markupSha256"]);
    assert_ne!(pages[3]["history"], pages[4]["history"]);
    let available = |i: usize, action: &str| {
        graph["configurations"][i]["availableActions"]
            .as_array()
            .expect("actions")
            .iter()
            .any(|a| a == action)
    };
    assert!(!available(0, "back") && available(1, "back"));
    assert!(available(5, "forward") && !available(11, "forward"));
    no_private_data(graph);
    for field in [
        "/products",
        "/checkout",
        "/cart",
        "other.invalid",
        "#section",
        "/not-built",
    ] {
        assert!(!graph.to_string().contains(field));
    }
}

#[test]
fn same_document_entries_survive_graph_restore_from_a_build_and_a_server() {
    let app = App::entry("history.html", "history.ts");
    let root = app.root.path();
    fs::write(root.join("case.json"), plan().to_string()).expect("inputs");
    let server = live::Server::start(&app, None);
    let expected: Value = serde_json::from_str(include_str!(
        "../../../../../fixtures/state-replay/history-expected.json"
    ))
    .expect("independent observations");
    for size in [(390, 844), (1440, 920)] {
        let mut built = None;
        for origin in ["", server.origin.as_str()] {
            let run = |args: &[&str]| {
                let summary = live::success(live::expand(&app, origin, size, args));
                no_private_data(&summary);
                summary
            };
            let summary = run(&[
                "--explore",
                "--explore-depth",
                "1",
                "--explore-runs",
                "1",
                "--out",
                "graph.json",
            ]);
            assert_eq!(summary["exploration"]["edges"], 11);
            assert_eq!(summary["exploration"]["repeatedPaths"], 1);
            let graph = report_json(&root.join("graph.json"));
            check_visits(&graph, &expected);
            if !origin.is_empty() {
                assert!(!graph.to_string().contains(origin));
            }
            let summary = run(&[
                "--replay",
                "graph.json",
                "--replay-id",
                "r0",
                "--out",
                "restored.json",
            ]);
            assert_eq!(
                summary["replay"],
                json!({"matched":true,"id":"r0","steps":11})
            );
            let restored = report_json(&root.join("restored.json"));
            no_private_data(&restored);
            let text = expanded_text_by_id(&restored.to_string(), "index.html#document", "result")
                .expect("result");
            assert_eq!(expected["text"], text);
            let replay = &restored["executedDocument"]["replay"];
            assert_eq!(replay, &graph["replays"][0]["trace"]["replay"]);
            if let Some(previous) = built.replace(replay.clone()) {
                assert_eq!(*replay, previous);
            }
            run(&["--out", "clean.json"]);
            assert_eq!(restored, report_json(&root.join("clean.json")));
        }
    }
}

#[test]
fn blocked_unavailable_and_out_of_range_visits_never_invent_destinations() {
    let app = App::entry("history.html", "history.ts");
    for (kind, target, reason) in [
        ("click", "outside", "blocked-navigation"),
        ("click", "gone", "document-unavailable"),
        ("back", "history", "history-unavailable"),
        ("forward", "history", "history-unavailable"),
    ] {
        let mut input = plan();
        input["states"]["default"]["execution"]["replay"]["steps"] =
            json!([{"kind":kind,"targetId":target},{"kind":"click","targetId":"cart"}]);
        let graph = app.explore(&input, 1, 1);
        assert_eq!(graph["transitions"], json!([]), "{kind} {target}");
        assert_eq!(graph["gaps"][0]["reason"], reason);
        assert_eq!(graph["gaps"][1]["reason"], "unvisited");
        assert_eq!(graph["gaps"][0]["at"], graph["gaps"][1]["at"]);
        no_private_data(&graph);
    }
}

#[test]
fn discover_a_real_link_and_redact_query_values_at_an_intermediate_entry() {
    let app = App::entry("history.html", "history.ts");
    let mut input = plan();
    input["states"]["default"]["execution"]["replay"]["steps"]
        .as_array_mut()
        .expect("steps")
        .truncate(3);
    let (summary, model) = app.expand(&input, (390, 844));
    assert_eq!(summary["execution"]["status"], "executed");
    no_private_data(&summary);
    let output = report_json(&model);
    no_private_data(&output);
    assert_eq!(
        output["executedDocument"]["replay"]["steps"][2]["navigation"][0]["kind"],
        "replace"
    );
    input["states"]["default"]["execution"]
        .as_object_mut()
        .expect("execution")
        .remove("replay");
    let graph = app.explore(&input, 2, 1);
    assert_eq!(graph["transitions"][0]["action"], "click products");
    assert_eq!(graph["transitions"][0]["markupChanged"], false);
    assert_eq!(graph["transitions"][0]["availableActionsChanged"], true);
    no_private_data(&graph);
}

#[test]
fn a_route_change_during_boot_is_not_attributed_to_the_first_click() {
    let app = App::entry("history.html", "history.ts");
    let mut input = plan();
    let execution = &mut input["states"]["default"]["execution"];
    execution["sessionStorage"] = json!({"resume":"orders"});
    execution["replay"]["steps"] = json!([{"kind":"click","targetId":"products"}]);
    let (summary, _) = app.expand(&input, (390, 844));
    assert_ne!(summary["execution"]["status"], "executed");
    assert!(
        summary.to_string().contains("execution-proof-missing"),
        "{summary}"
    );
}

#[test]
fn a_denied_link_keeps_the_visit_that_led_to_it() {
    let app = App::entry("history.html", "history.ts");
    let mut input = plan();
    input["states"]["default"]["execution"]["replay"]["steps"] = json!([
        {"kind":"click","targetId":"products"},{"kind":"click","targetId":"outside"},
        {"kind":"click","targetId":"cart"}]);
    let graph = app.explore(&input, 1, 1);
    assert_eq!(graph["transitions"].as_array().expect("visits").len(), 1);
    assert_eq!(graph["gaps"][0]["reason"], "blocked-navigation");
    assert_eq!(graph["gaps"][0]["at"]["visit"], 1);
    assert_eq!(graph["gaps"][1]["reason"], "unvisited");
}

/// After the address changes, no layout of the page can be asked for. The checks of these visits
/// get the settled boxes from a second run, as on a page from a server.
#[test]
fn a_path_that_changes_the_address_has_the_visits_of_the_page_from_a_server() {
    let mut app = App::entry("history.html", "history.ts");
    let mut input = plan();
    input["states"]["default"]["execution"]["replay"]["steps"]
        .as_array_mut()
        .expect("steps")
        .truncate(3);
    #[cfg(unix)]
    app.count_workers();
    let built = app.explore(&input, 1, 1);
    #[cfg(unix)]
    assert_eq!(app.workers(), 3);
    let root = app.root.path();
    fs::write(root.join("case.json"), input.to_string()).expect("inputs");
    let server = live::Server::start(&app, None);
    let explored = [
        "--explore",
        "--explore-depth",
        "1",
        "--explore-runs",
        "1",
        "--out",
        "graph.json",
    ];
    live::success(live::expand(&app, &server.origin, (390, 844), &explored));
    let served = report_json(&root.join("graph.json"));
    assert_eq!(built["transitions"].as_array().expect("moves").len(), 3);
    for part in ["configurations", "transitions", "failed", "gaps"] {
        assert_eq!(built[part], served[part], "{part}");
    }
    assert_eq!(
        built["replays"][0]["trace"]["pages"],
        served["replays"][0]["trace"]["pages"]
    );
}
