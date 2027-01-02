//! Canvas drawings recorded as evidence.

use crate::expanded::{expanded_text_by_id, find_expanded_element};
use crate::fixture::{run_expand, write_fixture};
use serde_json::Value;
use std::fs;

#[test]
fn canvas_frame_records_by_default_and_requires_complete_bounded_evidence_at_the_checkpoint() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.getElementById('root').appendChild(main);
function surface(id) {
 const canvas = document.createElement('canvas');
 canvas.id = id;
 canvas.setAttribute('data-dui-canvas-frame', 'spoof');
 main.appendChild(canvas);
 return canvas.getContext('2d');
}
const ctx = surface('chart');
const start = Date.now();
setTimeout(() => {
 ctx.canvas.setAttribute('data-elapsed',String(new Date().getTime() - start));
}, 16);
ctx.fillStyle = '#357';
ctx.translate(3, 4);
for (let i=0;i<5000;i++) {
  ctx.save(); ctx.resetTransform(); ctx.clearRect(0,0,300,150); ctx.restore();
  ctx.beginPath(); ctx.moveTo(0,0); ctx.lineTo(9,9); ctx.stroke();
  ctx.fillText('actual',2,3,undefined);
}
cancelAnimationFrame(requestAnimationFrame(() => ctx.drawImage({},0,0)));
const clip = surface('clipped');
const cycle = {}; cycle.self = cycle;
clip.save(cycle); clip.restore(cycle);
clip.fillRect(1,1,2,2); clip.save(); clip.beginPath(); clip.rect(0,0,1,1);
clip.clip(); clip.clearRect(0,0,300,150); clip.restore();
const separate = new Path2D();
separate.arc(20,30,1,NaN,NaN);
separate.rect(2,2,4,5);
clip.stroke(separate);
separate.lineTo(0,0);
const path = surface('old-path');
path.rect(1,2,3,4); path.clearRect(0,0,300,150); path.fill();
const image = surface('image');
image.fillRect(1,2,3,4); image.drawImage({},0,0);
const read = surface('read');
read.getImageData(0,0,1,1); read.fillRect(1,2,3,4);
const lateRead = surface('late-read');
lateRead.fillRect(1,2,3,4); lateRead.getImageData(0,0,1,1);
const large = surface('large');
for(let i=0;i<4200;i++) large.fillRect(i,0,1,1);
const reset = surface('reset');
reset.fillRect(1,2,3,4); reset.canvas.width = 123; reset.fillRect(7,8,9,10);
const attr = surface('attribute');
attr.fillRect(1,2,3,4); attr.canvas.setAttribute('width','300');
const extra = surface('extra');
extra.fillRect(1,2,3,4);
"#,
    );
    let out = directory.path().join("frame.json");
    for virtual_clock in [false, true, false] {
        let mut args = vec!["--execute"];
        if virtual_clock {
            args.extend(["--execute-canvas-frame", "--execute-virtual-clock"]);
        }
        let (response, stderr) = run_expand(directory.path(), &out, &args);
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let model: Value = serde_json::from_slice(&fs::read(&out).expect("read")).expect("model");
        let root = &model["components"]
            .as_array()
            .expect("components")
            .iter()
            .find(|item| item["id"] == "src/routes/login.tsx#LoginCard")
            .expect("component")["root"];
        let props = |id: &str| &find_expanded_element(root, id).expect("canvas")["props"];
        assert_eq!(
            props("chart")["data-elapsed"]["value"],
            if virtual_clock { "16" } else { "0" }
        );
        for id in [
            "old-path",
            "image",
            "late-read",
            "large",
            "attribute",
            "extra",
        ] {
            assert_eq!(
                props(id)["data-dui-canvas-status"]["value"],
                "unrenderable",
                "{id}"
            );
            assert!(props(id).get("data-dui-canvas-frame").is_none());
        }
        let frame = |id: &str| &props(id)["data-dui-canvas-frame"]["value"];
        assert_eq!(
            props("chart")["data-dui-canvas-status"]["value"],
            "recorded"
        );
        assert_eq!(props("read")["data-dui-canvas-status"]["value"], "recorded");
        assert_eq!(
            frame("read")["commands"],
            serde_json::json!([["fillRect", 1.0, 2.0, 3.0, 4.0]])
        );
        assert_eq!(
            frame("chart")["commands"],
            serde_json::json!([
                ["set", "fillStyle", "#357"],
                ["setTransform", 1.0, 0.0, 0.0, 1.0, 3.0, 4.0],
                ["save"],
                ["setTransform", 1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                ["restore"],
                ["beginPath"],
                ["moveTo", 0.0, 0.0],
                ["lineTo", 9.0, 9.0],
                ["stroke"],
                ["fillText", "actual", 2.0, 3.0]
            ])
        );
        assert_eq!(frame("clipped")["commands"][2][0], "fillRect");
        let commands = frame("clipped")["commands"].as_array().expect("commands");
        assert_eq!(
            &commands[commands.len() - 3..],
            &[
                serde_json::json!(["path2D"]),
                serde_json::json!(["rect", 2.0, 2.0, 4.0, 5.0]),
                serde_json::json!(["strokePath"])
            ]
        );
        assert_eq!(frame("reset")["width"], 123.0);
        assert_eq!(
            frame("reset")["commands"],
            serde_json::json!([["fillRect", 7.0, 8.0, 9.0, 10.0]])
        );
    }
}

