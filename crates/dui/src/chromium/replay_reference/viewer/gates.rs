//! Explicitly verify a compiled viewer with an exported archive and a live CLI.
mod controls;
mod evidence;
mod journey;
mod static_host;
mod workspace;

use super::super::{Browser, Engine, STANDARD, executable};
use super::{Path, Reference, Result, Serving, Url, Value, json, state};
use crate::chromium::open_trace::OpenTrace;
use std::{
    env, fs,
    io::{Read, Seek},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

type Frames = Vec<(u32, String, PathBuf)>;

// A helper writing diagnostics must not block on a full pipe. Keep its output
// in private files separate from the exported archive and the final report.
fn output(command: &mut Command) -> Result<String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .spawn()
        .map_err(|err| format!("starting {program}: {err}"))?;
    let _guard = crate::interrupt::kill_on_interrupt(child.id());
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                stdout.rewind()?;
                let mut value = String::new();
                stdout
                    .take(8 * 1024 * 1024 + 1)
                    .read_to_string(&mut value)?;
                if value.len() > 8 * 1024 * 1024 {
                    return Err(format!("{program} exceeded the output limit").into());
                }
                return Ok(value.trim().to_owned());
            }
            Ok(Some(status)) => {
                stderr.rewind()?;
                let mut log = Vec::new();
                stderr.take(4096).read_to_end(&mut log)?;
                return Err(
                    format!("{program} {status}: {}", String::from_utf8_lossy(&log)).into(),
                );
            }
            Ok(None) if start.elapsed() < Duration::from_secs(60) => {
                thread::sleep(Duration::from_millis(25))
            }
            other => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{program}: {}",
                    other.err().unwrap_or(std::io::ErrorKind::TimedOut.into())
                )
                .into());
            }
        }
    }
}

fn configured(name: &str, default: PathBuf) -> PathBuf {
    env::var_os(name)
        .filter(|s| !s.is_empty())
        .map_or(default, PathBuf::from)
}

#[test]
#[ignore = "requires the built Workspace, a compiled GPUI viewer, the CLI, Chromium and ffmpeg"]
fn switch() -> Result<()> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let gpui = repo.join("adapters/render-gpui");
    let dist = configured("DUI_GPUI_WEB_DIR", gpui.join("target/web")).canonicalize()?;
    let binary = configured("DUI_BIN", repo.join("target/debug/dui"));
    let out = configured("DUI_GATES_OUT", gpui.join("target/gates"));
    let fixture = gpui.join("fixtures/workspace");
    let bundle = evidence::bundle(&dist)?;
    if !binary.is_file() || !fixture.join("dist/index.html").is_file() {
        return Err(
            "build the dui binary and the Workspace fixture before verifying the viewer".into(),
        );
    }
    let chrome = executable();
    if !chrome.is_file() {
        return Err(crate::chromium::missing_detail().into());
    }
    let scratch = tempfile::tempdir()?;
    let _guard = crate::interrupt::remove_on_interrupt(scratch.path());
    let overlay = scratch.path().join("export");
    let workspace = workspace::Workspace::start(
        binary.canonicalize()?,
        &dist,
        fixture,
        scratch.path().join("home"),
        &overlay,
    )?;
    let host = static_host::StaticHost::start(&overlay, &dist)?;
    let mut viewports = Vec::new();
    let mut frames = Vec::new();
    for [width, height] in [[1440, 920], [390, 844]] {
        let profile = tempfile::tempdir_in(scratch.path())?;
        let mut browser = Browser::viewer(
            &chrome,
            profile.path(),
            host.url().port().ok_or("static port")?,
        )?;
        let mut page = Reference::attach(&mut browser, width, height)?;
        let mut visit = journey::Visit {
            page: &mut page,
            width,
            height,
            dir: scratch.path(),
            frames: &mut frames,
        };
        let report = visit.verify(&host, &workspace)?;
        host.check()?;
        println!("{report}");
        viewports.push(report);
    }
    host.check()?;
    evidence::write(&out, bundle, viewports, &frames)
}
