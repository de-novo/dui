use super::*;

fn replay_observation(output: &Value) -> Option<ReplayObservation> {
    super::replay_observation(
        output,
        |_| {
            output
                .get("testDocument")?
                .as_str()
                .map(|s| s.as_bytes().to_vec())
        },
        |page, path| {
            page["stylesheets"].is_array() && page["testHidden"] == true && path == "/script[1]"
        },
    )
}

fn confirms_replay(
    original: Option<&ReplayObservation>,
    mut rerun: impl FnMut() -> Option<Value>,
    check: impl FnOnce(&ServedInputs) -> bool,
) -> bool {
    super::confirms_replay(
        original,
        original
            .is_some_and(|seen| seen.name_is_hidden(&BTreeSet::from(["/script[1]".to_owned()]))),
        || replay_observation(&rerun()?),
        check,
    )
}

fn nothing_more(_: &ServedInputs) -> bool {
    panic!("nobody has to ask the server")
}

#[test]
fn an_unchanged_message_cannot_keep_a_different_handler_or_observation() {
    let page = json!({
        "tree":{"text":"Busy"},
        "completedWithoutFatalError":true,
        "replayFacts":[{"index":0,"result":"dispatched"}],
        "served":{"inputs":[{"url":"http://127.0.0.1/app.js","destination":"script","sha256":"one"}]}
    });
    let before = replay_observation(&page);
    assert!(confirms_replay(
        before.as_ref(),
        || Some(page.clone()),
        nothing_more
    ));
    let mut updated = page.clone();
    updated["served"]["inputs"][0]["sha256"] = json!("two");
    assert!(!confirms_replay(
        before.as_ref(),
        || Some(updated.clone()),
        nothing_more
    ));
    let mut different = page.clone();
    different["replayFacts"][0]["result"] = json!("disabled");
    assert!(!confirms_replay(
        before.as_ref(),
        || Some(different.clone()),
        nothing_more
    ));
    assert!(!confirms_replay(before.as_ref(), || None, nothing_more));
    assert!(!confirms_replay(None, || Some(page.clone()), nothing_more));
}

// The server puts a name in a script. The page uses it for the update connection.
fn clicked(id: &str, text: &str, handler: &str) -> Value {
    let script = format!("self.request = '{id}'; {handler}");
    let document = format!("<script>{script}</script><button>Count 0</button>");
    let digest = crate::served_inputs::digest(document.as_bytes());
    json!({
        "tree":{"kind":"element", "tag":"html", "children":[
            {"kind":"element","tag":"script","xpath":"/script[1]","shippedXpath":"/script[1]","attributes":{},"children":[{"kind":"text","value":script}]},
            {"kind":"element","tag":"button","children":[{"kind":"text","value":text}]}
        ]},
        "completedWithoutFatalError":true,
        "replayFacts":[{"index":0,"result":"dispatched"}],
        "settledUrl":"http://127.0.0.1/order/1",
        "network":{"answered":[{"source":"local-server","type":"WebSocket","url":format!("ws://127.0.0.1/live?report={id}")}]},
        "served":{"inputs":[
            {"url":"http://127.0.0.1/","destination":"document","sha256":digest},
            {"url":"http://127.0.0.1/app.js","destination":"script","sha256":"a1b1".repeat(16)}
        ],"missingPage":false},
        "testDocument":document
    })
}

#[test]
fn only_words_that_differ_with_each_request_leave_a_replayed_page_open() {
    let before = replay_observation(&clicked("k3x9f0aa", "Count 1", "add(1)"));
    let confirms = |label: &str, handler: &str| {
        let mut fresh = ["p0a1z7bb", "z8q7w1cc"]
            .map(|id| clicked(id, label, handler))
            .into_iter();
        confirms_replay(before.as_ref(), || fresh.next(), nothing_more)
    };
    assert!(confirms("Count 1", "add(1)"));
    assert!(
        !confirms("Count 2", "add(1)"),
        "the click does something else now"
    );
    assert!(!confirms("Sum 1", "add(1)"));
    assert!(!confirms("Count 1", "add(2)"), "the handler changed");
}

