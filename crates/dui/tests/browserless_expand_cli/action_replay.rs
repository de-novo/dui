//! One compiled page whose next click depends on information outside its DOM.
use crate::expanded::{expanded_text_by_id, report_json};
use crate::fixture::write_fixture;
use crate::route_fixture::run_expand_screen_at;
use serde_json::{Value, json};
use std::{fs, path::Path};

const CARD: &str = "src/routes/login.tsx#LoginCard";
const CLIENT: &str = r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
main.innerHTML = '<label>Query<input id="query"></label><fieldset disabled><button id="retry">Retry</button></fieldset><p id="answer">Loading</p>';
document.body.appendChild(main);
const query = document.getElementById('query');
const retry = document.getElementById('retry');
const answer = document.getElementById('answer');
const ready = localStorage.getItem('ready') === 'yes';
let clicks = 0;
fetch('/items').then(async response => { answer.textContent = (await response.json()).message; });
query.addEventListener('input', event => {
  if (document.activeElement === query && event.bubbles && query.value === 'pear') {
    retry.parentElement.disabled = false;
  }
});
retry.addEventListener('click', () => {
  if (++clicks === 2 && ready) {
    setTimeout(async () => {
      const response = await fetch('/items?retry=1');
      answer.textContent = (await response.json()).join(', ');
    }, 10);
  }
});
"#;

fn actions() -> Value {
    json!({"id":"find-orders","steps":[
        {"kind":"click","targetId":"retry"},
        {"kind":"focus","targetId":"query"},
        {"kind":"input","targetId":"query","sampleId":"fruit","value":"pear"},
        {"kind":"click","targetId":"retry"},
        {"kind":"click","targetId":"retry"}
    ]})
}

fn stage(root: &Path, replay: Option<Value>, ready: bool) {
    write_fixture(root, CLIENT);
    let source = root.join("model/source-model.json");
    let mut model = report_json(&source);
    model["screens"] = json!([{
        "id":"route:/demo", "route":"/demo", "name":"Demo", "component":CARD,
        "origin":"syntax", "location":model["components"][0]["location"]
    }]);
    fs::write(&source, model.to_string()).expect("screen");
    let path = root.join("inputs.json");
    let mut inputs = report_json(&path);
    let execution = &mut inputs["states"]["default"]["execution"];
    execution["resources"] = json!({
        "/items":{"status":503,"body":{"message":"Busy"}},
        "/items?retry=1":{"body":["Plum"],"provenance":"catalog"}
    });
    if ready {
        execution["storage"] = json!({"ready":"yes"});
    }
    if let Some(plan) = replay {
        execution["replay"] = plan;
    }
    let name = if ready { "member" } else { "guest" };
    let base = inputs["states"]["default"].take();
    inputs["states"] = json!({(name):base});
    inputs["defaultState"] = json!(name);
    fs::write(&path, inputs.to_string()).expect("inputs");
}

fn run(root: &Path, size: (u32, u32)) -> (Value, Value, Value) {
    run_at(root, size, &[])
}

fn run_at(root: &Path, size: (u32, u32), extra: &[&str]) -> (Value, Value, Value) {
    let out = root.join("out.json");
    let report = root.join("report.json");
    let source = root.join("model/source-model.json");
    let inputs = root.join("inputs.json");
    let (response, stderr) = run_expand_screen_at(
        &source,
        "route:/demo",
        &out,
        size,
        &[
            &[
                "--inputs",
                inputs.to_str().expect("inputs"),
                "--state",
                "default",
                "--execute",
                "--execution-report",
                report.to_str().expect("report"),
            ][..],
            extra,
        ]
        .concat(),
    );
    assert_eq!(
        response["execution"]["status"], "executed",
        "{response} {stderr}"
    );
    (
        report_json(&out),
        response["execution"]["evidence"].clone(),
        report_json(&report),
    )
}

