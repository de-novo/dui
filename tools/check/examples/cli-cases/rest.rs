//! A map that nobody touches must finish its cards and then stop drawing. This checks the first
//! fit without any input, because input can wake a stalled card.
use super::{
    Case, Duration, Instant, Path, Result, Value, array, fs, json,
    page::{Page, VIEWPORTS},
    path, read, string, viewer,
};

/// Stay below the viewer's memory limit even with the whole map in view.
const SCREENS: usize = 8;
/// At this fit, rounding the edges of a card used to make its whole picture look incomplete.
/// Exercise the fractional scale on the very first paint.
const SIZE: (u32, u32) = (VIEWPORTS[0].0, 900);
const QUIET: Duration = Duration::from_secs(3);
/// How long a map that failed is watched further, to tell a late one from one that never rests.
const AFTERWARDS: Duration = Duration::from_secs(20);
/// Runs before the viewer. Counts requested frames, even ones cancelled before delivery, and
/// drawing. Without a hardware GPU, the viewer can use WebGL2 instead of a WebGPU queue.
const COUNT: &str = r#"(() => {
  const counts = { frames: 0, submits: 0, draws: 0, maxWaiting: 0 };
  new MutationObserver(() => {
    const state = JSON.parse(document.documentElement.dataset.duiGpui ?? "{}");
    counts.maxWaiting = Math.max(counts.maxWaiting, state.waiting ?? 0);
  }).observe(document, { subtree: true, attributes: true, attributeFilter: ["data-dui-gpui"] });
  window.duiCounts = counts;
  const count = (owner, name, key) => {
    owner[name] = new Proxy(owner[name], {
      apply(call, self, args) { counts[key]++; return Reflect.apply(call, self, args); },
    });
  };
  count(window, "requestAnimationFrame", "frames");
  if (typeof GPUQueue !== "undefined") count(GPUQueue.prototype, "submit", "submits");
  for (const name of ["drawArrays", "drawElements", "drawArraysInstanced", "drawElementsInstanced"])
    count(WebGL2RenderingContext.prototype, name, "draws");
})()"#;
const READ: &str =
    r#"({...window.duiCounts, ...JSON.parse(document.documentElement?.dataset.duiGpui || "{}")})"#;