#[test]
fn a_return_to_the_same_page_cannot_hide_a_different_intermediate_stop() {
    let route = |changed| {
        verify_changes(|i, page| {
            let hop = if changed && i != 0 {
                "http://127.0.0.1/other"
            } else {
                "http://127.0.0.1/item"
            };
            let final_url = page["settledUrl"].clone();
            page["replayFacts"] =
                json!([{"index":0,"result":"dispatched"},{"index":1,"result":"dispatched"}]);
            page["replayMoves"] = json!([
                {"index":0,"reached":[hop],"page":{"settledUrl":hop,"location":{"href":hop}}},
                {"index":1,"reached":[final_url],"page":{"settledUrl":final_url,"location":{"href":final_url}}}
            ]);
        })
    };
    assert!(route(false));
    assert!(!route(true));
}

#[test]
fn a_missing_opening_never_starts_another_worker() {
    let mut starts = 0;
    assert!(!confirms_replay(
        None,
        || {
            starts += 1;
            None
        },
        nothing_more
    ));
    assert_eq!(starts, 0);
}

#[test]
fn an_inline_name_requires_a_confirmed_hidden_script() {
    assert!(
        !verify_changes(|_, page| {
            page["tree"]["children"][0]["xpath"] = Value::Null;
        }),
        "no path to correlate with a layout"
    );
}

fn verify_changes(mut change: impl FnMut(usize, &mut Value)) -> bool {
    let mut page = |i: usize| {
        let mut response = clicked(["k3x9f0aa", "p0a1z7bb", "z8q7w1cc"][i], "Count 1", "add(1)");
        change(i, &mut response);
        response
    };
    let original = replay_observation(&page(0));
    let mut responses = [page(1), page(2)].into_iter();
    confirms_replay(original.as_ref(), || responses.next(), nothing_more)
}

fn with_script_line_breaks(page: &mut Value, newline: &str) {
    let script = &mut page["tree"]["children"][0]["children"][0]["value"];
    *script = json!(script.as_str().expect("script").replace("; ", ";\n"));
    let html = page["testDocument"]
        .as_str()
        .expect("html")
        .replace("; ", &format!(";{newline}"));
    page["served"]["inputs"][0]["sha256"] = json!(crate::served_inputs::digest(html.as_bytes()));
    page["testDocument"] = json!(html);
}

#[test]
fn line_breaks_in_the_connection_script_are_parsed_but_not_erased_from_evidence() {
    for newline in ["\r\n", "\r", "\n"] {
        assert!(verify_changes(|_, page| with_script_line_breaks(
            page, newline
        )));
    }
    assert!(!verify_changes(|i, page| {
        with_script_line_breaks(page, if i == 0 { "\r\n" } else { "\n" });
    }));
}

#[test]
fn a_copied_name_in_other_scripts_does_not_replace_the_original() {
    let script = |index: usize, text: &str| {
        json!({
            "kind": "element", "tag": "script", "xpath": format!("/script[{index}]"),
            "attributes": {}, "children": [{"kind": "text", "value":text}]
        })
    };
    let mut page = json!({"children": [
        script(1,"prepare();\nopen('key-1');"),
        script(2,"wrong();\nopen('key-1');"),
        script(3,"other();\nopen('key-1');")
    ]});
    assert_eq!(
        split_literal(
            &mut page,
            "key-1",
            "<script>prepare();\r\nopen('key-1');</script>"
        )
        .as_deref(),
        Some("/script[1]")
    );
    assert_eq!(
        page["children"][1]["children"][0]["value"],
        "wrong();\nopen('key-1');"
    );
    assert_eq!(
        page["children"][2]["children"][0]["value"],
        "other();\nopen('key-1');"
    );
}

#[test]
fn new_document_ids_and_identical_clicks_still_agree() {
    assert!(verify_changes(|_, _| {}));
}

#[test]
fn two_more_edits_to_the_visible_count_need_a_new_picture() {
    assert!(!verify_changes(|i, page| {
        page["tree"]["children"][1]["children"][0]["value"] = json!(format!("Count {}", i + 1));
    }));
}

#[test]
fn different_click_destinations_need_a_new_picture() {
    assert!(!verify_changes(|i, page| {
        page["settledUrl"] = json!(format!("http://127.0.0.1/order/{}", i + 1));
    }));
}

#[test]
fn a_changing_script_is_not_a_document_id() {
    assert!(!verify_changes(|i, page| {
        page["served"]["inputs"][1]["sha256"] = json!(["a1b1", "a2b2", "a3b3"][i].repeat(16));
    }));
}

#[test]
fn an_action_does_not_stay_the_same_when_its_target_changes() {
    assert!(!verify_changes(|i, page| {
        page["replayFacts"][0]["clickTarget"] = json!(format!("button{}", i + 1));
    }));
}