#[test]
fn replay_keeps_the_first_click_even_when_only_the_second_changes_the_screen() {
    for size in [(390, 844), (1440, 920)] {
        for ready in [true, false] {
            let mut previous = None;
            for _ in 0..2 {
                let dir = tempfile::tempdir().expect("build");
                stage(dir.path(), Some(actions()), ready);
                let (model, evidence, report) = run(dir.path(), size);
                let answer =
                    expanded_text_by_id(&model.to_string(), CARD, "answer").expect("answer");
                assert_eq!(answer, if ready { "Plum" } else { "Busy" });
                let trace = &model["executedDocument"]["replay"];
                assert_eq!(trace["id"], "find-orders", "{trace}");
                assert_eq!(
                    trace["initialState"],
                    if ready { "member" } else { "guest" }
                );
                assert_eq!(report["replay"], *trace);
                assert!(report.get("replayFacts").is_none());
                assert_eq!(report["secondRun"]["same"], true, "{}", report["secondRun"]);
                assert!(model["executedDocument"]["determinism"]["seed"].is_number());
                assert_eq!(*trace, evidence["replay"]);
                let steps = trace["steps"].as_array().expect("step evidence");
                let results = steps
                    .iter()
                    .map(|v| v["outcome"].as_str().expect("outcome"))
                    .collect::<Vec<_>>();
                assert_eq!(
                    results,
                    [
                        "disabled",
                        "changed",
                        "changed",
                        "unchanged",
                        if ready { "changed" } else { "unchanged" }
                    ]
                );
                assert_eq!(steps[1]["effects"]["focus"], true);
                assert_eq!(steps[2]["effects"]["control"], true);
                assert_eq!(steps[4]["effects"]["requests"], ready);
                assert_eq!(steps[2]["sampleId"], "fruit");
                assert_eq!(steps[2]["kind"], "input");
                assert_eq!(steps[2]["targetId"], "query");
                assert!(!trace.to_string().contains("pear"));
                assert!(!trace.to_string().contains("ready"));
                let replies = &report["network"]["answered"];
                assert_eq!(
                    replies.as_array().expect("replies").len(),
                    if ready { 2 } else { 1 }
                );
                if ready {
                    assert_eq!(replies[1]["provenance"], "catalog");
                }
                if let Some(before) = previous {
                    assert_eq!(*trace, before);
                }
                eprintln!(
                    "{}×{} ready={ready} → {answer}, {results:?}",
                    size.0, size.1
                );
                previous = Some(trace.clone());
            }
        }
    }
}

#[test]
fn unavailable_or_ambiguous_controls_stop_the_prefix_without_guessing() {
    for (target, reason) in [
        ("missing", "missing"),
        ("duplicate", "ambiguous"),
        ("password", "unsupported"),
    ] {
        let dir = tempfile::tempdir().expect("build");
        let root = dir.path();
        let plan = json!({"id":"check","steps":[
            {"kind":"input","targetId":target,"sampleId":"fruit","value":"pear"},
            {"kind":"focus","targetId":"query"}
        ]});
        stage(root, Some(plan), false);
        let extra = r#"
main.insertAdjacentHTML('beforeend','<input id="password" type="password"><input id="duplicate"><input id="duplicate">');
document.getElementById('query').addEventListener('focus',()=>answer.textContent='Wrong target');
"#;
        fs::write(
            root.join("project/dist/assets/index.js"),
            format!("{CLIENT}{extra}"),
        )
        .expect("extra controls");
        let (model, _, _) = run(root, (390, 844));
        let steps = &model["executedDocument"]["replay"]["steps"];
        assert_eq!(steps[0]["outcome"], reason, "{steps}");
        assert_eq!(steps[1]["outcome"], "unvisited");
        assert_eq!(
            expanded_text_by_id(&model.to_string(), CARD, "answer").as_deref(),
            Some("Busy")
        );
    }
}

#[test]
fn invalid_commands_do_not_run_or_echo_the_sample() {
    let dir = tempfile::tempdir().expect("build");
    let root = dir.path();
    let plan = json!({"id":"check","steps":[{"kind":"click","targetId":"retry","value":"private-sample-token"}]});
    stage(root, Some(plan), false);
    let (response, stderr) =
        crate::fixture::run_expand(root, &root.join("invalid.json"), &["--execute"]);
    assert_ne!(response["status"], "ok", "{response}");
    let message = format!("{response} {stderr}");
    assert!(message.contains("replay"), "{message}");
    assert!(!message.contains("private-sample-token"));
}

