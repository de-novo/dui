//! Run against the shipped CLI and a verified replay archive.
use super::super::{
    Browser, Engine, Path, Reference, Result, STANDARD, Value, executable, fs, json,
};
use super::state;
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

pub(super) fn bounds(page: &mut Reference<'_>, [width, height]: [u32; 2]) -> Result<Value> {
    let screen = page.call("Page.getLayoutMetrics", json!({}))?;
    let size = &screen["cssContentSize"];
    if size["width"].as_f64().is_none_or(|w| w > width.into()) {
        return Err(format!("horizontal overflow: {size}").into());
    }
    let mut boxes = json!({});
    for name in ["#theme", "#viewport", "canvas"] {
        let id = page.node(name)?;
        let geometry = page.call("DOM.getBoxModel", json!({"nodeId":id}))?;
        let vertices = geometry["model"]["border"]
            .as_array()
            .ok_or("missing viewer geometry")?;
        if vertices.len() != 8
            || vertices.iter().enumerate().any(|(i, p)| {
                p.as_f64().is_none_or(|s| {
                    s < 0. || s > f64::from(if i % 2 == 0 { width } else { height })
                })
            })
        {
            return Err(format!("clipped {name}: {vertices:?}").into());
        }
        boxes[name] = json!(vertices);
    }
    let doc = page.call("DOM.getDocument", json!({"depth":0}))?;
    let dom = page.call(
        "DOM.querySelectorAll",
        json!({"nodeId":doc["root"]["nodeId"],"selector":"img"}),
    )?;
    if !dom["nodeIds"].as_array().is_some_and(Vec::is_empty) {
        return Err("inspect viewer images".into());
    }
    Ok(json!({"size":size,"bounds":boxes,"images":0}))
}

pub(super) fn shot(
    page: &mut Reference<'_>,
    dir: &Path,
    start: Instant,
    frames: &mut Vec<Value>,
) -> Result<()> {
    let began = Instant::now();
    let picture = page.call(
        "Page.captureScreenshot",
        json!({"format":"png","fromSurface":true}),
    )?;
    let name = format!("frame-{:04}.png", frames.len());
    fs::write(
        dir.join(&name),
        STANDARD.decode(picture["data"].as_str().ok_or("no frame")?)?,
    )?;
    frames.push(json!({"name":name,"ms":start.elapsed().as_millis()}));
    thread::sleep(Duration::from_millis(150).saturating_sub(began.elapsed()));
    Ok(())
}

fn await_visit(
    page: &mut Reference<'_>,
    visit: usize,
    open: bool,
    size: [u32; 2],
) -> Result<Value> {
    let end = Instant::now() + Duration::from_secs(20);
    loop {
        thread::sleep(Duration::from_millis(85));
        let s = state(page)?.unwrap_or(Value::Null);
        let current = &s["replay"];
        if current["selection"]["id"]["visit"] == visit
            && current["sourceOpen"] == open
            && s["selection"]["waiting"] == false
            && s["inexact"] == 0
            && s["painted"].as_u64().is_some_and(|n| n > 0)
        {
            assert_eq!(current["selection"]["id"]["replay"], "r0");
            assert_eq!(current["transitions"], 2);
            assert_eq!(current["source"]["status"], "verified");
            assert!(s["selection"]["error"].is_null());
            assert_eq!(s["viewport"][0].as_f64(), Some(f64::from(size[0])));
            assert_eq!(s["viewport"][1].as_f64(), Some(f64::from(size[1])));
            return Ok(s);
        }
        if Instant::now() > end || s["error"].as_str().is_some_and(|e| !e.is_empty()) {
            return Err(format!("waiting for visit {visit} and source {open}, ready={} error={} selection={} current={} painted={} reports={}",s["ready"],s["error"],s["selection"],current,s["painted"],s["inexact"]).into());
        }
    }
}

