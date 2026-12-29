//! Replayed clicks that lead from the requested screen to another one, or only change it.
use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::write_fixture;
use crate::route_fixture::run_expand_screen_at;
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

const SIZES: [(u32, u32); 2] = [(390, 844), (1440, 920)];
const CARD: &str = "src/routes/login.tsx#LoginCard";
const ORDERS: &str = "src/routes/login.tsx#OrdersPage";
const ORDER: &str = "src/routes/login.tsx#OrderPage";
/// One page at a time. Only `start` differs between the projects of the tests.
const CLIENT: &str = r#"
const root = document.getElementById('root');
const pages = {
  card: `<main data-dui-component="src/routes/login.tsx#LoginCard"><p id="text">Card</p>
    <button id="stay">Stay</button><button id="tab">Tab</button>
    <button id="orders">Orders</button><button id="order">Order</button>
    <button id="over">Over</button><button id="old">Old</button>
    <button id="help">Help</button><button id="part">Part</button>
    <button id="measure">Measure</button><button id="size">Size</button>
    <button id="close">Close</button><button id="clear">Clear</button>
    <a id="document" href="/orders">Document</a>
    <a id="outside" href="https://other.invalid/checkout?token=link-query#link-part">Pay</a>
    </main>`,
  orders: `<main data-dui-component="src/routes/login.tsx#OrdersPage"><p id="text">Orders</p>
    <button id="more">More</button></main>`,
  order: `<main data-dui-component="src/routes/login.tsx#OrderPage"><p id="text">Order</p></main>`,
  notice: '<section><p id="text">Closed</p><button id="card">Card</button></section>',
};
const show = (page) => { root.innerHTML = pages[page] ?? ''; };
const go = (address) => history.pushState({ note: 'private-state' }, '', address);
root.addEventListener('click', ({ target }) => {
  const text = document.getElementById('text');
  if (target.id === 'stay') text.textContent = 'Stayed';
  if (target.id === 'tab') { go('?tab=private-query'); text.textContent = 'Tab'; }
  if (target.id === 'more') text.textContent = 'More orders';
  if (target.id === 'orders') {
    sessionStorage.setItem('from', 'private-session');
    localStorage.setItem('seen', 'private-storage');
    document.cookie = 'visit=private-cookie';
    go('/orders?page=private-query');
    show('orders');
  }
  if (target.id === 'order') { go('/orders/42'); show('order'); }
  if (target.id === 'over') { go('/orders'); text.textContent = 'Over'; }
  if (target.id === 'old') { go('/old-orders'); history.replaceState(null, '', '/orders'); show('orders'); }
  if (target.id === 'help') { go('/help/a?q=private-query'); show('notice'); }
  if (target.id === 'part') { go('/demo/part'); text.textContent = 'Part'; }
  if (target.id === 'measure' || target.id === 'size') {
    if (target.id === 'measure') go('?tab=size');
    const read = `Read ${text.getBoundingClientRect().width}`;
    new ResizeObserver(([entry]) => {
      text.textContent = `${read} observed ${entry.contentRect.width}`;
    }).observe(text);
  }
  if (target.id === 'close') show('notice');
  if (target.id === 'card') show('card');
  if (target.id === 'clear') show('');
});
"#;

fn stage(root: &Path, start: &str, clicks: &[&str]) {
    write_fixture(root, &format!("{CLIENT}show('{start}');\n"));
    let source = root.join("model/source-model.json");
    let mut model = report_json(&source);
    let location = model["components"][0]["location"].clone();
    let components = model["components"].as_array_mut().expect("components");
    for id in [ORDER, ORDERS] {
        components.push(json!({
            "id": id, "name": id.rsplit('#').next(), "location": location, "slots": [],
            "root": {"kind": "element", "id": format!("{id}@0"), "tag": "main", "props": {},
                "children": [], "location": location},
        }));
    }
    let screen = |route: &str, component: &str| {
        let kind = if route.contains(':') {
            "routeTemplate"
        } else {
            "route"
        };
        json!({"id": format!("route:{route}"), kind: route, "name": route,
            "component": component, "origin": "syntax", "location": location})
    };
    model["screens"] = json!([
        screen("/demo", CARD),
        screen("/orders", ORDERS),
        screen("/orders/:id", ORDER)
    ]);
    fs::write(&source, model.to_string()).expect("model");
    let path = root.join("inputs.json");
    let mut inputs = report_json(&path);
    let steps: Vec<_> = clicks
        .iter()
        .map(|id| json!({"kind": "click", "targetId": id}))
        .collect();
    inputs["states"]["default"]["execution"]["replay"] = json!({"id": "case", "steps": steps});
    fs::write(&path, inputs.to_string()).expect("inputs");
}