#[test]
fn the_same_project_runs_without_a_plan_even_after_a_replay() {
    let dir = tempfile::tempdir().expect("build");
    let root = dir.path();
    stage(root, Some(actions()), true);
    let (active, _, _) = run(root, (390, 844));
    assert_eq!(
        expanded_text_by_id(&active.to_string(), CARD, "answer").as_deref(),
        Some("Plum")
    );
    let file = root.join("inputs.json");
    let mut inputs = report_json(&file);
    let execution = inputs["states"]["member"]["execution"]
        .as_object_mut()
        .expect("execution");
    let plan = execution.remove("replay").expect("plan");
    execution.insert(
        "bootData".into(),
        json!({"_duiReplay":{"plan":plan,"initialState":"injected"}}),
    );
    fs::write(file, inputs.to_string()).expect("inputs");
    let (model, evidence, report) = run(root, (390, 844));
    assert_eq!(
        expanded_text_by_id(&model.to_string(), CARD, "answer").as_deref(),
        Some("Busy")
    );
    for value in [&model["executedDocument"], &evidence, &report] {
        assert!(value.get("replay").is_none());
    }
}

#[test]
fn matching_first_clicks_keep_distinct_starting_states_at_settle() {
    for size in [(390, 844), (1440, 920)] {
        let mut prior = None;
        for ready in [false, true] {
            let dir = tempfile::tempdir().expect("build");
            let mut prefix = actions();
            prefix["steps"].as_array_mut().expect("commands").pop();
            stage(dir.path(), Some(prefix), ready);
            let (model, _, report) = run_at(dir.path(), size, &["--execute-time-ms", "settle"]);
            let trace = &model["executedDocument"]["replay"];
            assert_eq!(
                trace["initialState"],
                if ready { "member" } else { "guest" }
            );
            assert_eq!(trace["steps"][3]["outcome"], "unchanged");
            assert_eq!(
                report["network"]["answered"]
                    .as_array()
                    .expect("requests")
                    .len(),
                1
            );
            let text = expanded_text_by_id(&model.to_string(), CARD, "answer");
            assert_eq!(text.as_deref(), Some("Busy"));
            let facts = (
                trace["steps"].clone(),
                model["components"][0]["root"].clone(),
            );
            assert!(facts.1.is_object(), "expanded component");
            if let Some(previous) = prior {
                assert_eq!(
                    facts, previous,
                    "same controls and markup at the first click"
                );
            }
            prior = Some(facts);
        }
    }
}

#[test]
fn replay_effects_end_at_the_selected_time_instead_of_a_later_timer() {
    for (time, ready) in [("settle", false), ("1000", true)] {
        let dir = tempfile::tempdir().expect("build");
        let root = dir.path();
        stage(root, Some(actions()), true);
        let delayed = CLIENT.replace("}, 10);", "}, 1000);");
        assert_ne!(delayed, CLIENT);
        fs::write(root.join("project/dist/assets/index.js"), delayed).expect("timer");
        let (model, _, report) = run_at(root, (390, 844), &["--execute-time-ms", time]);
        let trace = &model["executedDocument"]["replay"];
        let last = &trace["steps"][4];
        let text = expanded_text_by_id(&model.to_string(), CARD, "answer");
        assert_eq!(text.as_deref(), Some(if ready { "Plum" } else { "Busy" }));
        assert_eq!(
            report["network"]["answered"]
                .as_array()
                .expect("requests")
                .len(),
            if ready { 2 } else { 1 }
        );
        assert_eq!(last["effects"]["requests"], ready, "selected {time} {last}");
        assert_eq!(last["effects"]["markup"], ready);
        assert_eq!(last["outcome"], if ready { "changed" } else { "unchanged" });
    }
}

fn delayed_controls(root: &Path, timer: &str) {
    let plan = json!({"id":"deferred","steps":[
        {"kind":"click","targetId":"arm"}, {"kind":"click","targetId":"accept"}
    ]});
    stage(root, Some(plan), false);
    let extra = r#"
main.insertAdjacentHTML('beforeend', '<button id="arm">Arm</button><button id="accept">Wait</button>');
const arm = document.getElementById('arm');
const accept = document.getElementById('accept');
let permitted = false;
arm.onclick = () => setTimeout(() => { DELAYED }, 1000);
accept.onclick = () => { if (permitted) answer.textContent = 'Done'; };
"#;
    fs::write(
        root.join("project/dist/assets/index.js"),
        format!("{CLIENT}\n{}", extra.replace("DELAYED", timer)),
    )
    .expect("delayed controls");
}

