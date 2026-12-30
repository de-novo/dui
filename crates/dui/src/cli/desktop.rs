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

/// The archive and the execution mode of a desktop window.
#[derive(Default)]
struct Followed {
    server: Option<Url>,
    static_only: bool,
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
            if argument == "--no-execute" {
                followed.static_only = true;
                continue;
            }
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
            if argument == "--replay-view" {
                value("--replay-view")?;
                followed.static_only = true;
            } else if argument == "--home" {
                followed.home = Some(value("--home")?.into());
            } else if argument == "--run" {
                followed.run = Some(value("--run")?.to_string_lossy().into_owned());
            } else if argument == "--project" {
                followed.project = Some(value("--project")?.to_string_lossy().into_owned());
            }
        }
        if followed.static_only && followed.server.is_some() {
            return Err(failure(
                2,
                "--server requires execution and cannot be used with --no-execute or --replay-view",
            ));
        }
        Ok((followed, window))
    }

    /// An unavailable local build must never prevent the static window from opening.
    fn execution_run(&self) -> Result<Option<PathBuf>, Failure> {
        if self.static_only {
            return Ok(None);
        }
        if self.server.is_some() {
            return self.run_dir().map(Some);
        }
        Ok(self
            .run_dir()
            .ok()
            .and_then(|dir| dir.canonicalize().ok())
            .filter(|dir| viewer::built_run(dir, self.home.as_deref())))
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

/// The optional local executor may be unavailable. An explicit server
/// request, on the other hand, cannot be satisfied by a static window.
fn live_address(
    requested: bool,
    result: Result<String, String>,
) -> Result<Option<String>, Failure> {
    match result {
        Ok(address) => Ok(Some(address)),
        Err(reason) if requested => Err(failure(3, &reason)),
        Err(reason) => {
            eprintln!("Local execution unavailable. Showing the saved preview. {reason}");
            Ok(None)
        }
    }
}

pub(super) fn launch_desktop(tail: &[OsString]) -> Reply {
    let (followed, mut arguments) = Followed::parse(tail)?;
    if let Some(run_dir) = followed.execution_run()? {
        let run = run_id(&run_dir);
        let requested = followed.server.is_some();
        let result = viewer::follow_beside(run_dir, followed.server, followed.home);
        if let Some(live) = live_address(requested, result)? {
            // The last `--run` counts, and this is the whole id.
            arguments.extend(["--run".into(), run.into(), "--live".into(), live.into()]);
        }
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
    if dui_built_css::remote::offline() {
        // The window is a process of its own and does not see `--offline`.
        cmd.env("DUI_OFFLINE", "1");
    }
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

    #[test]
    fn desktop_static_only_does_not_follow_a_server_or_a_saved_build() {
        let (opt, window) = followed("--no-execute --run r1");
        assert!(opt.execution_run().expect("static only").is_none());
        assert_eq!(window, ["--run", "r1"]);
        for args in [
            ["--no-execute", "--server", "http://localhost:5173"],
            ["--server", "http://localhost:5173", "--no-execute"],
        ] {
            assert!(Followed::parse(&args.map(OsString::from)).is_err());
        }
    }

    #[test]
    fn a_saved_replay_window_never_starts_execution() {
        let (options, args) = followed("--replay-view visits --width 390");
        assert!(options.execution_run().expect("replay").is_none());
        assert_eq!(args, ["--replay-view", "visits", "--width", "390"]);
        for line in [
            "--replay-view",
            "--server http://localhost:5173 --replay-view visits",
            "--replay-view visits --server http://localhost:5173",
        ] {
            let args: Vec<_> = line.split_whitespace().map(OsString::from).collect();
            assert!(Followed::parse(&args).is_err());
        }
    }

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
    fn only_implicit_execution_can_fall_back_when_loopback_is_unavailable() {
        let failed = || Err("no loopback listener".to_owned());
        assert_eq!(live_address(false, failed()).expect("preview"), None);
        assert_eq!(live_address(true, failed()).expect_err("requested").0, 3);
        assert_eq!(
            live_address(false, Ok("local".into()))
                .expect("address")
                .as_deref(),
            Some("local")
        );
    }

    #[test]
    fn the_desktop_uses_only_the_selected_archive_home_for_local_execution() {
        use dui_core::model::ProjectId;
        let temp = tempfile::tempdir().expect("home");
        let home = temp.path().canonicalize().expect("home");
        let project = home.join("app");
        fs::create_dir(&project).expect("project");
        let id =
            ProjectId::from_primary_root_bytes(project.to_str().expect("project path").as_bytes());
        let folder = home.join("projects").join(id.as_str());
        let run = folder.join("runs/1-a");
        fs::create_dir_all(&run).expect("run directory");
        fs::write(folder.join("project.json"), r#"{"name":"app"}"#).expect("project");
        fs::write(run.join("graph.json"), "{}").expect("graph");
        fs::write(
            run.join("source-model.json"),
            r#"{"extractor":{"name":"dui-lang-html"}}"#,
        )
        .expect("model");
        let meta = json!({"id":"1-a", "projectId":id, "projectRoot":project, "app":""});
        fs::write(run.join("snapshot.json"), meta.to_string()).expect("snapshot");
        let selected = Followed {
            home: Some(home.clone()),
            ..Default::default()
        };
        assert_eq!(selected.execution_run().expect("local"), Some(run.clone()));
        #[cfg(unix)]
        {
            let link = home.join("alias");
            std::os::unix::fs::symlink(&home, &link).expect("link");
            let through_link = Followed {
                home: Some(link),
                ..Default::default()
            };
            assert_eq!(
                through_link.execution_run().expect("linked home"),
                Some(run.clone())
            );
        }
        assert!(!viewer::built_run(&run, Some(&project)));
        let mismatched =
            json!({"id":"1-a", "projectId":id, "projectRoot":project, "worktree":home, "app":""});
        fs::write(run.join("snapshot.json"), mismatched.to_string()).expect("snapshot");
        assert!(selected.execution_run().expect("detached").is_none());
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