/// Executed screens with pictures, a drawing, many small boxes and turned text.
fn archive(c: &Case) -> Result<String> {
    for image in ["tea.svg", "rice.svg"] {
        let from = Path::new("examples/locale-products/public").join(image);
        fs::copy(from, c.site.join(image))?;
    }
    let name = |page: usize| match page {
        0 => "index.html".to_owned(),
        page => format!("order-{page}.html"),
    };
    let notes = "Leave the order at the reception desk. Please keep the tea away from sunlight and store the rice in a cool, dry place. ".repeat(12);
    for page in 0..SCREENS {
        let bars: String = (0..40)
            .map(|bar| {
                let height = (bar * 37 + page * 7) % 70 + 10;
                format!(r#"<span style="width:6px;height:{height}px;background:teal;transform:rotate(4deg)"></span>"#)
            })
            .collect();
        let html = format!(
            r#"<!doctype html><html lang="en"><head><title>Order {page}</title></head>
<body><nav><a href="/{next}">Next order</a></nav>
<main><h1>Order {page}</h1><img width="160" height="120" src="/{image}.svg" alt="Product">
<svg width="280" height="100" viewBox="0 0 280 100"><path d="M0 85 L70 45 L140 {point} L210 60 L280 10" fill="none" stroke="teal" stroke-width="5"/></svg>
<div style="display:flex;gap:2px;height:86px;align-items:end">{bars}</div>
<p style="transform:rotate(-1deg)">{notes}</p></main>
<script>document.querySelector("h1").textContent += " · packed";</script></body></html>"#,
            next = name((page + 1) % SCREENS),
            image = if page % 2 == 1 { "tea" } else { "rice" },
            point = 20 + page,
        );
        fs::write(c.site.join(name(page)), html)?;
    }
    let mapped = c.at("home", ENV, &["map", path(&c.site)], 0)?.json()?;
    let archive = string(&mapped["output"]).to_owned();
    let expanded = Path::new(&archive).join("expanded-model.json");
    let source = Path::new(&archive).join("source-model.json");
    let mut args = vec!["expand", "--all-screens", path(&source)];
    args.extend(["--width", "1440", "--height", "920"]);
    args.extend(["--out", path(&expanded), "--execute"]);
    let report = c.at("home", ENV, &args, 0)?.json()?;
    assert_eq!(report["execution"]["executed"], SCREENS, "{report}");
    assert_eq!(report["execution"]["staticFallback"], 0, "{report}");
    let model = read(&expanded)?;
    let components = array(&model["components"]);
    assert_eq!(components.len(), SCREENS);
    for component in components {
        let tree = component["root"].to_string();
        for part in ["· packed", r#""assetSrc""#, r#""tag":"path""#] {
            assert!(tree.contains(part), "{}: no {part}", component["id"]);
        }
    }
    // The viewer draws the waiting cards of a live model one at a time. It lays out the cards of
    // a plain archive at once.
    let live = json!({"model":model,"sharedStyles":{"declarations":[],"lists":[]}});
    fs::write(&expanded, live.to_string())?;
    Ok(archive)
}

const ENV: super::Env = &[("DUI_VIEWER", "gpui"), ("DUI_OFFLINE", "1")];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Zoom {
    Fit,
    Full,
}

/// Every card in view is painted exactly and none waits.
fn complete(state: &Value, zoom: Zoom) -> bool {
    let scale = state["zoom"].as_f64().unwrap_or(0.0);
    let in_view = state["inView"].as_array().map_or(0, Vec::len);
    let framed = match zoom {
        Zoom::Fit => scale > 0.0 && scale < 1.0 && in_view == SCREENS,
        Zoom::Full => (scale - 1.0).abs() < 0.0001 && in_view > 0,
    };
    // `visible` counts what the filter shows, even outside the window.
    state["ready"] == true
        && state["cards"] == SCREENS
        && state["visible"] == SCREENS
        && framed
        && state["waiting"] == 0
        && state["inexact"] == 0
        && state["painted"] == in_view
        && state["atMs"].is_number()
}

/// How many frames, submits and draws happened between two readings.
fn drawn(before: &Value, after: &Value) -> [i64; 3] {
    ["frames", "submits", "draws"]
        .map(|key| after[key].as_i64().unwrap_or(-1) - before[key].as_i64().unwrap_or(0))
}
/// Between these readings the map was complete and did not draw.
fn rested(before: &Value, after: &Value, zoom: Zoom) -> bool {
    complete(before, zoom)
        && complete(after, zoom)
        && after["atMs"] == before["atMs"]
        && drawn(before, after) == [0; 3]
}

/// What the map had left to do, noted each time that it changes.
#[derive(Default)]
struct Course(Vec<(Vec<Value>, f64, Value)>);

impl Course {
    fn note(&mut self, state: &Value, since: Instant) {
        let left = ["painted", "waiting", "inexact", "pendingCard"].map(|key| state[key].clone());
        if self.0.last().is_none_or(|(last, ..)| *last != left) {
            let seconds = since.elapsed().as_secs_f64();
            self.0.push((left.into(), seconds, state["frames"].clone()));
        }
    }
}

impl std::fmt::Display for Course {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (left, seconds, frames) in &self.0 {
            let [painted, waiting, inexact, card] = left.as_slice() else {
                continue;
            };
            write!(
                f,
                "\n  {seconds:.1} s, {frames} frames: painted {painted}, waiting {waiting}, inexact {inexact}, pending {card}"
            )?;
        }
        Ok(())
    }
}

