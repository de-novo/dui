//! Record the GPUI Web map while the app and the CLI keep running. Only
//! the opt-in check opens a browser. Reports come from the real painted map.
mod asks;
mod dashboard;
mod saves;

use super::{
    super::{Browser, Path, Reference, Result, Value, executable, fs, json},
    archive, state,
    visits::{bounds, shot},
};
use dashboard::Dashboard;
use std::{
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(10);
const ORIGINAL: &str = "reading";
const RENAMED: &str = "library";

fn places(state: &Value) -> &[Value] {
    state["mapPlaces"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}
fn card<'a>(state: &'a Value, route: &str) -> Option<&'a Value> {
    let label = format!("/{route}");
    places(state).iter().find(|item| item["route"] == label)
}
fn matches_viewport(report: &Value, row: &Value) -> bool {
    let Some(id) = row["screen"].as_str() else {
        return false;
    };
    let same = |v: &Value| {
        (0..2).all(|i| {
            report["viewport"][i]
                .as_f64()
                .is_some_and(|n| v[i].as_f64() == Some(n))
        })
    };
    same(&row["times"]["viewport"]) && same(&report["mapFrames"][id])
}

fn selected_title(report: &Value, expected: &str) -> bool {
    let Some(lines) = report["selectedLines"].as_str() else {
        return false;
    };
    let text = lines.split_whitespace().collect::<Vec<_>>().join(" ");
    text.contains(expected) && text.contains("Three notes saved")
}

fn links(state: &Value) -> Vec<[String; 2]> {
    let mut links: Vec<[String; 2]> = serde_json::from_value(state["mapLinks"].clone())
        .expect("source and destination of each displayed link");
    links.sort();
    assert_eq!(state["edges"].as_u64(), Some(links.len() as u64));
    links
}

fn check_link(before: &Value, current: &Value, route: &str) {
    let screen = |name| {
        card(current, name).expect("route on map")["screen"]
            .as_str()
            .expect("screen id")
            .to_owned()
    };
    let mut expected = links(before);
    expected.push([screen(route), screen("")]);
    expected.sort();
    assert_eq!(links(current), expected);
}

fn painted(state: &Value, route: &str) -> Option<u64> {
    let screen = &card(state, route)?["screen"];
    let row = state["live"]
        .as_array()?
        .iter()
        .find(|row| row["screen"] == *screen)?;
    if row["condition"] == "current"
        && row["painted"] == row["number"]
        && matches_viewport(state, row)
    {
        return row["number"].as_u64();
    }
    None
}

fn stable(before: &Value, after: &Value) {
    for key in ["zoom", "pan", "selected"] {
        assert_eq!(before[key], after[key], "changed {key}");
    }
    for original in places(before) {
        if original["route"] == format!("/{ORIGINAL}") || original["route"] == format!("/{RENAMED}")
        {
            continue;
        }
        let found = places(after)
            .iter()
            .find(|item| item["screen"] == original["screen"]);
        assert_eq!(found, Some(original), "an unrelated screen moved");
    }
}

