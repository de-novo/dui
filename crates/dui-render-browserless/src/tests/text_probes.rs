//! Run the original live layout probes through the bundled worker.
//! A previous snapshot can schedule strings, but cannot supply a live box.
use super::{BrowserlessRenderer, Value, prepare_built_document};
use crate::{budget::ProcessBudget, client, process, running};
use dui_ports::ResizeMeasurement;
use serde_json::json;
use std::{collections::BTreeSet, process::Stdio, time::Duration};

const PATH: &str = "/html[1]/body[1]/div[1]";

fn capture(
    script: &str,
    measurements: Option<Value>,
    mut reply: Option<Value>,
    viewport: (u32, u32),
) -> (Value, Value) {
    let live = reply.is_some();
    let mut request = Value::Null;
    let mut respond = |input: &Value| {
        let response = reply.take()?;
        request = input.clone();
        Some(response)
    };
    let measure: Option<&mut ResizeMeasurement<'_>> = live.then_some(&mut respond);
    let execution = capture_with_answers(script, measurements, measure, viewport);
    (execution, request)
}

fn capture_with_answers(
    script: &str,
    measurements: Option<Value>,
    measure: Option<&mut ResizeMeasurement<'_>>,
    viewport: (u32, u32),
) -> Value {
    let source = format!(
        r#"<!doctype html><html><head><meta charset="utf-8"></head><body><script type="module">{script}</script></body></html>"#
    );
    let (_directory, mut job) = prepare_built_document(
        &source,
        "https://generated.example/",
        viewport,
        json!({}),
        &[],
        None,
        measurements,
    );
    // Use the original worker inputs, including the clock and randomness
    // switches that are absent from the renderer's job contract.
    job.document_scripts = false;
    let directory = client::worker_directory(&job).expect("worker directory");
    let node = BrowserlessRenderer::new().node().expect("node");
    let mut command = client::worker_command(&node, &job, directory.path());
    command.args(["--fixed-now", "1700000000000", "--seed", "7"]);
    if measure.is_some() {
        command.arg("--resize-measurement").stdin(Stdio::piped());
    }
    let (child, _running) = running::start(&mut command).expect("launch worker");
    let budget = ProcessBudget::cpu(job.timeout)
        .with_wall_backstop(Some(Duration::from_secs(30)))
        .with_memory_cap(process::rss_safety_cap_bytes(job.memory_cap_bytes));
    let ended = process::run_bounded_process(child, budget, None, measure, &mut |_| {})
        .expect("worker limits");
    let (execution, _) = process::worker_output(
        &ended.output,
        &directory.path().join("execution.json"),
        job.output_size_cap_bytes,
        ("worker", "output tree"),
    )
    .expect("worker");
    assert_eq!(execution["input"]["fixedNow"], 1_700_000_000_000_u64);
    assert_eq!(execution["input"]["seed"], 7);
    assert_eq!(execution["completedWithoutFatalError"], true);
    execution
}

fn run(script: &str) -> Value {
    capture(script, None, None, (1024, 768)).0
}

fn measure(count: usize) -> Value {
    run(&r#"
    const probe = document.createElement('span');
    probe.style.cssText = 'position:absolute;white-space:pre;left:0px;top:-1000px';
    document.body.appendChild(probe);
    for (let i = 0; i < ${count}; i++) {
      probe.textContent = 'a' + i + ' b' + i;
      probe.getBoundingClientRect();
    }
  "#
    .replace("${count}", &count.to_string()))
}

#[test]
fn shared_separators_precede_speculative_words_at_the_run_limit() {
    let out = measure(120);
    let texts = out["textProbes"]["texts"].as_array().expect("runs");
    let all: BTreeSet<_> = texts.iter().map(|t| t.as_str().expect("text")).collect();
    assert_eq!(texts.len(), 256);
    assert_eq!(all.len(), texts.len());
    for n in 0..120 {
        assert!(all.contains(format!("a{n} b{n}").as_str()));
    }
    for word in [" ", "\u{a0}", "a0", "b0"] {
        assert!(all.contains(word));
    }
    assert_eq!(out["measurementReads"]["count"], 120);
}

#[test]
fn observed_runs_can_fill_the_entire_dictionary() {
    let out = measure(256);
    let expected: Vec<_> = (0..256).map(|n| format!("a{n} b{n}")).collect();
    assert_eq!(out["textProbes"]["texts"], json!(expected));
}