fn at_rest(page: &mut Page, zoom: Zoom, started: Instant) -> Result<Value> {
    let since = Instant::now();
    let limit = (started + Duration::from_secs(58)).min(since + Duration::from_secs(22));
    let mut state = page.evaluate(READ)?;
    let mut course = Course::default();
    let mut end = "never in the time after it".to_owned();
    let mut last = String::new();
    while state["error"].as_str().is_none_or(str::is_empty) && Instant::now() < limit + AFTERWARDS {
        course.note(&state, since);
        if !complete(&state, zoom) {
            page.wait(Duration::from_millis(100))?;
            state = page.evaluate(READ)?;
            continue;
        }
        let complete_at = since.elapsed();
        let in_time = Instant::now() < limit;
        page.wait(QUIET)?;
        let before = std::mem::replace(&mut state, page.evaluate(READ)?);
        if rested(&before, &state, zoom) {
            let count = |key: &str| state[key].as_u64().unwrap_or(0);
            let counted = count("frames") > 0 && (count("submits") > 0 || count("draws") > 0);
            assert!(counted, "the counters saw no drawing");
            if in_time {
                return Ok(state);
            }
            end = format!("but {:.1} s after the start", complete_at.as_secs_f64());
            break;
        }
        last = format!(
            "frames, submits and draws in {QUIET:?}: {:?}",
            drawn(&before, &state)
        );
    }
    if state["error"]
        .as_str()
        .is_some_and(|error| !error.is_empty())
    {
        end = "the page reported an error".to_owned();
    }
    if let Some(state) = state.as_object_mut() {
        state.remove("projects");
    }
    Err(format!("{zoom:?} did not rest in time, {end}. {last}{course}\n{state}").into())
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let started = Instant::now();
    let archive = archive(c)?;
    let prepared = started.elapsed();
    ensure!(
        prepared < Duration::from_secs(35),
        "the map took {prepared:?}"
    );
    let mut command = c.command(ENV, &["open", "--no-open", &archive]);
    let (_server, url) = viewer::start(&mut command, Duration::from_secs(30))?;
    let mut page = Page::sized(SIZE, 1)?;
    // The controls of the browser can take part of the window. Set the size of the page, or the
    // 1:1 button is not where it is pressed below.
    page.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":SIZE.0,"height":SIZE.1,"deviceScaleFactor":1,"mobile":false}),
    )?;
    // Make the pictures span several frames even on a fast machine. Otherwise drawing every
    // replacement within one paint can hide the loop.
    page.call("Emulation.setCPUThrottlingRate", json!({"rate":4}))?;
    page.call(
        "Page.addScriptToEvaluateOnNewDocument",
        json!({"source":COUNT}),
    )?;
    page.navigate(&url)?;
    let fit = at_rest(&mut page, Zoom::Fit, started)?;
    assert_eq!([&fit["width"], &fit["height"]], [SIZE.0, SIZE.1]);
    // The 1:1 button sits above the percentage in the bottom left toolbar.
    for kind in ["mousePressed", "mouseReleased"] {
        page.call(
            "Input.dispatchMouseEvent",
            json!({"type":kind,"x":234,"y":SIZE.1 - 60,"button":"left","clickCount":1}),
        )?;
    }
    let full = at_rest(&mut page, Zoom::Full, started)?;
    let elapsed = started.elapsed();
    ensure!(
        elapsed < Duration::from_secs(60),
        "the check took {elapsed:?}"
    );
    let summary = |state: &Value| json!({"zoom":state["zoom"],"painted":state["painted"],"maxWaiting":state["maxWaiting"]});
    Ok(
        json!({"ok":true,"screens":SCREENS,"fit":summary(&fit),"full":summary(&full),"seconds":elapsed.as_secs()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(change: &[(&str, Value)]) -> Value {
        let mut state = json!({"ready":true,"cards":8,"visible":8,"zoom":0.4,"waiting":0,
            "inView":["a","b","c","d","e","f","g","h"],"painted":8,"inexact":0,"atMs":12.5,
            "frames":9,"submits":0,"draws":40});
        for (key, value) in change {
            state[*key] = value.clone();
        }
        state
    }

    #[test]
    fn a_failure_tells_each_change_once() {
        let mut course = Course::default();
        let since = Instant::now();
        course.note(&state(&[("inexact", json!(1))]), since);
        course.note(
            &state(&[("inexact", json!(1)), ("frames", json!(20))]),
            since,
        );
        course.note(&state(&[("frames", json!(30))]), since);
        let told = course.to_string();
        assert_eq!(told.lines().count(), 3, "{told}");
        assert!(told.contains("9 frames: painted 8, waiting 0, inexact 1, pending null"));
        assert!(told.contains("30 frames: painted 8, waiting 0, inexact 0"));
    }

    #[test]
    fn only_a_complete_map_that_stops_drawing_rests() {
        let good = state(&[]);
        assert!(rested(&good, &good, Zoom::Fit));
        assert!(!rested(&good, &good, Zoom::Full));
        let full = state(&[
            ("zoom", json!(1.0)),
            ("inView", json!(["a"])),
            ("painted", json!(1)),
        ]);
        assert!(rested(&full, &full, Zoom::Full));
        for (key, value) in [
            ("ready", json!(false)),
            ("cards", json!(7)),
            ("visible", json!(7)),
            ("zoom", json!(1.0)),
            ("waiting", json!(1)),
            ("inexact", json!(1)),
            ("painted", json!(7)),
            ("inView", json!(["a"])),
            ("atMs", Value::Null),
        ] {
            let bad = state(&[(key, value)]);
            assert!(!complete(&bad, Zoom::Fit), "{key}");
        }
        for (key, value) in [
            ("frames", json!(10)),
            ("submits", json!(1)),
            ("draws", json!(41)),
            ("atMs", json!(13.0)),
        ] {
            assert!(!rested(&good, &state(&[(key, value)]), Zoom::Fit), "{key}");
        }
    }
}
