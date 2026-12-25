//! Owns finding and starting the native desktop viewer.

use super::options::{Arguments, Failure};
use crate::{
    archive, gpui,
    ports::{Reply, failure},
    served_page, viewer,
};
use serde_json::{Value, json};
use std::{
    env,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use url::Url;

fn resolve_desktop_binary() -> Option<std::path::PathBuf> {
    if let Ok(explicit) = env::var("DUI_DESKTOP_BIN")
        && !explicit.trim().is_empty()
    {
        let path = std::path::PathBuf::from(explicit);
        if path.is_file() {
            return Some(path);
        }
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join(if cfg!(windows) {
            "dui-desktop.exe"
        } else {
            "dui-desktop"
        });
        if sibling.is_file() {
            return Some(sibling);
        }
    }
    None
}

/// `dui desktop --server ORIGIN`: which saved run the developer's running server is for. The
/// window takes every other argument.
#[derive(Default)]
struct Followed {
    server: Option<Url>,
    home: Option<PathBuf>,
    run: Option<String>,
    project: Option<String>,
}

impl Followed {
    /// What `tail` asks for, and what of it the window gets.
    fn parse(tail: &[OsString]) -> Result<(Self, Vec<OsString>), Failure> {
        let mut followed = Self::default();
        let mut window = Vec::new();
        let mut arguments = Arguments::new(tail);
        while let Some(argument) = arguments.next() {
            if argument == "--server" {
                let origin = served_page::local_origin(arguments.text("--server")?)
                    .map_err(|reason| failure(2, &format!("invalid --server: {reason}")))?;
                followed.server = Some(origin);
                continue;
            }
            window.push(argument.clone());
            let mut value = |option| {
                let value = arguments.value(option)?;
                window.push(value.clone());
                Ok::<_, Failure>(value.clone())
            };
            if argument == "--home" {
                followed.home = Some(value("--home")?.into());
            } else if argument == "--run" {
                followed.run = Some(value("--run")?.to_string_lossy().into_owned());
            } else if argument == "--project" {
                followed.project = Some(value("--project")?.to_string_lossy().into_owned());
            }
        }
        Ok((followed, window))
    }

    /// The newest saved run that the arguments name.
    fn run_dir(&self) -> Result<PathBuf, Failure> {
        let home = match &self.home {
            Some(home) => home.clone(),
            None => archive::home_dir()?,
        };
        viewer::saved_run_dirs(&home)
            .into_iter()
            .find(|dir| self.names(dir))
            .ok_or_else(|| {
                failure(
                    2,
                    "no saved run to follow the server with; run dui map in the project first",
                )
            })
    }

    fn names(&self, run_dir: &Path) -> bool {
        let run = |wanted: &str| run_id(run_dir).ends_with(wanted);
        let project = |wanted: &str| {
            let folder = run_dir.ancestors().nth(2).and_then(Path::file_name);
            let snapshot = fs::read(run_dir.join("snapshot.json")).unwrap_or_default();
            let snapshot: Value = serde_json::from_slice(&snapshot).unwrap_or_default();
            folder.is_some_and(|folder| folder == wanted) || snapshot["projectName"] == wanted
        };
        self.run.as_deref().is_none_or(run) && self.project.as_deref().is_none_or(project)
    }
}

/// A run is saved in a folder with its id as the name.
fn run_id(run_dir: &Path) -> String {
    let name = run_dir.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

pub(super) fn launch_desktop(tail: &[OsString]) -> Reply {
    let (followed, mut arguments) = Followed::parse(tail)?;
    if let Some(server) = &followed.server {
        let run_dir = followed.run_dir()?;
        let run = run_id(&run_dir);
        let live =
            viewer::follow_beside(run_dir, server.clone()).map_err(|reason| failure(3, &reason))?;
        // The last `--run` counts, and this is the whole id.
        arguments.extend(["--run".into(), run.into(), "--live".into(), live.into()]);
    }
    let mut cmd = if let Some(bin) = resolve_desktop_binary() {
        Command::new(bin)
    } else {
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .map(|repo| repo.join("apps/desktop/Cargo.toml"))
            .filter(|p| p.is_file())
            .ok_or_else(|| {
                failure(
                    3,
                    "dui-desktop binary not found next to dui and apps/desktop/Cargo.toml unavailable",
                )
            })?;
        let mut c = Command::new("cargo");
        if let Some(tc) = gpui::select_toolchain() {
            c.arg(format!("+{tc}"));
        }
        c.args(["run", "--quiet", "--manifest-path"])
            .arg(&manifest_dir)
            .arg("--");
        c
    };
    let output = cmd
        .args(arguments)
        // The window drops nothing when it closes. Its temporary files go with those of dui.
        .env("TMPDIR", tempfile::env::temp_dir())
        .output()
        .map_err(|e| failure(3, &e.to_string()))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(failure(3, stderr.trim()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if stdout.is_empty() {
        return Ok(json!({ "ok": true }));
    }
    serde_json::from_str(&stdout).map_err(|e| failure(3, &format!("invalid desktop output: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn followed(line: &str) -> (Followed, Vec<OsString>) {
        let arguments: Vec<OsString> = line.split_whitespace().map(Into::into).collect();
        Followed::parse(&arguments).expect("arguments")
    }

    #[test]
    fn the_window_gets_everything_but_the_server() {
        let (asked, window) = followed("--run r2 --server http://localhost:5173 --lang ko");
        assert_eq!(window, ["--run", "r2", "--lang", "ko"]);
        assert_eq!(asked.run.as_deref(), Some("r2"));
        assert_eq!(
            asked.server.map(String::from).as_deref(),
            Some("http://localhost:5173/")
        );
        let elsewhere = ["--server", "https://example.com"].map(OsString::from);
        assert_eq!(
            Followed::parse(&elsewhere).err().map(|error| error.0),
            Some(2)
        );
    }

    #[test]
    fn the_newest_run_that_the_arguments_name_is_followed() {
        let home = tempfile::tempdir().expect("home");
        for (project, run) in [("shop", "2-a"), ("shop", "3-b"), ("blog", "4-c")] {
            let dir = home.path().join(format!("projects/{project}/runs/{run}"));
            fs::create_dir_all(&dir).expect("run");
            fs::write(dir.join("graph.json"), "{}").expect("graph");
            let snapshot = json!({ "projectName": format!("the {project}") });
            fs::write(dir.join("snapshot.json"), snapshot.to_string()).expect("snapshot");
        }
        let newest = |run: Option<&str>, project: Option<&str>| {
            let asked = Followed {
                home: Some(home.path().to_owned()),
                run: run.map(str::to_owned),
                project: project.map(str::to_owned),
                ..Followed::default()
            };
            asked.run_dir().ok().map(|dir| run_id(&dir))
        };
        assert_eq!(newest(Some("a"), None).as_deref(), Some("2-a"));
        assert_eq!(newest(None, Some("shop")).as_deref(), Some("3-b"));
        assert_eq!(newest(None, Some("the blog")).as_deref(), Some("4-c"));
        assert_eq!(newest(Some("c"), Some("shop")), None);
    }
}