struct Film {
    root: PathBuf,
    size: [u32; 2],
    key: String,
    start: Instant,
    frames: Vec<Value>,
    observations: Vec<Value>,
}
impl Film {
    fn await_frame(
        &mut self,
        page: &mut Reference<'_>,
        step: &str,
        saved: Instant,
        accept: impl Fn(&Value) -> bool,
    ) -> Result<Value> {
        let limit = if step == "start" {
            Duration::from_secs(180)
        } else {
            LIMIT
        };
        let mut switched = false;
        let mut completed = None;
        let mut seen = false;
        loop {
            let report = state(page)?.unwrap_or_default();
            let elapsed = saved.elapsed();
            if elapsed > limit {
                fs::write(
                    self.root.join(format!("{step}-timeout.json")),
                    serde_json::to_vec_pretty(&report)?,
                )?;
                shot(page, &self.root, self.start, &mut self.frames)?;
                return Err(format!(
                    "{step} missed {limit:?} at {:?} with {} screens and {} painted",
                    self.size,
                    places(&report).len(),
                    report["painted"]
                )
                .into());
            }
            if report["ready"] != true {
                thread::sleep(Duration::from_millis(60));
                continue;
            }
            if report["activeProject"] != self.key || !report["mapPlaces"].is_array() {
                return Err("expected the running server in the active viewer manifest".into());
            }
            let [w, h] = self.size;
            if report["viewport"][0].as_f64() != Some(w.into())
                || report["viewport"][1].as_f64() != Some(h.into())
            {
                if !switched {
                    println!(
                        "switching the live viewport from {} to {w}x{h}",
                        report["viewport"]
                    );
                    page.click("#viewport", 0)?;
                    switched = true;
                }
                thread::sleep(Duration::from_millis(90));
                continue;
            }
            if !seen && matches!(step, "new" | "renamed") {
                let name = if step == "new" { ORIGINAL } else { RENAMED };
                if card(&report, name).is_some() {
                    println!("{step} card at {w}x{h} in {} ms", elapsed.as_millis());
                    seen = true;
                }
            }
            let ready = accept(&report);
            if step == "start" && !ready {
                let drawn = report["live"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|r| r["number"].is_u64())
                    .count();
                if completed != Some(drawn) {
                    fs::write(self.root.join("loading.json"), serde_json::to_vec(&report)?)?;
                    completed = Some(drawn);
                }
                thread::sleep(Duration::from_millis(140));
                continue;
            }
            if step == "start" {
                self.start = Instant::now();
            }
            shot(page, &self.root, self.start, &mut self.frames)?;
            if !ready {
                continue;
            }
            let index = self.frames.len() - 1;
            let chrome = bounds(page, self.size)?;
            fs::copy(
                self.root.join(format!("frame-{index:04}.png")),
                self.root.join(format!("{step}.png")),
            )?;
            println!(
                "{step} at {w}x{h} in {} ms, {} visible, {} painted",
                elapsed.as_millis(),
                places(&report).len(),
                report["painted"]
            );
            self.observations.push(json!({"step":step,"ms":elapsed.as_millis(),"report":report,"chrome":chrome,"index":index}));
            fs::write(
                self.root.join("measurements.json"),
                serde_json::to_vec(&json!({"steps":self.observations,"frames":self.frames}))?,
            )?;
            return Ok(report);
        }
    }
}