#[test]
fn an_edit_visible_in_only_one_replay_is_not_confirmed() {
    assert!(!verify_changes(|i, page| {
        if i == 1 {
            page["tree"]["children"][1]["children"][0]["value"] = json!("Count 2");
        }
    }));
}

#[test]
fn the_address_and_status_of_the_document_are_observations() {
    assert!(!verify_changes(|i, page| {
        if i == 1 {
            page["served"]["missingPage"] = json!(true);
        }
    }));
    assert!(!verify_changes(|i, page| {
        page["served"]["inputs"][0]["url"] = json!(format!("http://127.0.0.1/{i}"));
    }));
}

#[test]
fn other_requests_time_and_css_still_count() {
    assert!(!verify_changes(|i, page| {
        page["network"]["answered"].as_array_mut().expect("answers").push(json!({"source":"local-server","type":"fetch","url":format!("http://127.0.0.1/item/{i}")}));
    }));
    assert!(!verify_changes(|i, page| {
        page["timeStates"] = json!({"selection":i});
    }));
    assert!(!verify_changes(|i, page| {
        page["stylesheets"] = json!([{"cssText":format!("h1 {{ margin: {i}px }}")}]);
    }));
}

#[test]
fn a_changed_handler_removed_from_the_tree_still_counts() {
    assert!(!verify_changes(|i, page| {
        let document = format!(
            "<script>add({i})</script>{}",
            page["testDocument"].as_str().expect("input")
        );
        page["served"]["inputs"][0]["sha256"] =
            json!(crate::served_inputs::digest(document.as_bytes()));
        page["testDocument"] = json!(document);
    }));
}

#[test]
fn the_document_must_belong_to_the_observed_run() {
    assert!(!verify_changes(|i, page| {
        if i == 1 {
            page["testDocument"] = json!("outdated");
        }
    }));
    assert!(!verify_changes(|i, page| {
        if i == 1 {
            page["testDocument"] = Value::Null;
        }
    }));
    assert!(!verify_changes(|i, page| {
        if i == 1 {
            page["served"]["inputs"][0]["sha256"] = Value::Null;
        }
    }));
}

#[test]
fn two_names_do_not_establish_an_id_that_changes_every_time() {
    let first = clicked("k3x9f0aa", "Count 1", "add(1)");
    let different = clicked("p0a1z7bb", "Count 1", "add(1)");
    let original = replay_observation(&first);
    for last in [different.clone(), first] {
        let mut fresh = [different.clone(), last].into_iter();
        assert!(!confirms_replay(
            original.as_ref(),
            || fresh.next(),
            nothing_more
        ));
    }
}

#[test]
fn a_file_of_an_opening_word_counts_only_when_the_server_has_another_one_now() {
    let input = |name: &str| json!({"url":format!("http://127.0.0.1/{name}"),"destination":"script","sha256":"one"});
    let fresh = json!({
        "completedWithoutFatalError":true,
        "replayFacts":[{"index":0,"result":"dispatched"}],
        "served":{"inputs":[input("app.js")]}
    });
    let mut page = fresh.clone();
    page["served"]["inputs"] = json!([input("app.js"), input("hello.js")]);
    page["served"]["inputsBeforeWords"] = json!([input("app.js")]);
    let before = replay_observation(&page);
    for is_same in [true, false] {
        let confirmed = confirms_replay(
            before.as_ref(),
            || Some(fresh.clone()),
            |asked| {
                let urls: Vec<_> = asked.keys().map(|input| input.url.as_str()).collect();
                assert_eq!(urls, ["http://127.0.0.1/hello.js"]);
                is_same
            },
        );
        assert_eq!(confirmed, is_same);
    }
    // The page loaded it by itself, so the fresh one is another page.
    page["served"]["inputsBeforeWords"] = page["served"]["inputs"].clone();
    let before = replay_observation(&page);
    assert!(!confirms_replay(
        before.as_ref(),
        || Some(fresh.clone()),
        nothing_more
    ));
}

#[test]
fn a_displayed_script_cannot_be_explained_by_a_new_name() {
    let before = replay_observation(&clicked("k3x9f0aa", "Count 1", "add(1)")).expect("opening");
    for paths in [
        BTreeSet::new(),
        BTreeSet::from(["/other/script[1]".to_owned()]),
    ] {
        let mut responses = ["p0a1z7bb", "z8q7w1cc"].into_iter();
        assert!(!super::confirms_replay(
            Some(&before),
            before.name_is_hidden(&paths),
            || replay_observation(&clicked(responses.next()?, "Count 1", "add(1)")),
            nothing_more,
        ));
        assert_eq!(
            responses.len(),
            1,
            "skip the second worker for visible or unknown text"
        );
    }
}

