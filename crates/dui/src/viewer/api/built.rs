//! `/api/live` for a run without a running server: its pictures come from the build output and
//! stay as they are; the viewer hears when the sources are newer.

use crate::viewer::{
    hot_reload::newer_than_pictures,
    http::{Request, Response},
    json_file::read_optional_json,
    run_list::{find_run, sha256_hex},
    sessions::resolve_project_path,
    state::{SharedState, lock},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs, thread,
    time::{Duration, Instant, UNIX_EPOCH},
};

const LONG_POLL: Duration = Duration::from_secs(8);
const LOOK: Duration = Duration::from_secs(1);

/// Answers as soon as it is something else than what the viewer has heard, or `is_over`.
pub(super) fn answer(
    request: &Request,
    state: &SharedState,
    is_over: impl Fn() -> bool,
) -> Result<Response, Response> {
    let run = request.given("run");
    let (_, archive) =
        find_run(&mut *lock(state)?, run).ok_or_else(|| Response::error(404, "run-not-found"))?;
    let meta = read_optional_json(&archive.join("snapshot.json"));
    let project = resolve_project_path(meta.as_ref())
        .ok_or_else(|| Response::error(404, "project-unavailable"))?;
    let model = archive.join("source-model.json");
    let pictured = meta
        .as_ref()
        .and_then(|meta| meta["timestampMs"].as_u64())
        .map(|time| u128::from(time) * 1_000_000)
        .or_else(|| {
            let written = fs::metadata(&model).ok()?.modified().ok()?;
            Some(written.duration_since(UNIX_EPOCH).ok()?.as_nanos())
        })
        .ok_or_else(|| Response::error(404, "source-model-unavailable"))?;

    let since = request.query.get("since").and_then(|n| n.parse().ok());
    let deadline = Instant::now() + LONG_POLL;
    let reason = loop {
        let reason = newer_than_pictures(&project, pictured);
        if since != Some(revision(reason.as_deref()))
            || is_over()
            || Instant::now() + LOOK > deadline
        {
            break reason;
        }
        thread::sleep(LOOK);
    };
    let revision = revision(reason.as_deref());
    let screens = if since == Some(revision) {
        Vec::new()
    } else {
        let text =
            fs::read(&model).map_err(|_| Response::error(404, "source-model-unavailable"))?;
        conditions(&text, reason.as_deref())
            .ok_or_else(|| Response::error(500, "invalid-archived-source-model"))?
    };
    let body = json!({"status": "ok", "revision": revision, "screens": screens});
    Ok(Response::json(200, &body))
}

/// A number that differs for another reason.
fn revision(reason: Option<&str>) -> u64 {
    let hash = sha256_hex(reason.unwrap_or_default());
    u64::from_str_radix(&hash[..8], 16).unwrap_or_default()
}

/// What to say of each screen of a model. Which sources a screen is made of is not asked, so
/// each of them may be old.
fn conditions(model: &[u8], reason: Option<&str>) -> Option<Vec<Value>> {
    #[derive(Deserialize)]
    struct Model {
        screens: Vec<Screen>,
    }
    #[derive(Deserialize)]
    struct Screen {
        id: String,
    }
    let model: Model = serde_json::from_slice(model).ok()?;
    let condition = |screen: Screen| match reason {
        Some(reason) => json!({"screen": screen.id, "condition": "unbuilt", "reason": reason}),
        None => json!({"screen": screen.id, "condition": "current"}),
    };
    Some(model.screens.into_iter().map(condition).collect())
}

#[cfg(test)]
mod tests {
    use crate::viewer::{
        assets::ViewerAssets,
        run_list::{list_archives, sha256_hex},
        test_support::{get, state},
    };
    use serde_json::{Value, json};
    use std::{
        fs::{self, File},
        path::Path,
        time::{Duration, SystemTime},
    };

    fn write(path: &Path, text: &str, age: u64) {
        fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        fs::write(path, text).expect("file");
        let time = SystemTime::now() - Duration::from_secs(age);
        let file = File::options().write(true).open(path).expect("open");
        file.set_modified(time).expect("time");
    }

    #[test]
    fn a_run_without_a_server_says_that_a_source_is_newer_than_its_build() {
        let folder = tempfile::tempdir().expect("folder");
        let root = folder.path().canonicalize().expect("root");
        let (app, run) = (root.join("app"), root.join("run"));
        write(&app.join("package.json"), "{}", 90);
        write(&app.join("src/app.tsx"), "1", 90);
        write(&app.join("dist/app.js"), "1", 80);
        let made = SystemTime::now() - Duration::from_secs(70);
        let made = made.duration_since(SystemTime::UNIX_EPOCH).expect("time");
        let meta = json!({"worktree": app, "timestampMs": made.as_millis() as u64});
        write(&run.join("snapshot.json"), &meta.to_string(), 70);
        write(&run.join("graph.json"), "{}", 70);
        let model = r#"{"components": [], "screens": [{"id": "/"}, {"id": "/about"}]}"#;
        write(&run.join("source-model.json"), model, 70);

        let state = state(vec![run.clone()]);
        let assets = ViewerAssets::EmbeddedGpui;
        let key = sha256_hex(&run.to_string_lossy());
        let path = format!("/api/live?run={key}&screen=%2F&width=390&height=844");
        let ask = |path: &str| -> Value {
            let answer = get(&state, &assets, path);
            let (_, body) = answer.split_once("\r\n\r\n").expect("body");
            serde_json::from_str(body).unwrap_or_else(|_| panic!("{answer}"))
        };
        let first = ask(&path);
        assert_eq!(
            first["screens"],
            json!([{"screen": "/", "condition": "current"},
                {"screen": "/about", "condition": "current"}])
        );

        write(&app.join("src/app.tsx"), "2", 60);
        let second = ask(&format!("{path}&since={}", first["revision"]));
        let reason = "src/app.tsx was saved after the last build";
        assert_eq!(
            second["screens"][1],
            json!({"screen": "/about", "condition": "unbuilt", "reason": reason})
        );
    }

    #[test]
    fn only_a_run_that_this_can_answer_is_named_as_followed() {
        let folder = tempfile::tempdir().expect("folder");
        let root = folder.path().canonicalize().expect("root");
        let (app, run) = (root.join("app"), root.join("run"));
        write(&app.join("package.json"), "{}", 90);
        let meta = json!({"worktree": app, "timestampMs": 1});
        write(&run.join("snapshot.json"), &meta.to_string(), 70);
        write(&run.join("graph.json"), "{}", 70);
        let state = state(vec![run.clone()]);
        let listed = || {
            let entries = list_archives(&state.lock().expect("state"));
            entries[0].run["followsServer"] == true
        };
        // A run of captures alone has no model whose sources could be newer.
        assert!(!listed());
        write(&run.join("source-model.json"), r#"{"screens": []}"#, 70);
        assert!(listed());
    }
}