#[test]
fn canvas_frame_records_proven_transparent_bitmaps_and_keeps_divergent_control_unknown() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.id = 'canvas-fixture';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.getElementById('root').appendChild(main);
function addCanvas(id) {
  const canvas = document.createElement('canvas');
  canvas.id = id;
  canvas.width = 160;
  canvas.height = 90;
  main.appendChild(canvas);
  return canvas;
}

const empty = addCanvas('empty-context');
empty.getContext('2d');

const labels = addCanvas('chart-labels').getContext('2d');
labels.fillRect(1, 2, 3, 4);
labels.fillText('missing', NaN, 4, undefined);
labels.strokeText('missing', 4, -Infinity);
labels.fillText('missing', 4, 5, Infinity);
labels.fillRect(Infinity, 0, 1, 1);
labels.strokeRect(0, NaN, 1, 1);
labels.clearRect(0, 0, Infinity, Infinity);
labels.fillText('visible', 4, 5);
const tooLarge = addCanvas('large-label').getContext('2d');
tooLarge.fillText('finite but out of budget', 65537, 3);

const clears = addCanvas('clears-only');
const clearsContext = clears.getContext('2d');
clearsContext.scale(2, 2);
clearsContext.clearRect(0, 0, 80, 45);
clearsContext.save();
clearsContext.translate(3, 4);
clearsContext.clearRect(0, 0, 80, 45);
clearsContext.restore();
clearsContext.setTransform(1, 0, 0, 1, 0, 0);

const clipOnly = addCanvas('clip-only');
const clipContext = clipOnly.getContext('2d');
clipContext.save();
clipContext.beginPath();
clipContext.rect(4, 4, 20, 20);
clipContext.clip();

const transferred = addCanvas('transferred-control');
const transferredOffscreen = transferred.transferControlToOffscreen();
let transferThrew = false;
try {
  transferred.getContext('2d');
} catch (error) {
  transferThrew = error.name === 'InvalidStateError';
}
transferredOffscreen.getContext('2d');
main.setAttribute('data-transfer-threw', String(transferThrew));

const second = addCanvas('second-context-type');
second.getContext('webgl');
const second2d = second.getContext('2d');
if (second2d) second2d.clearRect(0, 0, 160, 90);