#[test]
#[ignore = "requires a built local viewer, a CLI and two replay views"]
fn visit_tour() -> Result<()> {
    let binary = PathBuf::from(std::env::var("DUI_BIN")?);
    let root = PathBuf::from(std::env::var("DUI_REPLAY_WEB_PICTURES")?);
    let examples = PathBuf::from(std::env::var("DUI_REPLAY_VIEWS")?);
    for size in [[390, 844], [1440, 920]] {
        let [w, h] = size;
        let sample = format!("{w}x{h}");
        let dir = root.join(&sample);
        fs::create_dir(&dir)?;
        let doc: Value =
            serde_json::from_slice(&fs::read(examples.join(&sample).join("graph.json"))?)?;
        let saved = dui_core::state_machine::viewer::ReplayArchive::open(doc)?;
        assert_eq!(saved.viewport, size);
        assert_eq!(saved.initial.visit, 1);
        let home = tempfile::tempdir()?;
        let (_process, origin) =
            super::Serving::start(&binary, home.path(), &examples.join(&sample), None)?;
        println!("Open {sample} at {origin}");
        let (url, _) = super::archive(&origin, &sample)?;
        let profile = tempfile::tempdir()?;
        let mut browser =
            Browser::viewer(&executable(), profile.path(), origin.port().ok_or("port")?)?;
        let mut page = Reference::attach(&mut browser, w, h)?;
        page.call(
            "Emulation.setFocusEmulationEnabled",
            json!({"enabled":true}),
        )?;
        page.call("Page.setWebLifecycleState", json!({"state":"active"}))?;
        page.call("Page.navigate", json!({"url":url.as_str()}))?;
        page.call("Page.bringToFront", json!({}))?;
        let mut frames = vec![];
        let mut states = vec![];
        let mut start = Instant::now();
        for (step, (key, code, visit, open)) in [
            ("", 0, 1, false),
            ("ArrowRight", 39, 2, false),
            ("ArrowLeft", 37, 1, false),
            ("Tab", 9, 1, false),
            ("Enter", 13, 0, false),
            ("Tab", 9, 0, false),
            ("Enter", 13, 1, false),
            ("Tab", 9, 1, false),
            ("Tab", 9, 1, false),
            ("Enter", 13, 1, true),
            ("Enter", 13, 1, false),
        ]
        .into_iter()
        .enumerate()
        {
            if !key.is_empty() {
                page.key(key, key, code, "", 0)?;
            }
            let report = await_visit(&mut page, visit, open, size)?;
            let chrome = bounds(&mut page, size)?;
            let shown = &report["replay"];
            assert_eq!(shown["revision"], saved.graph.revision);
            assert_eq!(shown["selection"], json!(saved.graph.configurations[visit]));
            assert_eq!(shown["deliveries"], json!(saved.deliveries()[visit]));
            assert_eq!(shown["deliveries"]["timeMs"], [0, 30, 48][visit]);
            assert_eq!(shown["source"], json!(saved.source));
            assert_eq!(shown["transitions"], saved.graph.transitions.len());
            if step == 0 {
                start = Instant::now();
            }
            println!("{sample} {step} {key} {visit} {open}");
            let now = Instant::now();
            let index = frames.len();
            while frames.len() == index
                || now.elapsed() < Duration::from_millis(if step == 9 { 1100 } else { 465 })
            {
                shot(&mut page, &dir, start, &mut frames)?;
            }
            fs::copy(
                dir.join(format!("frame-{index:04}.png")),
                dir.join(format!("step-{step}.png")),
            )?;
            states.push(json!({"key":key,"report":report,"chrome":chrome,"index":index}));
        }
        fs::write(
            dir.join("measurements.json"),
            serde_json::to_vec(&json!({"states":states,"frames":frames}))?,
        )?;
        for step in [1, 4, 9] {
            assert!(
                fs::read(dir.join("step-0.png"))?
                    != fs::read(dir.join(format!("step-{step}.png")))?,
                "step {step} did not change the picture at {sample}"
            );
        }
    }
    Ok(())
}