fn check(page: &mut Reference<'_>, film: &mut Film, app: &Dashboard, loading: bool) -> Result<()> {
    let before = film.await_frame(page, "start", Instant::now(), |s| {
        places(s).len() == 29
            && s["painted"].as_u64().is_some_and(|n| n > 0)
            && s["live"].as_array().is_some_and(|rows| {
                let current = |r: &&Value| {
                    r["condition"] == "current"
                        && r["number"].is_u64()
                        && r["painted"] == r["number"]
                        && matches_viewport(s, r)
                };
                let drawn = rows.iter().filter(current).count();
                rows.len() == 29
                    && if loading {
                        drawn > 0 && drawn < rows.len()
                    } else {
                        drawn == rows.len()
                    }
            })
    })?;
    let save = Instant::now();
    app.route(ORIGINAL, "Reading list")?;
    let added = film.await_frame(page, "new", save, |s| painted(s, ORIGINAL).is_some())?;
    assert_eq!(places(&added).len(), 30);
    assert_eq!(
        added["edges"].as_u64(),
        before["edges"].as_u64().map(|n| n + 1)
    );
    check_link(&before, &added, ORIGINAL);
    stable(&before, &added);

    let save = Instant::now();
    let first = app.path(ORIGINAL);
    fs::rename(&first, app.path(RENAMED))?;
    let renamed = film.await_frame(page, "renamed", save, |s| {
        card(s, ORIGINAL).is_none() && painted(s, RENAMED).is_some()
    })?;
    assert_eq!(renamed["edges"], added["edges"]);
    check_link(&before, &renamed, RENAMED);
    stable(&before, &renamed);
    let found = card(&renamed, RENAMED).ok_or("missing renamed card")?;
    assert_eq!(
        found["place"],
        card(&added, ORIGINAL).ok_or("missing added card")?["place"]
    );
    let rect = &found["bounds"];
    let at = |i: usize| rect[i].as_f64().expect("rectangle value");
    page.press(at(0) + at(2) / 2., at(1) + at(3) / 2., 0)?;
    let selected = film.await_frame(page, "selected", Instant::now(), |s| {
        s["selection"]["route"] == found["route"]
            && s["selection"]["error"].is_null()
            && selected_title(s, "Reading list")
            && painted(s, RENAMED).is_some()
    })?;
    let previous = painted(&selected, RENAMED).ok_or("missing selected picture")?;
    let save = Instant::now();
    app.route(RENAMED, "Saved list")?;
    let edited = film.await_frame(page, "edited", save, |s| {
        s["selection"]["route"] == found["route"]
            && selected_title(s, "Saved list")
            && !selected_title(s, "Reading list")
            && painted(s, RENAMED).is_some_and(|n| n > previous)
    })?;
    assert_eq!(card(&selected, RENAMED), card(&edited, RENAMED));
    check_link(&before, &edited, RENAMED);
    stable(&selected, &edited);
    let save = Instant::now();
    fs::remove_file(app.path(RENAMED))?;
    let removed = film.await_frame(page, "removed", save, |s| {
        s["selection"]["error"] == "This screen was removed from the app"
            && card(s, RENAMED).is_some_and(|p| p["removed"] == true)
    })?;
    assert_eq!(
        selected["selection"]["route"],
        removed["selection"]["route"]
    );
    assert_eq!(removed["edges"], before["edges"]);
    assert_eq!(links(&removed), links(&before));
    stable(&selected, &removed);
    page.key("Escape", "Escape", 27, "", 0)?;
    let end = film.await_frame(page, "closed", Instant::now(), |s| {
        s["selected"].is_null() && card(s, RENAMED).is_none() && places(s).len() == 29
    })?;
    assert_eq!(links(&end), links(&before));
    stable(&before, &end);
    Ok(())
}

#[test]
#[ignore = "requires the installed dashboard, the CLI, a GPUI Web build and a local Chromium"]
fn route_map_desktop() -> Result<()> {
    record(false, &[[1440, 920]])
}

#[test]
#[ignore = "requires the installed dashboard, the CLI, a GPUI Web build and a local Chromium"]
fn route_map_mobile() -> Result<()> {
    record(false, &[[390, 844]])
}

#[test]
#[ignore = "requires the installed dashboard, the CLI, a GPUI Web build and a local Chromium"]
fn add_while_loading() -> Result<()> {
    record(true, &[[1440, 920], [390, 844]])
}

fn record(loading: bool, sizes: &[[u32; 2]]) -> Result<()> {
    let binary = PathBuf::from(std::env::var("DUI_BIN")?);
    let input = PathBuf::from(std::env::var("DUI_ROUTE_PROJECT")?);
    let out = PathBuf::from(std::env::var("DUI_ROUTE_PICTURES")?);
    for &[w, h] in sizes {
        let home = tempfile::tempdir()?;
        let app = Dashboard::start(home.path(), &binary, &input)?;
        let (_process, origin) = app.open(&binary, home.path())?;
        let name = app
            .run
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("run name")?;
        // The default manifest carries followsServer. A direct archive URL
        // deliberately opens a snapshot and would never receive live edits.
        let (_, key) = archive(&origin, name)?;
        let mut url = origin.clone();
        url.query_pairs_mut().append_pair("reports", "all");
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
        let root = out.join(format!("{w}x{h}"));
        fs::create_dir(&root)?;
        println!("Open {name} at {origin} {w}x{h}");
        let mut film = Film {
            root,
            size: [w, h],
            key,
            start: Instant::now(),
            frames: vec![],
            observations: vec![],
        };
        check(&mut page, &mut film, &app, loading)?;
    }
    Ok(())
}