const hitTest = addCanvas('hit-test');
const hitTestContext = hitTest.getContext('2d');
hitTestContext.beginPath();
hitTestContext.rect(4, 4, 20, 20);
hitTestContext.isPointInPath(5, 5);
"#,
    );
    let out = directory.path().join("transparent-frames.json");
    let report_path = directory.path().join("transparent-frames-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let model: Value = serde_json::from_slice(&fs::read(&out).expect("read")).expect("model");
    let root = &model["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|item| item["id"] == "src/routes/login.tsx#LoginCard")
        .expect("component")["root"];
    let props = |id: &str| &find_expanded_element(root, id).expect("element")["props"];
    assert_eq!(
        props("canvas-fixture")["data-transfer-threw"]["value"],
        "true"
    );

    assert_eq!(
        props("chart-labels")["data-dui-canvas-frame"]["value"]["commands"],
        serde_json::json!([
            ["fillRect", 1.0, 2.0, 3.0, 4.0],
            ["fillText", "visible", 4.0, 5.0]
        ])
    );
    assert_eq!(
        props("large-label")["data-dui-canvas-frame-unavailable"]["value"],
        "text"
    );
    assert!(
        model["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|d| d["code"] == "unrenderable-canvas"
                && d["message"]
                    .as_str()
                    .is_some_and(|m| m.contains("frame unavailable: text")))
    );
    for id in ["empty-context", "clears-only", "clip-only"] {
        assert_eq!(
            props(id)["data-dui-canvas-status"]["value"],
            "recorded",
            "{id}"
        );
    }
    assert_eq!(
        props("empty-context")["data-dui-canvas-frame"]["value"]["commands"],
        serde_json::json!([])
    );
    for id in ["clears-only", "clip-only"] {
        let commands = props(id)["data-dui-canvas-frame"]["value"]["commands"]
            .as_array()
            .expect("commands");
        assert!(!commands.is_empty(), "{id}");
        assert!(
            commands.iter().all(|command| matches!(
                command[0].as_str(),
                Some(
                    "beginPath"
                        | "clearRect"
                        | "clip"
                        | "rect"
                        | "restore"
                        | "save"
                        | "setTransform"
                )
            )),
            "{id}: {commands:?}"
        );
    }
    assert!(
        props("clip-only")["data-dui-canvas-frame"]["value"]["commands"]
            .as_array()
            .expect("commands")
            .iter()
            .any(|command| command[0] == "clip")
    );
    for id in ["transferred-control", "second-context-type"] {
        assert_eq!(
            props(id)["data-dui-canvas-status"]["value"],
            "unrenderable",
            "{id}"
        );
        assert!(props(id).get("data-dui-canvas-frame").is_none(), "{id}");
    }
    assert_eq!(
        props("transferred-control")["data-dui-canvas-frame-unavailable"]["value"],
        "control-transferred"
    );
    assert_eq!(
        props("second-context-type")["data-dui-canvas-frame-unavailable"]["value"],
        "unsupported-context-request"
    );
    assert_eq!(
        props("hit-test")["data-dui-canvas-status"]["value"],
        "unrenderable"
    );
    assert!(props("hit-test").get("data-dui-canvas-frame").is_none());
    assert_eq!(
        props("hit-test")["data-dui-canvas-frame-unavailable"]["value"],
        "unresolved-path-query"
    );

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let canvases = report["canvases"].as_array().expect("canvases");
    let transferred_report = canvases
        .iter()
        .find(|canvas| canvas["controlTransferred"] == true)
        .expect("transferred canvas report");
    assert_eq!(
        transferred_report["frameUnavailable"],
        "control-transferred"
    );
    let second_report = canvases
        .iter()
        .find(|canvas| {
            canvas["unsupportedContextRequests"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item == "webgl"))
        })
        .expect("second context report");
    assert_eq!(
        second_report["frameUnavailable"],
        "unsupported-context-request"
    );
    let hit_test_report = canvases
        .iter()
        .find(|canvas| canvas["calls"]["byMethod"]["isPointInPath"].is_number())
        .expect("hit-test canvas report");
    assert_eq!(hit_test_report["frameUnavailable"], "unresolved-path-query");
}