#[test]
fn a_move_keeps_the_same_inline_name_but_not_other_changes_to_its_page() {
    let check = |change: fn(usize, &mut Value)| {
        verify_changes(|i, page| {
            let url = "http://127.0.0.1/order/1#first";
            let mut between = page["tree"].clone();
            between["children"][1]["children"][0]["value"] = json!("First click");
            change(i, &mut between);
            let hidden = between
                .as_object_mut()
                .expect("page")
                .remove("testHidden")
                .unwrap_or(json!(true));
            page["replayFacts"] = json!([
                {"index":0,"result":"dispatched","clickTarget":"count"},
                {"index":1,"result":"dispatched","clickTarget":"count"}
            ]);
            page["settledUrl"] = json!(url);
            page["replayMoves"] = json!([{
                "index": 0, "reached": [url], "storage": [], "sessionStorage": [], "cookies": [],
                "page": {"testHidden":hidden,"tree":between, "settledUrl":url, "location":{"href":url},"stylesheets":[]}
            }]);
        })
    };
    assert!(
        check(|_, _| {}),
        "the same hidden script appears at both steps"
    );
    assert!(check(|_, tree| tree["attributes"]["lang"] = json!("en")));
    assert!(check(|_, tree| {
        tree["children"][0]["childIndex"] = json!(2);
        tree["children"][0]["attributes"]["data-phase"] = json!("start");
    }));
    assert!(!check(|i, tree| {
        tree["children"][0]["attributes"]["data-phase"] = json!(i);
    }));
    assert!(!check(|i, tree| {
        tree["children"][0]["childIndex"] = json!(i);
    }));
    assert!(!check(|_, tree| {
        tree["children"][0]["attributes"]["src"] = json!("handler.js");
    }));
    assert!(check(|_, tree| {
        tree["children"].as_array_mut().expect("elements").insert(
            0,
            json!({"kind":"element", "tag":"span","xpath":"/span[1]"}),
        );
    }));
    assert!(!check(|i, tree| {
        tree["children"][1]["children"][0]["value"] = json!(format!("Order {i}"));
    }));
    for invalid in [Value::Null, json!(""), json!("/other/script[1]")] {
        assert!(!verify_changes(|_, page| {
            let mut tree = page["tree"].clone();
            tree["children"][0]["shippedXpath"] = invalid.clone();
            page["replayMoves"] =
                json!([{"page":{"testHidden":true,"stylesheets":[],"tree":tree}}]);
        }));
    }
    assert!(!check(|_, tree| {
        let mut copy = tree["children"][0].clone();
        copy["xpath"] = json!("/script[2]");
        tree["children"]
            .as_array_mut()
            .expect("elements")
            .push(copy);
    }));
    assert!(!check(|_, tree| {
        tree["children"][0]
            .as_object_mut()
            .expect("script")
            .remove("shippedXpath");
    }));
    assert!(!check(|_, tree| {
        tree["testHidden"] = json!(false);
    }));
    assert!(!check(|_, tree| {
        tree["children"][0]["xpath"] = json!("/other/script[1]");
    }));
    assert!(!check(|i, tree| {
        tree["children"][0]["children"][0]["value"] = json!(format!("save({i})"));
    }));
}

#[test]
fn a_hidden_literal_needs_one_matching_update_connection() {
    let unrelated = json!({
        "source": "local-server", "type": "WebSocket",
        "url": "ws://127.0.0.1/other?report=constant"
    });
    for sockets in 0..=2 {
        assert!(
            !verify_changes(|_, page| {
                let answers = page["network"]["answered"].as_array_mut().expect("answers");
                if sockets < 2 {
                    answers.clear();
                }
                if sockets > 0 {
                    answers.push(unrelated.clone());
                }
            }),
            "accepted a changing literal with {sockets} sockets"
        );
    }
}

#[test]
fn an_identical_clicked_page_needs_no_websocket() {
    let mut page = clicked("constant", "Count 1", "add(1)");
    page["network"]["answered"] = json!([]);
    let original = replay_observation(&page);
    let mut fresh = Some(page);
    assert!(confirms_replay(
        original.as_ref(),
        || fresh.take(),
        nothing_more
    ));
}