#[test]
fn a_later_action_cannot_be_selected_before_its_invisible_prerequisite() {
    let dir = tempfile::tempdir().expect("build");
    let root = dir.path();
    delayed_controls(root, "permitted = true;");
    let (reply, stderr) = run_expand_screen_at(
        &root.join("model/source-model.json"),
        "route:/demo",
        &root.join("early.json"),
        (390, 844),
        &[
            "--inputs",
            root.join("inputs.json").to_str().expect("inputs"),
            "--state",
            "default",
            "--execute",
            "--execute-time-ms",
            "500",
        ],
    );
    assert_eq!(reply["execution"]["status"], "execution-failed", "{stderr}");
    assert!(reply.to_string().contains("time-before-settle"), "{reply}");
    let (model, _, report) = run_at(root, (390, 844), &["--execute-time-ms", "settle"]);
    assert_eq!(
        expanded_text_by_id(&model.to_string(), CARD, "answer").as_deref(),
        Some("Done")
    );
    assert_eq!(report["timeStates"]["selection"]["timeMs"], 1500);
    assert_eq!(report["replay"]["steps"][0]["outcome"], "unchanged");
    assert_eq!(report["replay"]["steps"][1]["effects"]["markup"], true);
}

#[test]
fn a_blocked_final_action_and_its_report_refer_to_the_same_document() {
    for (timer, reason) in [
        ("accept.disabled = true;", "disabled"),
        ("accept.remove();", "missing"),
    ] {
        let dir = tempfile::tempdir().expect("build");
        let root = dir.path();
        delayed_controls(root, timer);
        let (model, _, report) = run_at(root, (1440, 920), &["--execute-time-ms", "settle"]);
        let trace = &model["executedDocument"]["replay"]["steps"];
        assert_eq!(trace[1]["outcome"], reason);
        let html = report["html"].as_str().expect("selected html");
        if reason == "missing" {
            assert!(!html.contains(r#"id="accept""#), "{html}");
        } else {
            assert!(html.contains(r#"id="accept" disabled"#), "{html}");
        }
        assert_eq!(report["timeStates"]["selection"]["timeMs"], 1500);
        assert_eq!(trace[0]["effects"]["markup"], true);
        assert_eq!(report["secondRun"]["same"], true);
    }
}

#[test]
fn observe_property_changes_even_when_the_markup_and_clicked_button_are_unchanged() {
    let dir = tempfile::tempdir().expect("build");
    let root = dir.path();
    let plan = json!({"id":"properties","steps":[
        {"kind":"input","targetId":"locked","sampleId":"fruit","value":"pear"},
        {"kind":"click","targetId":"tick"},
        {"kind":"click","targetId":"copy"},
        {"kind":"click","targetId":"copy"},
        {"kind":"click","targetId":"pick"},
        {"kind":"click","targetId":"side"},
        {"kind":"click","targetId":"tick"}
    ]});
    stage(root, Some(plan), false);
    let extra = r#"
main.insertAdjacentHTML('beforeend','<input id="locked" readonly><input type="checkbox" id="tick"><textarea id="notes"></textarea><button id="copy">Copy</button><select id="choice"><option>A</option><option>B</option></select><button id="pick">Pick</button><button id="side" hidden>Skip</button>');
document.getElementById('copy').onclick = () => { document.getElementById('notes').value = 'sample-only'; };
document.getElementById('pick').onclick = () => { document.getElementById('choice').selectedIndex = 1; };
"#;
    fs::write(
        root.join("project/dist/assets/index.js"),
        format!("{CLIENT}{extra}"),
    )
    .expect("controls");
    let (model, _, report) = run(root, (390, 844));
    let steps = &model["executedDocument"]["replay"]["steps"];
    assert_eq!(steps[0]["outcome"], "readOnly");
    for i in [1, 2, 4] {
        assert_eq!(steps[i]["effects"]["control"], true, "step {i} {steps}");
        assert_eq!(steps[i]["effects"]["markup"], false);
    }
    assert_eq!(steps[3]["outcome"], "unchanged");
    assert_eq!(steps[5]["outcome"], "unsupported");
    assert_eq!(steps[6]["outcome"], "unvisited");
    assert!(!steps.to_string().contains("sample-only"));
    assert_eq!(report["secondRun"]["same"], true);
}
