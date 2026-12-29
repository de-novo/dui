//! Build a static export from the newest of three runs under an isolated home.
//! Keep the live CLI alive for the comparison and subsequent save checks.
use super::{Path, PathBuf, Result, Serving, Url, Value, fs, json, output};
use crate::{loopback, served_page::server_at};
use std::process::Command;

pub(super) struct Workspace {
    binary: PathBuf,
    fixture: PathBuf,
    home: PathBuf,
    pub(super) url: Url,
    _process: Serving,
}

fn cli(binary: &Path, home: &Path) -> Command {
    let mut cmd = Command::new(binary);
    // Keep even the CLI's own staging and lock files under the test guard.
    cmd.env("HOME", home).env("TMPDIR", home).arg("--offline");
    cmd
}

fn map(binary: &Path, home: &Path, fixture: &Path) -> Result<PathBuf> {
    let response = output(
        cli(binary, home)
            .arg("map")
            .arg(fixture)
            .args(["--entry", "App.tsx"]),
    )?;
    let value: Value = serde_json::from_str(&response)?;
    let location = Path::new(
        value["output"]
            .as_str()
            .ok_or("dui map returned no output")?,
    )
    .canonicalize()?;
    if !location.starts_with(home) || !location.join("graph.json").is_file() {
        return Err("expected a saved Workspace run inside the temporary HOME".into());
    }
    Ok(location)
}

fn check_runs(body: &[u8]) -> Result<Vec<String>> {
    let runs: Vec<Value> = serde_json::from_slice(body)?;
    if runs.len() < 3 || runs[0]["writableComments"] != true {
        return Err("expected at least three runs with a writable latest run".into());
    }
    let mut keys = Vec::with_capacity(runs.len());
    for run in &runs {
        let key = run["key"]
            .as_str()
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("invalid saved-run key")?;
        if keys.iter().any(|k| k == key) {
            return Err("duplicate saved-run key".into());
        }
        keys.push(key.to_owned());
    }
    Ok(keys)
}

impl Workspace {
    pub(super) fn start(
        binary: PathBuf,
        dist: &Path,
        fixture: PathBuf,
        home: PathBuf,
        overlay: &Path,
    ) -> Result<Self> {
        fs::create_dir(&home)?;
        let home = home.canonicalize()?;
        for _ in 0..2 {
            map(&binary, &home, &fixture)?;
        }
        let latest = map(&binary, &home, &fixture)?;
        let seed = json!({
            "run":latest, "author":"reviewer", "body":"Static export check",
            "target":{"kind":"screen", "path":"/orders"}
        });
        output(
            cli(&binary, &home)
                .args(["comment", "add"])
                .arg(seed.to_string()),
        )?;
        let (process, url) =
            Serving::spawn(cli(&binary, &home).env("DUI_GPUI_WEB_DIR", dist).args([
                "open",
                "--no-browser",
                "--port",
                "0",
                "--viewer",
                "gpui",
            ]))?;
        let this = Self {
            binary,
            home,
            fixture,
            url,
            _process: process,
        };
        this.export(&latest, overlay)?;
        Ok(this)
    }

    fn read(&self, path: &str) -> Result<Vec<u8>> {
        let server = server_at(&self.url).ok_or("missing live loopback host")?;
        let reply = loopback::get(server, path, "fetch")?;
        if reply.path != path {
            return Err(format!("unexpected redirect from {path}").into());
        }
        serde_json::from_slice::<Value>(&reply.body)?;
        Ok(reply.body)
    }

    pub(super) fn keys(&self) -> Result<Vec<String>> {
        check_runs(&self.read("/archive/runs.json")?)
    }

    pub(super) fn save(&self) -> Result<()> {
        map(&self.binary, &self.home, &self.fixture)?;
        Ok(())
    }

    fn export(&self, latest: &Path, overlay: &Path) -> Result<()> {
        let keys = self.keys()?;
        let (after, before) = (&keys[0], &keys[1]);
        let target = overlay.join("archive/workspace");
        fs::create_dir_all(&target)?;
        for file in fs::read_dir(latest)? {
            let file = file?;
            if file.file_type()?.is_file()
                && file.path().extension().is_some_and(|ext| ext == "json")
            {
                fs::copy(file.path(), target.join(file.file_name()))?;
            }
        }
        for (file, path) in [
            ("comments.json", format!("/api/comments?run={after}")),
            (
                "diff.json",
                format!("/api/diff?before={before}&after={after}&pixels=0"),
            ),
        ] {
            fs::write(target.join(file), self.read(&path)?)?;
        }
        let manifest = json!([{
            "key":"workspace","project":"Workspace","archive":"workspace/graph.json",
            "diff":"workspace/diff.json","comments":"workspace/comments.json","liveAvailable":false
        }]);
        fs::write(
            overlay.join("archive/runs.json"),
            serde_json::to_vec(&manifest)?,
        )?;
        fs::create_dir(overlay.join("gates"))?;
        let city =
            json!({"projects":[{"key":"city-guide","name":"City Guide · 40","builtin":"demo"}]});
        fs::write(overlay.join("gates/city.json"), serde_json::to_vec(&city)?)?;
        Ok(())
    }
}

#[test]
fn only_compare_distinct_run_keys_in_server_order() -> Result<()> {
    let (a, b, c) = ("a".repeat(64), "b".repeat(64), "c".repeat(64));
    let mut runs = json!([{"key":b,"writableComments":true},{"key":c},{"key":a}]);
    assert_eq!(check_runs(&serde_json::to_vec(&runs)?)?, [b, c, a]);
    runs[1]["key"] = runs[0]["key"].clone();
    assert!(check_runs(&serde_json::to_vec(&runs)?).is_err());
    runs[1]["key"] = json!("bad&after");
    assert!(check_runs(&serde_json::to_vec(&runs)?).is_err());
    runs[0]["writableComments"] = json!(false);
    assert!(check_runs(&serde_json::to_vec(&runs)?).is_err());
    assert!(check_runs(b"[]").is_err());
    Ok(())
}