#[test]
fn a_single_read_never_schedules_another_text_measurement() {
    assert!(measure(1).get("textProbes").is_none());
}

#[test]
fn the_current_string_and_separators_survive_a_full_previous_batch() {
    let runs: Vec<_> = (0..256)
        .map(|n| {
            if n == 255 {
                "late phrase".into()
            } else {
                n.to_string()
            }
        })
        .collect();
    let feedback = json!({"round":1,"probePaths":["/html[1]/body[1]/span[1]"],"probeTexts":runs});
    let reply = json!({"new phrase":{"x":0,"y":-100,"width":55,"height":14},"\u{a0}":{"x":0,"y":-100,"width":3.5,"height":14}});
    let (out, request) = capture(
        r#"
    const probe = document.createElement('span');
    probe.style.cssText = 'position:absolute;white-space:pre;left:0px;top:-100px';
    document.body.appendChild(probe);
    for (const text of ['new phrase', '\u00a0', 'unmeasured']) {
      probe.textContent = text;
      probe.getBoundingClientRect();
    }
  "#,
        Some(feedback),
        Some(reply),
        (1024, 768),
    );
    let asked = request["probeTexts"].as_array().expect("live runs");
    assert_eq!(asked.len(), 256);
    assert_eq!(
        &asked[..3],
        &[json!("new phrase"), json!(" "), json!("\u{a0}")]
    );
    assert!(asked.contains(&json!("late")));
    let reads = out["measurementReads"]["reads"].as_array().expect("reads");
    assert_eq!(reads.len(), 3);
    assert_eq!(reads[0]["answer"]["width"], 55);
    assert_eq!(reads[1]["answer"]["width"], 3.5);
    assert!(reads[2]["answer"].get("width").is_none());
}

#[test]
fn a_text_change_reuses_the_batch_until_an_unrelated_mutation() {
    let path = "/html[1]/body[1]/span[1]";
    let feedback = json!({"round":1,"probePaths":[path],"probeTexts":["first","second"]});
    let reply = json!({
        "first":{"x":0,"y":-100,"width":21,"height":14},
        "second":{"x":0,"y":-100,"width":34,"height":14}
    });
    let (out, request) = capture(
        r#"
    const probe = document.createElement('span');
    probe.style.cssText = 'position:absolute;white-space:pre;left:0px;top:-100px';
    probe.textContent = 'first';
    document.body.appendChild(probe);
    probe.getBoundingClientRect();
    probe.firstChild.data = 'second';
    probe.getBoundingClientRect();
    document.body.setAttribute('data-other', 'changed');
    probe.getBoundingClientRect();
  "#,
        Some(feedback),
        Some(reply),
        (1024, 768),
    );
    assert_eq!(request["targets"], json!([path]));
    assert_eq!(request["probeTexts"], json!(["first", "second"]));
    let reads = out["measurementReads"]["reads"].as_array().expect("reads");
    assert_eq!(reads.len(), 3);
    assert_eq!(reads[0]["answer"]["width"], 21);
    assert_eq!(reads[1]["answer"]["width"], 34);
    assert_eq!(reads[1]["readTime"], true);
    // The host supplies only one response. A stale answer would be 34 again.
    assert_eq!(reads[2]["status"], "unknown");
    assert!(reads[2].get("answer").is_none());
}

#[test]
fn a_missing_text_page_is_sent_again_with_the_text_just_asked_for() {
    for missing in [false, true] {
        let feedback =
            json!({"round":1,"probePaths":["/html[1]/body[1]/span[1]"],"probeTexts":["first"]});
        let mut questions = Vec::new();
        let mut respond = |request: &Value| {
            let further = request["sameTextPage"].is_string();
            let texts = &request["probeTexts"];
            questions.push((further, texts.clone()));
            if further && missing {
                return None;
            }
            let mut answer = json!({});
            for text in texts.as_array()? {
                let width = match text.as_str()? {
                    "first" => 21,
                    "second" => 34,
                    _ => continue,
                };
                answer[text.as_str()?] = json!({"x":0,"y":-100,"width":width,"height":14});
            }
            Some(answer)
        };
        let out = capture_with_answers(
            r#"
    const probe = document.createElement('span');
    probe.style.cssText = 'position:absolute;white-space:pre;left:0px;top:-100px';
    probe.textContent = 'first';
    document.body.appendChild(probe);
    probe.getBoundingClientRect();
    probe.firstChild.data = 'second';
    probe.getBoundingClientRect();
  "#,
            Some(feedback),
            Some(&mut respond),
            (1024, 768),
        );
        let mut expected = vec![(false, json!(["first"])), (true, json!(["second"]))];
        if missing {
            expected.push((false, json!(["second", "first"])));
        }
        assert_eq!(questions, expected);
        let reads = &out["measurementReads"]["reads"];
        assert_eq!(reads[0]["answer"]["width"], 21);
        assert_eq!(reads[1]["answer"]["width"], 34);
        assert_eq!(reads[1]["readTime"], true);
    }
}