/// The response of the run and the model it wrote.
fn run(start: &str, clicks: &[&str], size: (u32, u32), extra: &[&str]) -> (Value, Value) {
    let dir = tempfile::tempdir().expect("build");
    let root = dir.path();
    stage(root, start, clicks);
    let inputs = root.join("inputs.json");
    let out = root.join("out.json");
    let args = ["--execute", "--inputs", inputs.to_str().expect("inputs")];
    let (response, stderr) = run_expand_screen_at(
        &root.join("model/source-model.json"),
        "route:/demo",
        &out,
        size,
        &[&args[..], extra].concat(),
    );
    assert_eq!(response["status"], "ok", "{response} {stderr}");
    (response, report_json(&out))
}

/// The replay of a run that executed, and the model of its screen.
fn executed(clicks: &[&str], size: (u32, u32)) -> (Value, Value) {
    let (response, model) = run("card", clicks, size, &[]);
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let evidence = &response["execution"]["evidence"];
    assert_eq!(evidence["secondRun"]["same"], true, "{clicks:?} {size:?}");
    let replay = &model["executedDocument"]["replay"];
    assert_eq!(&evidence["replay"], replay);
    assert_eq!(replay["steps"].as_array().map(Vec::len), Some(clicks.len()));
    // The requested screen keeps its own page, whatever the steps led to.
    assert_eq!(model["screens"][0]["id"], "route:/demo");
    assert!(model["screens"][0].get("endsAt").is_none());
    for output in [&response, &model] {
        let written = output.to_string();
        let found = written
            .find("private-")
            .map(|at| &written[at.saturating_sub(200)..at]);
        assert_eq!(found, None);
    }
    // The page itself holds the address of its link.
    assert!(!replay.to_string().contains("link-"), "{replay}");
    (replay.clone(), model)
}

fn text(model: &Value) -> Option<String> {
    expanded_text_by_id(&model.to_string(), CARD, "text")
}

fn outcomes(replay: &Value) -> Vec<&str> {
    let steps = replay["steps"].as_array().expect("steps");
    let outcomes = steps.iter().map(|step| step["outcome"].as_str());
    outcomes.map(|one| one.expect("an outcome")).collect()
}

fn lost_component(model: &Value) -> bool {
    let notes = model["diagnostics"].as_array().expect("diagnostics");
    notes
        .iter()
        .any(|one| one["code"] == "replay-left-component")
}

fn no_inputs() -> Value {
    json!({"queryKeys": [], "storage": [], "sessionStorage": [], "cookies": []})
}

#[test]
fn a_click_to_another_screen_is_a_transition_to_it() {
    let inputs = json!({"queryKeys": ["page"], "storage": ["seen"],
        "sessionStorage": ["from"], "cookies": ["visit"]});
    for size in SIZES {
        for (click, route, screen, inputs) in [
            ("orders", "/orders", "route:/orders", inputs.clone()),
            ("order", "/orders/42", "route:/orders/:id", no_inputs()),
            // The page of the source is still mounted, but the address is that of another one.
            ("over", "/orders", "route:/orders", no_inputs()),
        ] {
            let (replay, model) = executed(&[click], size);
            let there = json!({"step": 0, "route": route, "inputs": inputs,
                "to": {"kind": "screen", "screen": screen}});
            assert_eq!(replay["departure"], there, "{click}");
            assert_eq!(outcomes(&replay), ["changed"]);
            assert_eq!(text(&model).as_deref(), Some("Card"));
            assert!(!lost_component(&model));
        }
    }
}