#[test]
fn canvas_frame_belongs_to_the_selected_time_checkpoint() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const canvas = document.createElement('canvas');
canvas.id = 'time-canvas';
main.appendChild(canvas);
document.getElementById('root').appendChild(main);
const ctx = canvas.getContext('2d');
ctx.fillStyle = '#c00000';
ctx.fillRect(0, 0, 20, 20);
setTimeout(() => {
  ctx.fillStyle = '#0000c0';
  ctx.clearRect(0, 0, 300, 150);
  ctx.fillRect(40, 40, 20, 20);
}, 3000);
"#,
    );
    for (time_ms, color, x) in [("500", "#c00000", 0.0), ("3000", "#0000c0", 40.0)] {
        let out = directory.path().join(format!("time-{time_ms}.json"));
        let report = directory.path().join(format!("time-{time_ms}-report.json"));
        let report_arg = report.to_string_lossy().into_owned();
        let (response, stderr) = run_expand(
            directory.path(),
            &out,
            &[
                "--execute",
                "--execute-time-ms",
                time_ms,
                "--execution-report",
                &report_arg,
            ],
        );
        assert_eq!(
            response["execution"]["status"], "executed",
            "{stderr} {response}"
        );
        let model: Value = serde_json::from_slice(&fs::read(&out).expect("read")).expect("model");
        let root = &model["components"]
            .as_array()
            .expect("components")
            .iter()
            .find(|item| item["id"] == "src/routes/login.tsx#LoginCard")
            .expect("component")["root"];
        let canvas = find_expanded_element(root, "time-canvas").expect("canvas");
        let frame = &canvas["props"]["data-dui-canvas-frame"]["value"];
        assert_eq!(
            frame["commands"],
            serde_json::json!([
                ["set", "fillStyle", color],
                ["fillRect", x, if x == 0.0 { 0.0 } else { 40.0 }, 20.0, 20.0]
            ]),
            "time {time_ms}: {}",
            serde_json::to_string_pretty(frame).unwrap_or_default()
        );
        let report: Value =
            serde_json::from_slice(&fs::read(&report).expect("report")).expect("report json");
        let report_commands = report["canvases"][0]["frame"]["commands"]
            .as_array()
            .expect("report commands");
        assert_eq!(report_commands[0][2], color);
        assert_eq!(report_commands[1][1].as_f64(), Some(x));
    }
}

/// A card with a title, a legend and a chart that is drawn on a canvas. The script checks
/// what the 2D context answers.
const CHART_WIDGET: &str = r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const card = document.createElement('section');
card.id = 'chart-card';
card.style.cssText = 'width: 480px; padding: 16px;';
main.appendChild(card);

const title = document.createElement('h2');
title.id = 'chart-title';
title.textContent = 'Quarterly Throughput';
card.appendChild(title);

const canvas = document.createElement('canvas');
canvas.id = 'metrics-canvas';
canvas.width = 420;
canvas.height = 180;
canvas.style.cssText = 'display: block; width: 420px; height: 180px;';
card.appendChild(canvas);

const legend = document.createElement('ul');
legend.id = 'chart-legend';
for (const label of ['Series A', 'Series B']) {
  const item = document.createElement('li');
  item.textContent = label;
  legend.appendChild(item);
}
card.appendChild(legend);

const summary = document.createElement('p');
summary.id = 'canvas-summary';
card.appendChild(summary);
document.getElementById('root').appendChild(main);

const ctx = canvas.getContext('2d', { alpha: true, willReadFrequently: true });
const unwrapped = ctx && ctx.length ? ctx[0] : ctx;
const sameContext = unwrapped && unwrapped.canvas === canvas && canvas.getContext('2d') === ctx;

let illegalCtorThrew = false;
try {
  new CanvasRenderingContext2D();
} catch (error) {
  illegalCtorThrew = error instanceof TypeError;
}

const initialDefaults = [
  ctx instanceof CanvasRenderingContext2D,
  Object.prototype.toString.call(ctx) === '[object CanvasRenderingContext2D]',
  ctx.length === undefined,
  sameContext,
  illegalCtorThrew,
  ctx.fillStyle === '#000000',
  ctx.strokeStyle === '#000000',
  ctx.font === '10px sans-serif',
  ctx.lineWidth === 1,
  ctx.globalAlpha === 1,
  ctx.getContextAttributes().willReadFrequently === true,
  ctx.isContextLost() === false,
];