#[test]
fn an_empty_answer_keeps_the_batch_and_does_not_repeat_the_question() {
    let mut questions = Vec::new();
    let mut respond = |request: &Value| {
        let further = request["sameTextPage"].is_string();
        questions.push((further, request["probeTexts"].clone()));
        if further {
            return Some(json!({}));
        }
        Some(json!({"first":{"x":0,"y":-100,"width":21,"height":14}}))
    };
    let out = capture_with_answers(
        r#"
    const el = document.createElement('div');
    el.style.cssText = 'position:absolute;white-space:pre;left:0px;top:-100px';
    document.body.appendChild(el);
    for (const label of ['first', 'second', 'second', 'first']) {
      el.textContent = label;
      el.getBoundingClientRect();
    }
  "#,
        Some(json!({"round":1,"probePaths":[PATH],"probeTexts":["first"]})),
        Some(&mut respond),
        (1024, 768),
    );
    assert_eq!(
        questions,
        [(false, json!(["first"])), (true, json!(["second"]))]
    );
    let reads = &out["measurementReads"]["reads"];
    assert_eq!(reads[0]["answer"]["width"], 21);
    assert_eq!(reads[1]["status"], "unknown");
    assert_eq!(reads[2]["status"], "unknown");
    assert_eq!(reads[3]["answer"]["width"], 21);
}

fn previous(prior: &str, size: Value) -> Value {
    json!({"round":1,"lookups":[{"xpath":prior,"settledXpath":PATH}],"boxes":{(PATH):size}})
}

#[test]
fn a_refused_unannounced_text_cannot_borrow_the_settled_width() {
    for read in ["el.getBoundingClientRect()", "el.getClientRects()[0]"] {
        let script = r#"
const el = document.createElement('div');
el.style.cssText = 'position:absolute;white-space:pre;left:0px;top:-100px';
document.body.appendChild(el);
el.textContent = 'new';
const width = READ.width;
el.textContent = 'observed-width=' + width;
"#
        .replace("READ", read);
        for stored in [
            json!({"x":0,"y":-100,"width":110,"height":14}),
            json!({"sizeOnly":true,"rectSize":{"width":110,"height":14}}),
        ] {
            for (reply, expected) in [
                (Value::Null, "NaN"),
                (json!({"new":{"x":0,"y":-100,"width":31,"height":14}}), "31"),
            ] {
                let (out, request) = capture(
                    &script,
                    Some(previous(PATH, stored.clone())),
                    Some(reply),
                    (1024, 768),
                );
                assert_eq!(request["targets"], json!([PATH]));
                assert_eq!(request["probeTexts"], json!(["new"]));
                assert!(
                    out.to_string()
                        .contains(&format!("observed-width={expected}")),
                    "{read}: {out}"
                );
                let report = &out["measurementReads"];
                let sample = &report["reads"][0];
                assert!(sample.get("repeatOf").is_none());
                let row = &report["lookups"][0];
                assert_eq!(row["xpath"], PATH);
                if expected == "NaN" {
                    assert_eq!(sample["status"], "unknown");
                    assert!(sample.get("answer").is_none());
                    assert!(row.get("textRun").is_none());
                } else {
                    assert_eq!(sample["readTime"], true);
                    assert_eq!(sample["answer"]["width"], 31);
                    assert!(row["textRun"][0].is_string());
                    assert_eq!(row["textRun"][3], 31);
                }
            }
        }
    }
}