#[test]
fn steps_after_the_screen_was_left_are_not_credited_to_it() {
    for size in SIZES {
        let (replay, model) = executed(&["stay", "orders", "more"], size);
        assert_eq!(text(&model).as_deref(), Some("Stayed"));
        assert_eq!(replay["departure"]["step"], 1);
        assert_eq!(outcomes(&replay), ["changed", "changed", "unvisited"]);
    }
}

#[test]
fn a_redirect_leads_to_its_last_screen() {
    for size in SIZES {
        let (replay, _) = executed(&["old"], size);
        let there = json!({"step": 0, "route": "/orders", "via": ["/old-orders"],
            "to": {"kind": "screen", "screen": "route:/orders"}, "inputs": no_inputs()});
        assert_eq!(replay["departure"], there);
    }
}

#[test]
fn a_document_that_is_not_opened_is_still_named() {
    for size in SIZES {
        let external = json!({"kind": "unresolved", "reason": "external"});
        let screen = json!({"kind": "screen", "screen": "route:/orders"});
        for (click, outcome, route, to, keys) in [
            (
                "outside",
                "blockedNavigation",
                "https://other.invalid/checkout",
                external,
                json!(["token"]),
            ),
            (
                "document",
                "documentUnavailable",
                "/orders",
                screen,
                json!([]),
            ),
        ] {
            let (replay, model) = executed(&[click, "stay"], size);
            let there = &replay["departure"];
            assert_eq!(outcomes(&replay), [outcome, "unvisited"]);
            assert_eq!((&there["route"], &there["to"]), (&json!(route), &to));
            assert_eq!(there["inputs"]["queryKeys"], keys);
            assert_eq!(text(&model).as_deref(), Some("Card"));
        }
    }
}

#[test]
fn an_address_without_a_screen_or_the_component_is_unresolved() {
    for size in SIZES {
        for clicks in [&["stay", "help"][..], &["stay", "help", "card"]] {
            let (replay, model) = executed(clicks, size);
            let there = json!({"step": 1, "route": "/help/a",
                "to": {"kind": "unresolved", "reason": "unmapped"},
                "inputs": {"queryKeys": ["q"], "storage": [], "sessionStorage": [], "cookies": []}});
            assert_eq!(replay["departure"], there);
            assert_eq!(text(&model).as_deref(), Some("Stayed"));
        }
    }
}

#[test]
fn an_address_without_a_screen_is_a_state_while_the_component_is_shown() {
    for size in SIZES {
        for (clicks, shown) in [(&["part"][..], "Part"), (&["part", "stay"], "Stayed")] {
            let (replay, model) = executed(clicks, size);
            assert!(replay.get("departure").is_none(), "{replay}");
            assert_eq!(text(&model).as_deref(), Some(shown));
        }
        // The address stayed the same screen until a later step left it.
        let (replay, model) = executed(&["part", "orders"], size);
        assert_eq!(replay["departure"]["step"], 1);
        assert_eq!(text(&model).as_deref(), Some("Part"));
    }
}

#[test]
fn a_click_within_the_screen_is_a_state_of_it() {
    for size in SIZES {
        for (clicks, shown) in [
            (&["stay"][..], "Stayed"),
            (&["tab"], "Tab"),
            (&["close", "card"], "Card"),
        ] {
            let (replay, model) = executed(clicks, size);
            assert!(replay.get("departure").is_none(), "{replay}");
            assert_eq!(text(&model).as_deref(), Some(shown));
            assert!(!lost_component(&model));
        }
    }
}

#[test]
fn a_page_reads_its_layout_after_it_changed_its_own_address() {
    for size in SIZES {
        let read = |click: &str| text(&executed(&[click], size).1).expect("a text");
        let at_rest = read("size");
        let widths = at_rest
            .split(' ')
            .filter_map(|word| word.parse::<f64>().ok());
        assert_eq!(widths.filter(|width| *width > 0.0).count(), 2, "{at_rest}");
        assert_eq!(read("measure"), at_rest);
    }
}