ctx.save();
ctx.fillStyle = '#2563eb';
ctx.lineWidth = 3;
ctx.font = 'bold 14px/1.4 sans-serif';
ctx.globalAlpha = 0.75;
ctx.setLineDash([4, 2, 1]);
ctx.translate(12, 8);
ctx.scale(2, 2);
const dashDuring = ctx.getLineDash().join(',');
const matrixDuring = ctx.getTransform();
const metrics = ctx.measureText('Q1');
const gradient = ctx.createLinearGradient(0, 0, 420, 0);
gradient.addColorStop(0, '#2563eb');
gradient.addColorStop(1, '#10b981');
ctx.fillStyle = gradient;
ctx.clearRect(0, 0, 420, 180);
ctx.beginPath();
ctx.moveTo(0, 140);
ctx.lineTo(420, 140);
ctx.stroke();
ctx.fillRect(20, 40, 60, 100);
ctx.fillText('Q1', 20, 160);
const pixels = ctx.getImageData(0, 0, 4, 3);
ctx.restore();

const restoredMatrix = ctx.getTransform();
const stateChecks = [
  dashDuring === '4,2,1,4,2,1',
  matrixDuring.a === 2 && matrixDuring.d === 2 && matrixDuring.e === 12 && matrixDuring.f === 8,
  Number.isFinite(metrics.width) && metrics.width > 0,
  pixels.width === 4 && pixels.height === 3 && pixels.data.length === 48 && pixels.data.every((b) => b === 0),
  ctx.fillStyle === '#000000',
  ctx.lineWidth === 1,
  ctx.font === '10px sans-serif',
  ctx.globalAlpha === 1,
  ctx.getLineDash().length === 0,
  restoredMatrix.isIdentity === true,
];

const dataUrl = canvas.toDataURL('image/png');
const offscreen = new OffscreenCanvas(120, 60);
const offCtx = offscreen.getContext('2d');
offCtx.fillRect(0, 0, 120, 60);

canvas.toBlob(async (blob) => {
  const offBlob = await offscreen.convertToBlob({ type: 'image/png' });
  const exportChecks = [
    dataUrl.startsWith('data:image/png;base64,'),
    blob instanceof Blob && blob.type === 'image/png' && blob.size > 0,
    offCtx instanceof OffscreenCanvasRenderingContext2D,
    offBlob instanceof Blob && offBlob.type === 'image/png' && offBlob.size > 0,
  ];
  summary.textContent = `defaults=${initialDefaults.every(Boolean)} state=${stateChecks.every(Boolean)} exports=${exportChecks.every(Boolean)}`;
}, 'image/png');
"#;

#[test]
fn canvas_chart_widget_keeps_card_title_legend_and_reports_unrenderable_with_size() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(directory.path(), CHART_WIDGET);

    let out = directory.path().join("canvas-card.json");
    let report_path = directory.path().join("canvas-card-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let expanded_text = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(
            &expanded_text,
            "src/routes/login.tsx#LoginCard",
            "chart-title"
        )
        .as_deref(),
        Some("Quarterly Throughput")
    );
    assert_eq!(
        expanded_text_by_id(
            &expanded_text,
            "src/routes/login.tsx#LoginCard",
            "canvas-summary"
        )
        .as_deref(),
        Some("defaults=true state=true exports=true")
    );
    assert!(expanded_text.contains("Series A"), "{expanded_text}");
    assert!(expanded_text.contains("Series B"), "{expanded_text}");

    let expanded: Value = serde_json::from_str(&expanded_text).expect("expanded json value");
    let component = expanded["components"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        })
        .expect("LoginCard component");
    assert_chart_canvas_is_unrenderable(&expanded, component);

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    assert_eq!(report["settled"], true);
    assert_eq!(report["errors"], serde_json::json!([]));
    let canvases = report["canvases"].as_array().expect("canvases array");
    assert_eq!(canvases.len(), 2, "{canvases:?}");
    assert_chart_canvas_calls(&canvases[0], &canvases[1]);
}

/// The model says that the chart is not drawn, and how large it is.
fn assert_chart_canvas_is_unrenderable(expanded: &Value, component: &Value) {
    let canvas_node =
        find_expanded_element(&component["root"], "metrics-canvas").expect("canvas element");
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-status"]["value"],
        "unrenderable"
    );
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-reason"]["value"],
        "canvas drawing not rasterized"
    );
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-context"]["value"],
        "2d"
    );
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-width"]["value"],
        "420"
    );
    assert_eq!(
        canvas_node["props"]["data-dui-canvas-height"]["value"],
        "180"
    );
    let diagnostics = expanded["diagnostics"].as_array().expect("diagnostics");
    assert!(
        diagnostics.iter().any(|entry| {
            entry["code"] == "unrenderable-canvas"
                && entry["message"].as_str().is_some_and(|message| {
                    message.contains("unrenderable (canvas drawing not rasterized)")
                        && message.contains("420x180")
                })
        }),
        "expected unrenderable-canvas diagnostic with laid-out size: {diagnostics:?}"
    );
}

