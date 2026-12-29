//! Exercise the shipped visit inspector using real GPUI key events and paint.
use super::{headless_app, open_view, render_frame, replay_frame};
use dui_core::state_machine::viewer::{ReplayArchive, SourceProof};
use dui_render_gpui::viewer::{Archive, Viewer};
use gpui_kit::{AppContext as _, test::TestWindowExt as _};
use serde_json::{Value, json};
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

#[test]
#[ignore = "requires a native renderer and the two local replay archives from the state machine example"]
fn navigate_verified_visits() -> Result<(), String> {
    let root =
        PathBuf::from(std::env::var_os("DUI_REPLAY_VIEWS").ok_or("missing DUI_REPLAY_VIEWS")?);
    let output = PathBuf::from(
        std::env::var_os("DUI_REPLAY_PICTURES").ok_or("missing DUI_REPLAY_PICTURES")?,
    );
    for (width, height) in [(390, 844), (1440, 920)] {
        let size = format!("{width}x{height}");
        let graph = fs::read(root.join(&size).join("graph.json")).map_err(|e| e.to_string())?;
        let saved =
            ReplayArchive::open(serde_json::from_slice(&graph).map_err(|e| e.to_string())?)?;
        assert_eq!(saved.viewport, [width, height]);
        let SourceProof::Verified { location, .. } = &saved.source else {
            return Err("fixture source is not verified".into());
        };
        let address = format!("{}:{}:{}", location.file, location.line, location.column);
        let entry = Archive::open_scoped(&root.join(&size))?;
        let dir = output.join(&size);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        assert_eq!(entry.0.cards.len(), 3);
        assert_eq!(entry.0.edges, [(0, 1), (1, 2)]);
        let mut app = headless_app();
        let (handle, view) = open_view(&mut app, (width, height), move |window, cx| {
            cx.new(|cx| Viewer::new(Ok(entry), |_| {}, window, cx))
        })?;
        let mut states = Vec::new();
        let mut frames = Vec::new();
        let mut pictures = Vec::new();
        let start = Instant::now();
        let press = [
            ("", 1, false),
            ("right", 2, false),
            ("left", 1, false),
            ("tab", 1, false),
            ("enter", 0, false),
            ("tab", 0, false),
            ("enter", 1, false),
            ("tab", 1, false),
            ("tab", 1, false),
            ("enter", 1, true),
            ("enter", 1, false),
        ];
        for (i, (key, visit, open)) in press.into_iter().enumerate() {
            app.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                if !key.is_empty() {
                    window.press(key, cx);
                }
            })
            .map_err(|e| e.to_string())?;
            let now = Instant::now();
            let state = loop {
                app.run_until_parked();
                render_frame(&mut app, handle)?;
                let state = app
                    .read_entity(&view, |v, _| v.replay_selection())
                    .ok_or("missing visit")?;
                if state["waiting"] == false
                    && state["visit"]["id"]["visit"] == visit
                    && state["sourceOpen"] == open
                {
                    break state;
                }
                if now.elapsed() > Duration::from_secs(5) {
                    return Err(format!(
                        "step {i} ({key}): expected visit {visit} and source {open}, observed {} {}",
                        state["visit"]["id"], state["sourceOpen"]
                    ));
                }
            };
            assert!(state["error"].is_null());
            assert_eq!(state["revision"], saved.graph.revision);
            assert_eq!(state["source"], address);
            assert_eq!(state["visit"], json!(saved.graph.configurations[visit]));
            assert_eq!(state["deliveries"], json!(saved.deliveries()[visit]));
            assert_eq!(state["deliveries"]["timeMs"], [0, 30, 48][visit]);
            assert_eq!(state["visit"]["id"]["replay"], "r0");
            assert!(
                state["visit"]["availableActions"]
                    .as_array()
                    .is_some_and(|a| a
                        .contains(&json!(["click start", "click listen", "click done"][visit])))
            );
            let before = frames.len();
            while before == frames.len()
                || now.elapsed() < Duration::from_millis(if open { 1100 } else { 465 })
            {
                let file = format!("frame-{:04}.png", frames.len());
                let path = dir.join(&file);
                let shot = replay_frame(&mut app, handle, &view, &path)?
                    .ok_or("visit became pending after selection")?;
                assert_eq!(shot["selection"], state, "selection changed during capture");
                if before == frames.len() {
                    pictures.push(fs::read(&path).map_err(|e| e.to_string())?);
                    states.push(json!({"key":key,"selection":state,"elements":shot["elements"],"index":before}));
                }
                frames.push(json!({"ms":start.elapsed().as_millis(),"file":file,"visit":visit}));
            }
        }
        for i in [1, 4, 9] {
            assert!(
                pictures[0] != pictures[i],
                "step {i} did not change the picture at {size}"
            );
        }
        let log: Value = json!({"states":states,"frames":frames});
        fs::write(dir.join("observations.json"), log.to_string()).map_err(|e| e.to_string())?;
    }
    Ok(())
}