#[test]
fn an_archive_keeps_the_screen_and_where_its_replay_leads() {
    let dir = tempfile::tempdir().expect("build");
    let root = dir.path();
    stage(root, "card", &["stay", "orders", "more"]);
    let source = root.join("model/source-model.json");
    let mut model = report_json(&source);
    let screens = model["screens"].as_array_mut().expect("screens");
    screens.truncate(2);
    fs::write(&source, model.to_string()).expect("model");
    // An archive reads its inputs beside the model.
    fs::copy(
        root.join("inputs.json"),
        root.join("model/source-inputs.json"),
    )
    .expect("inputs");
    for (width, height) in SIZES {
        let out = root.join(format!("archive-{width}.json"));
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", root.join("home"))
            .args(["expand", "--all-screens"])
            .arg(&source)
            .args([
                "--width",
                &width.to_string(),
                "--height",
                &height.to_string(),
            ])
            .arg("--out")
            .arg(&out)
            .arg("--execute")
            .output()
            .expect("archive");
        let summary = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{output:?}");
        let archive = report_json(&out);
        assert_eq!(text(&archive).as_deref(), Some("Stayed"), "{summary}");
        let screens = archive["screens"].as_array().expect("screens");
        assert!(screens.iter().all(|one| one.get("endsAt").is_none()));
        assert!(!archive.to_string().contains("private-"));
        let said = archive["diagnostics"].as_array().expect("diagnostics");
        let mut said = said.iter().map(|one| one["message"].as_str());
        let led = "route:/demo: step 1 of the replay led to the screen route:/orders, /orders";
        assert!(said.any(|one| one == Some(led)), "{archive}");
        let left = &screens[0]["departures"];
        assert_eq!(left.as_array().map(Vec::len), Some(1), "{archive}");
        let element = left[0]["element"].as_str().expect("an element");
        assert_eq!(id_in_page(&archive, element).as_deref(), Some("orders"));
        let expected = json!([{"state": "default", "replay": "case", "action": "click",
            "element": element, "step": 1, "route": "/orders",
            "to": {"kind": "screen", "screen": "route:/orders"},
            "inputs": {"queryKeys": ["page"], "storage": ["seen"], "sessionStorage": ["from"],
                "cookies": ["visit"]}}]);
        assert_eq!(left, &expected);
        assert!(screens[1].get("departures").is_none());
        if width == 1440 {
            same_as_fixture(&archive);
        }
    }
}

/// The ID that the page gives the element of a node.
fn id_in_page(model: &Value, node: &str) -> Option<String> {
    fn find(at: &Value, node: &str) -> Option<String> {
        if at["id"] == node {
            return at["props"]["id"]["value"].as_str().map(str::to_owned);
        }
        let mut children = at["children"].as_array()?.iter();
        children.find_map(|child| find(child, node))
    }
    find(&model["components"][0]["root"], node)
}

/// Both viewers read this file in their tests, so it has to be what dui writes.
fn same_as_fixture(archive: &Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/replay-departures/expanded-model.json");
    let text = format!("{archive:#}\n");
    if std::env::var_os("DUI_WRITE_FIXTURE").is_some() {
        fs::write(&path, text).expect("fixture");
        return;
    }
    let known = fs::read_to_string(&path).unwrap_or_default();
    assert!(known == text, "write it again with DUI_WRITE_FIXTURE=1");
}

#[test]
fn a_replay_of_another_state_leaves_no_departure_in_the_archive() {
    let dir = tempfile::tempdir().expect("build");
    let root = dir.path();
    stage(root, "card", &["orders"]);
    let mut inputs = report_json(&root.join("inputs.json"));
    let states = &mut inputs["states"];
    states["guest"] = states["default"].clone();
    let own = states["default"]["execution"].as_object_mut();
    own.expect("execution").remove("replay");
    let beside = root.join("model/source-inputs.json");
    let archive = |inputs: &Value| {
        fs::write(&beside, inputs.to_string()).expect("inputs");
        let out = root.join("archive.json");
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", root.join("home"))
            .args(["expand", "--all-screens"])
            .arg(root.join("model/source-model.json"))
            .args(["--width", "390", "--height", "844", "--out"])
            .arg(&out)
            .arg("--execute")
            .output()
            .expect("archive");
        assert!(output.status.success(), "{output:?}");
        report_json(&out)
    };
    // Only the default state is run, and nothing left the screen in it.
    let model = archive(&inputs);
    assert!(model["screens"][0].get("departures").is_none(), "{model}");
    inputs["defaultState"] = json!("guest");
    let model = archive(&inputs);
    assert_eq!(model["screens"][0]["departures"][0]["state"], "guest");
}