/// The report counts what was drawn on the canvas of the page and on the offscreen one.
fn assert_chart_canvas_calls(dom_canvas: &Value, offscreen_canvas: &Value) {
    assert_eq!(dom_canvas["kind"], "html-canvas");
    assert_eq!(dom_canvas["status"], "unrenderable");
    assert_eq!(dom_canvas["reason"], "canvas drawing not rasterized");
    assert_eq!(dom_canvas["laidOutSize"]["width"], 420.0);
    assert_eq!(dom_canvas["laidOutSize"]["height"], 180.0);
    assert_eq!(dom_canvas["contextType"], "2d");
    assert!(
        dom_canvas["calls"]["total"].as_u64().unwrap_or(0) >= 15,
        "{dom_canvas}"
    );
    assert!(
        dom_canvas["calls"]["byKind"]["draw"].as_u64().unwrap_or(0) >= 3,
        "{dom_canvas}"
    );
    assert_eq!(dom_canvas["calls"]["byMethod"]["fillRect"], 1);
    assert_eq!(dom_canvas["calls"]["byMethod"]["save"], 1);
    assert_eq!(dom_canvas["calls"]["byMethod"]["restore"], 1);
    assert_eq!(dom_canvas["textMetrics"]["deterministic"], 1);
    assert_eq!(dom_canvas["textMetrics"]["unresolved"], 0);
    assert_eq!(
        dom_canvas["exports"],
        serde_json::json!([
            {"method": "toDataURL", "type": "image/png", "empty": true},
            {"method": "toBlob", "type": "image/png", "empty": true}
        ])
    );

    assert_eq!(offscreen_canvas["kind"], "offscreen-canvas");
    assert_eq!(offscreen_canvas["status"], "unrenderable");
    assert_eq!(offscreen_canvas["calls"]["byMethod"]["fillRect"], 1);
    assert_eq!(
        offscreen_canvas["exports"],
        serde_json::json!([
            {"method": "convertToBlob", "type": "image/png", "empty": true}
        ])
    );
}

#[test]
fn canvas_zoom_layout_evidence_stays_unscaled_for_css_fallback() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const root = document.createElement('main');
root.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const canvas = document.createElement('canvas');
canvas.id = 'zoomed-canvas';
canvas.width = 100;
canvas.height = 50;
canvas.style.zoom = '2';
root.appendChild(canvas);
document.body.appendChild(root);
canvas.getContext('2d');
"#,
    );
    let out = directory.path().join("canvas-zoom.json");
    let report_path = directory.path().join("canvas-zoom-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");
    let expanded: Value = serde_json::from_str(&fs::read_to_string(&out).expect("expanded json"))
        .expect("expanded json value");
    let component = expanded["components"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        })
        .expect("LoginCard component");
    let canvas = find_expanded_element(&component["root"], "zoomed-canvas").expect("canvas");
    assert_eq!(
        canvas["props"]["data-dui-canvas-width"]["value"], "100",
        "the CSS fallback length must be unscaled so native zoom does not apply twice: {canvas}"
    );
    assert_eq!(canvas["props"]["data-dui-canvas-height"]["value"], "50");
    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let canvases = report["canvases"].as_array().expect("canvases");
    assert_eq!(canvases[0]["laidOutSize"]["width"], 200.0);
    assert_eq!(canvases[0]["laidOutSize"]["height"], 100.0);
}

#[test]
fn canvas_unsupported_webgl_stays_null_and_unresolved_measure_text_is_marked() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.id = 'executed-card';
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
const card = document.createElement('section');
card.id = 'probe-card';
main.appendChild(card);

const glCanvas = document.createElement('canvas');
glCanvas.id = 'gl-canvas';
glCanvas.width = 320;
glCanvas.height = 160;
card.appendChild(glCanvas);