#[test]
fn partial_rectangles_retain_unknown_coordinates_and_reasons() {
    for (prior, size, expected) in [
        (PATH, json!({"width":110,"height":43}), "110/43"),
        (PATH, json!({"width":110}), "NaN/NaN"),
        ("/different", json!({"width":110,"height":43}), "NaN/NaN"),
    ] {
        let feedback = previous(prior, json!({"sizeOnly":true,"rectSize":size}));
        let (out, _) = capture(
            r#"
      const el = document.createElement('div');
      document.body.appendChild(el);
      const r = el.getBoundingClientRect();
      el.textContent = 'read=' + [r.width,r.height,r.x,r.y,r.top,r.left,r.bottom,r.right].join('/');
    "#,
            Some(feedback),
            None,
            (1024, 768),
        );
        assert!(
            out.to_string()
                .contains(&format!("read={expected}/NaN/NaN/NaN/NaN/NaN/NaN"))
        );
        assert_eq!(out["measurementReads"]["reads"][0]["status"], "unknown");
    }
}

#[test]
fn client_width_after_a_mutation_needs_a_current_aligned_measurement() {
    for (prior, answer, expected) in [
        (PATH, Some(json!({"sizeOnly":true,"clientWidth":77})), "77"),
        (PATH, Some(json!({"sizeOnly":true})), "NaN"),
        ("/different", None, "NaN"),
    ] {
        let feedback = previous(prior, json!({"sizeOnly":true,"clientWidth":110}));
        let live = answer.is_some();
        let (out, request) = capture(
            r#"
      const el = document.createElement('div');
      document.body.appendChild(el);
      el.style.width = '77px';
      el.textContent = 'read=' + [el.clientWidth, el.clientHeight, el.getBoundingClientRect().width].join('/');
    "#,
            Some(feedback),
            answer.map(|v| json!({(PATH):v})),
            (1024, 768),
        );
        assert!(
            out.to_string()
                .contains(&format!("read={expected}/NaN/NaN"))
        );
        if live {
            assert_eq!(request["rectanglePath"], PATH);
        }
    }
}

#[test]
fn svg_bounds_transform_descendants_but_keep_the_target_local() {
    let out = run(r#"
    document.body.innerHTML = '<svg><g transform="translate(100 90)"><path transform="translate(3 5)" d="M0.5,0 V0.5 H380.5 V0"/></g><path d="m10 20 h5 -12 v-4 10 z l1 -2"/></svg>';
    const [group, axis, relative] = document.querySelectorAll('g,path');
    const box = el => { const b = el.getBBox(); return [b.x,b.y,b.width,b.height].join('/'); };
    document.body.setAttribute('data-bounds', [box(group),box(axis),box(relative)].join('|'));
  "#);
    assert!(
        out.to_string()
            .contains("3.5/5/380/0.5|0.5/0/380/0.5|3/16/12/10")
    );
}

fn indices(tree: &Value) -> Vec<Option<u64>> {
    fn child<'a>(tree: &'a Value, tag: &str) -> &'a Value {
        tree["children"]
            .as_array()
            .expect("list")
            .iter()
            .find(|node| node["tag"] == tag)
            .expect("child")
    }
    child(child(tree, "body"), "div")["children"]
        .as_array()
        .expect("children")
        .iter()
        .map(|node| node["childIndex"].as_u64())
        .collect()
}

#[test]
fn snapshot_indices_keep_gaps_and_public_indices_keep_every_position() {
    let feedback = previous(PATH, json!({"sizeOnly":true,"clientHeight":88}));
    let reply = json!({(PATH):{"sizeOnly":true,"clientWidth":60,"clientHeight":73}});
    let (out, request) = capture(
        r#"
    const el = document.createElement('div');
    el.innerHTML = '<b>first</b><!--gap--><i>last</i>';
    document.body.appendChild(el);
    document.body.setAttribute('data-size', String(el.clientHeight));
  "#,
        Some(feedback),
        Some(reply),
        (1024, 768),
    );
    assert_eq!(indices(&request["tree"]), [None, Some(2)]);
    assert_eq!(indices(&out["tree"]), [Some(0), Some(2)]);
    assert_eq!(out["measurementReads"]["reads"][0]["answer"], 73);
}