#[test]
fn a_component_that_goes_away_at_its_own_address_is_no_other_screen() {
    for size in SIZES {
        let (replay, model) = executed(&["close"], size);
        assert!(replay.get("departure").is_none(), "{replay}");
        assert_eq!(text(&model).as_deref(), Some("Closed"));
        assert!(lost_component(&model));
    }
}

#[test]
fn only_the_page_before_the_first_step_proves_the_component() {
    for size in SIZES {
        // The first shows it only after a click, and the last one is not on the page.
        for clicks in [
            &["card", "orders"][..],
            &["card", "close"],
            &["card"],
            &["missing"],
        ] {
            let (response, _) = run("notice", clicks, size, &[]);
            let execution = &response["execution"];
            assert_eq!(execution["status"], "execution-failed", "{clicks:?}");
            let reason = execution["reason"].as_str().expect("a reason");
            assert!(reason.starts_with("execution-proof-missing: the executed tree"));
        }
    }
}

#[test]
fn a_replay_that_empties_the_page_is_no_screen() {
    let (response, _) = run("card", &["clear"], SIZES[0], &[]);
    let execution = &response["execution"];
    assert_eq!(execution["status"], "execution-failed", "{execution}");
    let reason = execution["reason"].as_str().expect("a reason");
    assert!(reason.starts_with("execution-mount-unproven: the replay"));
}

#[test]
fn exploration_stops_where_a_step_leaves_the_screen() {
    for size in SIZES {
        let args = ["--explore", "--explore-runs", "3", "--explore-depth", "2"];
        let (response, graph) = run("card", &["orders"], size, &args);
        assert_eq!(response["exploration"]["failed"], 0, "{response}");
        assert_eq!(response["exploration"]["attempts"], 1, "{response}");
        assert_eq!(graph["transitions"], json!([]));
        assert_eq!(graph["configurations"].as_array().map(Vec::len), Some(1));
        assert_eq!(graph["gaps"][0]["reason"], "departure");
        let replay = &graph["replays"][0]["trace"]["replay"];
        assert_eq!(replay["departure"]["route"], "/orders");
        assert!(!graph.to_string().contains("private-"), "{graph}");
    }
}

#[test]
fn a_path_that_leaves_the_screen_is_restored_as_the_screen() {
    let dir = tempfile::tempdir().expect("build");
    let root = dir.path();
    stage(root, "card", &["stay"]);
    let inputs = root.join("inputs.json");
    let graph = root.join("graph.json");
    let expand = |out: &Path, args: &[&str]| {
        let shared = ["--execute", "--inputs", inputs.to_str().expect("inputs")];
        let source = root.join("model/source-model.json");
        let args = [&shared[..], args].concat();
        let (response, stderr) = run_expand_screen_at(&source, "route:/demo", out, SIZES[0], &args);
        assert_eq!(response["status"], "ok", "{response} {stderr}");
        response
    };
    // The controls are tried in the order of the page: Stay, Tab, Orders.
    let search = ["--explore", "--explore-runs", "4", "--explore-depth", "1"];
    let response = expand(&graph, &search);
    assert_eq!(response["exploration"]["failed"], 0, "{response}");
    let graph_written = report_json(&graph);
    let trace = &graph_written["replays"][3]["trace"];
    assert_eq!(trace["replay"]["departure"]["step"], 1, "{trace}");
    assert_eq!(trace["pages"].as_array().map(Vec::len), Some(2));
    let out = root.join("restored.json");
    let file = graph.to_str().expect("graph");
    let response = expand(&out, &["--replay", file, "--replay-id", "r3"]);
    let restored = json!({"id": "r3", "matched": true, "steps": 2});
    assert_eq!(response["replay"], restored);
    let model = report_json(&out);
    assert_eq!(text(&model).as_deref(), Some("Stayed"));
    assert_eq!(model["executedDocument"]["replay"], trace["replay"]);
}