const textCanvas = document.createElement('canvas');
textCanvas.id = 'text-canvas';
textCanvas.width = 240;
textCanvas.height = 80;
card.appendChild(textCanvas);

const status = document.createElement('p');
status.id = 'probe-status';
card.appendChild(status);
document.getElementById('root').appendChild(main);

const webgl = glCanvas.getContext('webgl');
const webgl2 = glCanvas.getContext('webgl2');

const ctx2d = textCanvas.getContext('2d');
ctx2d.font = 'caption';
const unresolvedMetrics = ctx2d.measureText('Axis Label');

status.textContent = `gl=${webgl === null} gl2=${webgl2 === null} unresolved=${Number.isNaN(unresolvedMetrics.width)}`;
"#,
    );

    let out = directory.path().join("canvas-webgl.json");
    let report_path = directory.path().join("canvas-webgl-report.json");
    let (response, stderr) = run_expand(
        directory.path(),
        &out,
        &[
            "--execute",
            "--execution-report",
            report_path.to_str().expect("report path"),
        ],
    );
    assert_eq!(response["status"], "ok", "{stderr}");
    assert_eq!(response["execution"]["status"], "executed", "{response}");

    let expanded_text = fs::read_to_string(&out).expect("expanded json");
    assert_eq!(
        expanded_text_by_id(
            &expanded_text,
            "src/routes/login.tsx#LoginCard",
            "probe-status"
        )
        .as_deref(),
        Some("gl=true gl2=true unresolved=true")
    );

    let expanded: Value = serde_json::from_str(&expanded_text).expect("expanded json value");
    let component = expanded["components"]
        .as_array()
        .and_then(|items| {
            items
                .iter()
                .find(|entry| entry["id"] == "src/routes/login.tsx#LoginCard")
        })
        .expect("LoginCard component");
    let model =
        dui_core::source_model::SourceModel::from_document(&expanded).expect("saved canvas");
    assert_eq!(
        model.undrawn_content(),
        [
            "Not supported here: HTMLCanvasElement.getContext('webgl')",
            "Not supported here: HTMLCanvasElement.getContext('webgl2')",
        ]
    );
    let gl_node = find_expanded_element(&component["root"], "gl-canvas").expect("gl canvas");
    assert_eq!(
        gl_node["props"]["data-dui-canvas-status"]["value"],
        "unrenderable"
    );
    assert_eq!(
        gl_node["props"]["data-dui-canvas-unsupported-contexts"]["value"],
        "webgl,webgl2"
    );
    assert_eq!(gl_node["props"]["data-dui-canvas-width"]["value"], "320");
    assert_eq!(gl_node["props"]["data-dui-canvas-height"]["value"], "160");

    let text_node = find_expanded_element(&component["root"], "text-canvas").expect("text canvas");
    assert_eq!(
        text_node["props"]["data-dui-measurement"]["value"],
        "unresolved"
    );
    assert_eq!(
        text_node["props"]["data-dui-measurement-reads"]["value"],
        "CanvasRenderingContext2D.measureText"
    );

    let report: Value =
        serde_json::from_slice(&fs::read(&report_path).expect("report")).expect("report json");
    let canvases = report["canvases"].as_array().expect("canvases");
    assert_eq!(canvases.len(), 2);
    assert_eq!(canvases[0]["contextType"], Value::Null);
    assert_eq!(
        canvases[0]["unsupportedContextRequests"],
        serde_json::json!(["webgl", "webgl2"])
    );
    assert_eq!(canvases[0]["laidOutSize"]["width"], 320.0);
    assert_eq!(canvases[0]["laidOutSize"]["height"], 160.0);

    assert_eq!(canvases[1]["contextType"], "2d");
    assert_eq!(canvases[1]["textMetrics"]["unresolved"], 1);
    assert_eq!(canvases[1]["textMetrics"]["deterministic"], 0);
    let reads = report["measurementReads"]["reads"]
        .as_array()
        .expect("measurement reads");
    assert!(
        reads.iter().any(|entry| {
            entry["api"] == "CanvasRenderingContext2D.measureText" && entry["status"] == "unknown"
        }),
        "expected unresolved measureText read in {reads:?}"
    );
}