#[test]
fn a_queued_observer_shares_a_read_only_in_an_unchanged_document() {
    for mutate in [false, true] {
        let feedback = json!({"round":2,"compactFeedback":true,"lookups":[{"xpath":PATH,"settledXpath":PATH},{"xpath":PATH,"settledXpath":PATH,"registration":1,"deliveryTime":true}],"boxes":{(PATH):{"sizeOnly":true,"clientWidth":110}}});
        let reply = json!({(PATH):{"sizeOnly":true,"clientWidth":77,"resize":{"contentWidth":77,"contentHeight":23,"paddingLeft":0,"paddingTop":0,"borderWidth":77,"borderHeight":23}}});
        let script = r#"
      const el = document.createElement('div');
      document.body.appendChild(el);
      new ResizeObserver(() => document.title = 'delivered').observe(el);
      window.widthAtRead = el.clientWidth;
      if (${mutate}) el.style.width = '88px';
    "#
        .replace("${mutate}", &mutate.to_string());
        let (out, request) = capture(&script, Some(feedback), Some(reply), (1024, 768));
        assert_eq!(request["targets"], json!([PATH]));
        let reads = out["measurementReads"]["reads"].as_array().expect("reads");
        let read = |api: &str| reads.iter().find(|r| r["api"] == api).expect("api");
        assert_eq!(read("clientWidth")["answer"], 77);
        assert_eq!(
            read("ResizeObserver")["status"],
            if mutate { "unknown" } else { "known" }
        );
    }
}

#[test]
fn nested_svg_text_keeps_its_origin_size_and_central_baseline() {
    let out = run(r#"
    document.body.innerHTML = '<svg><text x="1" y="3"><tspan y="20" font-size="10"><tspan x="7" dominant-baseline="central">Apr 1</tspan></tspan></text></svg>';
    const b = document.querySelector('text').getBBox();
    document.body.setAttribute('data-run', [b.x,b.y,b.height].join('/'));
  "#);
    assert!(out.to_string().contains("7/14/12"));
}

#[test]
fn transformed_shapes_measure_the_group_and_leave_each_child_local() {
    for viewport in [(390, 844), (1440, 920)] {
        let (out, _) = capture(
            r#"
document.body.innerHTML='<svg><g transform="scale(4)"><rect transform="translate(10 20) scale(2 3)" x="1" y="1" width="8" height="5"/><circle cx="5" cy="7" r="2"/><ellipse cx="9" cy="10" rx="2" ry="1"/><line x1="-1" x2="4" y1="-5" y2="7"/></g><polygon points="1,4 3,8 5,4"/><g id="spin"><rect transform="rotate(90,1,1)" x="1" y="1" width="5" height="2"/></g></svg>';
const box=e=>{const r=e.getBBox();return [r.x,r.y,r.width,r.height].map(Math.round).join('/')};
document.body.dataset.shapes=Array.from(document.querySelectorAll("g,rect,polygon"),box).join("|");
"#,
            None,
            None,
            viewport,
        );
        assert!(
            out.to_string()
                .contains("-1/-5/29/43|1/1/8/5|1/4/4/4|-1/1/2/5|1/1/5/2")
        );
        assert!(
            out["measurementReads"]["reads"]
                .as_array()
                .expect("shape reads")
                .iter()
                .filter(|r| r["api"] == "getBBox")
                .all(|r| r["status"] == "deterministic")
        );
    }
}

#[test]
fn supplementary_characters_and_substrings_keep_their_original_units() {
    let out = run(r#"
document.body.innerHTML='<svg><text font-size="10">A🍋 B</text></svg>';
const el=document.querySelector("text");
document.body.dataset.lengths=[el.getComputedTextLength(),el.getSubStringLength(1,2),el.getSubStringLength(2,1),el.getSubStringLength(3,1)].map(v=>v.toFixed(1)).join("|");
"#);
    assert!(out.to_string().contains("23.2|10.0|10.0|2.8"));
}

#[test]
fn unsupported_path_commands_do_not_publish_control_points_as_a_measured_box() {
    let out = run(r#"
document.body.innerHTML='<svg><path d="M0 0 C0 100 100 100 100 0"/><path d="M1 2 H"/><polyline points="1 2 3"/></svg>';
const boxes=Array.from(document.querySelectorAll("path,polyline"),el=>el.getBBox().height);
document.body.dataset.heights=boxes.join("|");
"#);
    assert!(
        out.to_string().contains("NaN|NaN|NaN"),
        "{}",
        out["measurementReads"]
    );
    let measurements = out["measurementReads"]["reads"]
        .as_array()
        .expect("unsupported shapes");
    assert_eq!(measurements.len(), 3);
    assert_eq!(out["measurementReads"]["nonFiniteAnswers"]["count"], 3);
    for read in measurements {
        assert_eq!(read["status"], "unknown");
        assert_eq!(read["pendingReason"], "unsupported-svg-geometry");
        assert!(read.get("answer").is_none());
    }
}
