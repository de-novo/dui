//! Exercise a real file router on an isolated copy of the same installed
//! dashboard used for the independent Web replay. Its original stays untouched.
use super::super::{super::projects::dashboard_cache, Serving, Url};
use super::{Path, Result, Value, fs};
use std::{
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const REVISION: &str = "e16c87f213a5ba5e45964e9b67c792105ec74d26";

fn prepare(input: &Path, project: &Path) -> Result<()> {
    let git = |args: &[&str]| Command::new("git").arg("-C").arg(input).args(args).output();
    let commit = git(&["rev-parse", "HEAD"])?;
    if !commit.status.success()
        || String::from_utf8(commit.stdout)?.trim() != REVISION
        || !git(&["status", "--porcelain"])?.stdout.is_empty()
    {
        return Err(format!("expected clean shadcn-admin at {REVISION}").into());
    }
    fs::create_dir(project)?;
    let files = git(&["ls-files", "-z"])?;
    if !files.status.success() {
        return Err("could not list dashboard sources".into());
    }
    let names = String::from_utf8(files.stdout)?;
    for file in names.split('\0').filter(|file| !file.is_empty()) {
        let dest = project.join(file);
        fs::create_dir_all(dest.parent().ok_or("project path")?)?;
        fs::copy(input.join(file), dest)?;
    }
    if !Command::new("git")
        .args(["init", "-q"])
        .arg(project)
        .status()?
        .success()
    {
        return Err("cannot create an isolated watched project".into());
    }
    if !Command::new("cp")
        .arg("-a")
        .arg(input.join("node_modules"))
        .arg(project)
        .status()?
        .success()
    {
        return Err("install the pinned dependencies before running the check".into());
    }
    Ok(())
}

pub(super) struct Dashboard {
    pub(super) project: PathBuf,
    pub(super) run: PathBuf,
    port: u16,
    cache: PathBuf,
    _server: Serving,
}

impl Dashboard {
    pub(super) fn start(home: &Path, binary: &Path, input: &Path) -> Result<Self> {
        let project = home.join("dashboard");
        prepare(input, &project)?;
        let cache = dashboard_cache(&project, home)?;
        let port = TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
        let mut server = Serving::guard(
            Command::new("node")
                .current_dir(&project)
                .arg("node_modules/vite/bin/vite.js")
                .args(["--host", "127.0.0.1", "--strictPort", "--port"])
                .arg(port.to_string())
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .spawn()?,
        );
        let deadline = Instant::now() + Duration::from_secs(30);
        while TcpStream::connect(("127.0.0.1", port)).is_err() {
            if Instant::now() >= deadline || server.child.try_wait()?.is_some() {
                return Err("the fixture server did not start".into());
            }
            thread::sleep(Duration::from_millis(50));
        }
        let mapped = Command::new(binary)
            .env("HOME", home)
            .env("DUI_REMOTE_CACHE", &cache)
            .args(["--offline", "map"])
            .arg(&project)
            .output()?;
        if !mapped.status.success() {
            return Err(format!(
                "dui map failed: {}",
                String::from_utf8_lossy(&mapped.stderr)
            )
            .into());
        }
        let report: Value = serde_json::from_slice(&mapped.stdout)?;
        let run = PathBuf::from(report["output"].as_str().ok_or("missing run directory")?);
        Ok(Self {
            project,
            run,
            port,
            cache,
            _server: server,
        })
    }

    pub(super) fn open(&self, binary: &Path, home: &Path) -> Result<(Serving, Url)> {
        let mut command = Command::new(binary);
        command
            .env("DUI_REMOTE_CACHE", &self.cache)
            .args(["--offline", "open", "--no-open"]);
        Serving::launch(command, home, &self.run, Some(self.port))
    }

    pub(super) fn path(&self, name: &str) -> PathBuf {
        self.project.join("src/routes").join(format!("{name}.tsx"))
    }

    pub(super) fn route(&self, name: &str, label: &str) -> Result<()> {
        let source = format!(
            r#"import {{ createFileRoute }} from '@tanstack/react-router'
export const Route = createFileRoute('/{name}')({{ component: Notes }})
function Notes() {{
  return <main className="bg-blue-600 text-white p-8">
    <h1 className="text-3xl">{label}</h1>
    <p>Three notes saved</p>
    <a href="/">Dashboard</a>
  </main>
}}
"#
        );
        fs::write(self.path(name), source)?;
        Ok(())
    }
}