#[test]
fn canvas_frame_snapshots_gradient_and_bitmap_inputs_at_paint_time() {
    let directory = tempfile::tempdir().expect("tempdir");
    write_fixture(
        directory.path(),
        r#"
const main = document.createElement('main');
main.setAttribute('data-dui-component', 'src/routes/login.tsx#LoginCard');
document.getElementById('root').appendChild(main);
function surface(id) {
  const canvas = document.createElement('canvas');
  canvas.id = id;
  main.appendChild(canvas);
  return canvas.getContext('2d');
}
const chart = surface('chart');
const g = chart.createLinearGradient(0, 0, 0, 20);
chart.fillStyle = g;
chart.save();
chart.fillStyle = 'blue';
chart.clearRect(0,0,300,150);
chart.restore();
g.addColorStop(0,'red');
chart.fillRect(0,0,10,20);
g.addColorStop(1,'green');
chart.translate(10,0);
const path = new Path2D();
path.rect(0,0,10,20);
chart.fill(path);
const src = new OffscreenCanvas(50,40);
const sprite = src.getContext('2d');
sprite.fillRect(1,1,1,1);
src.width = 40;
sprite.strokeStyle = g;
sprite.strokeRect(0,0,40,40);
Object.defineProperty(src,'width',{get(){throw Error('unexpected dimension read')},configurable:true});
chart.drawImage(src,1,2);
delete src.width;
sprite.reset();
sprite.fillRect(3,4,5,6);
chart.drawImage(src,1,2,3,4);
const another = document.createElement('canvas');
another.getContext('2d').fillRect(1,1,2,2);
chart.drawImage(another,0,0,2,2,4,4,2,2);
another.setAttribute('width','300');
surface('resized').drawImage(another,0,0);
surface('nested').drawImage(chart.canvas,0,0);
const repeated = surface('repeated');
for (let i = 0; i < 9; i++) repeated.drawImage(src,0,0);
src.transferToImageBitmap();
surface('transferred').drawImage(src,0,0);
const invalid = surface('invalid');
for (let i = 0; i < 31; i++) g.addColorStop(0,'green');
invalid.fillStyle = g;
invalid.fillRect(1,2,3,4);
"#,
    );
    let out = directory.path().join("paint.json");
    let (response, stderr) = run_expand(directory.path(), &out, &["--execute"]);
    assert_eq!(
        response["execution"]["status"], "executed",
        "{stderr} {response}"
    );
    let model: Value = serde_json::from_slice(&fs::read(&out).expect("read")).expect("model");
    let root = &model["components"]
        .as_array()
        .expect("components")
        .iter()
        .find(|item| item["id"] == "src/routes/login.tsx#LoginCard")
        .expect("component")["root"];
    let props = |id: &str| &find_expanded_element(root, id).expect("canvas")["props"];
    let chart = &props("chart")["data-dui-canvas-frame"]["value"];
    assert_eq!(chart["version"], 2.0);
    let commands = chart["commands"].as_array().expect("commands");
    assert_eq!(
        commands[3],
        serde_json::json!([
            "gradient",
            "fillStyle",
            "linear",
            [0.0, 0.0, 0.0, 20.0],
            [[0.0, "red"]]
        ])
    );
    assert_eq!(
        commands[6][4],
        serde_json::json!([[0.0, "red"], [1.0, "green"]])
    );
    let images: Vec<_> = commands.iter().filter(|c| c[0] == "drawImage").collect();
    assert_eq!(images.len(), 3);
    assert_eq!(images[0][1]["width"], 40.0);
    assert_eq!(images[0][1]["commands"][0][1], "strokeStyle");
    assert_eq!(images[0][1]["commands"][0][4], commands[6][4]);
    assert_eq!(
        images[1][1]["commands"],
        serde_json::json!([["fillRect", 3.0, 4.0, 5.0, 6.0]])
    );
    assert_eq!(images[2][1]["commands"][0][0], "fillRect");
    for id in ["resized", "nested", "repeated", "transferred", "invalid"] {
        assert_eq!(
            props(id)["data-dui-canvas-status"]["value"],
            "unrenderable",
            "{id}"
        );
        assert!(props(id).get("data-dui-canvas-frame").is_none());
    }
}
