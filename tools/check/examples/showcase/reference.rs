//! Explicitly capture the original built application. The viewer and `dui map` never run this.
mod served;
mod viewport;

use crate::{
    Result, VIEWPORTS,
    args::Args,
    catalog::{self, Kind, Project},
    chrome::Page,
    determinism, files,
    pack::{COLOR_SCHEME, LOCALE},
    prepare::{self, Build},
};
use serde_json::{Value, json};
use served::{Served, build_file, decoded};
use std::{
    env, fs,
    net::{Ipv4Addr, TcpListener},
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use url::Url;
use viewport::{Facts, Sample};

pub(crate) fn address(spec: &Project) -> Result<Url> {
    Ok(Url::parse(&format!("http://127.0.0.1:{}", spec.port))?.join(&spec.route)?)
}

/// Only the requested document gets the entry page as a fallback. Missing scripts and images fail.
fn document(root: &Path, url: &Url) -> Result<Vec<u8>> {
    let name = decoded(url.path()).ok_or("Invalid route")?;
    let name = name.trim_start_matches('/');
    [
        name.to_owned(),
        format!("{name}.html"),
        format!("{name}/index.html"),
        "index.html".to_owned(),
    ]
    .iter()
    .find_map(|name| {
        build_file(root, name.trim_start_matches('/'))
            .filter(|file| file.extension().is_some_and(|s| s == "html"))
    })
    .ok_or_else(|| "No built document for route".into())
    .and_then(|file| files::read(&file))
}

/// The project's own preview server and everything it started.
pub(crate) struct Server(Child);

impl Server {
    fn start(build: &Build, url: &Url) -> Result<Self> {
        let port = url.port().ok_or("Missing preview port")?;
        // An occupied port would answer with another application.
        drop(TcpListener::bind((Ipv4Addr::LOCALHOST, port))?);
        let mut command = Command::new(build.project_root.join("node_modules/.bin/vite"));
        command
            .args(["preview", "--host", "127.0.0.1", "--strictPort", "--port"])
            .arg(port.to_string())
            .current_dir(&build.project_root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .env_clear()
            .env("NODE_ENV", "production")
            .envs(env::var_os("PATH").map(|path| ("PATH", path)));
        Self::spawn(&mut command)
    }

    /// Starts a server in a process group of its own. Dropping it ends the group.
    pub(crate) fn spawn(command: &mut Command) -> Result<Self> {
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(command, 0);
        Ok(Self(command.spawn()?))
    }

    pub(crate) fn has_exited(&mut self) -> Result<bool> {
        Ok(self.0.try_wait()?.is_some())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        #[cfg(unix)]
        {
            use rustix::process::{Pid, Signal, kill_process_group};
            // The leader stays waitable until this returns, so its group is still ours.
            let _ = kill_process_group(Pid::from_child(&self.0), Signal::TERM);
        }
        #[cfg(not(unix))]
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn preview(build: &Build, url: &Url) -> Result<Vec<u8>> {
    let mut server = Server::start(build, url)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into();
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline && server.0.try_wait()?.is_none() {
        let Ok(mut response) = agent.get(url.as_str()).call() else {
            thread::sleep(Duration::from_millis(250));
            continue;
        };
        ensure!(
            response.status().is_success()
                && response
                    .headers()
                    .get("content-type")
                    .and_then(|value| value.to_str().ok())
                    .is_some_and(|value| value.contains("text/html")),
            "Production route did not return HTML"
        );
        return Ok(response.body_mut().read_to_vec()?);
    }
    Err("Production server not ready".into())
}

/// Freezes one production response for both widths. Never starts a dev server or installs packages.
fn initial_html(spec: &Project, build: &Build, url: &Url) -> Result<Vec<u8>> {
    match spec.kind {
        Kind::Static => document(&build.build_root, url),
        // A live server can regenerate this page with data from the network. The pinned build
        // ships its prerendered document, including the hydration data.
        Kind::NextStart => {
            let route = decoded(url.path()).ok_or("Invalid route")?;
            let route = Some(route.trim_matches('/'))
                .filter(|s| !s.is_empty())
                .unwrap_or("index");
            let file = build_file(
                &build.build_root.join("server/app"),
                &format!("{route}.html"),
            )
            .ok_or("No prerendered document for route")?;
            files::read(&file)
        }
        Kind::VitePreview => preview(build, url),
    }
}

struct Capture {
    png: Vec<u8>,
    sample: Sample,
    determinism: Value,
}

fn sample(page: &mut Page, charts: Option<u32>) -> Result<Option<Sample>> {
    let mut reply = page.call(
        "Runtime.evaluate",
        json!({"expression":viewport::FACTS,"returnByValue":true}),
    )?;
    // A page between two documents has no facts yet.
    let facts: Option<Facts> =
        serde_json::from_value(reply["result"]["value"].take()).unwrap_or_default();
    let Some(facts) = facts else { return Ok(None) };
    if let Some(count) = charts
        && !facts.shows_charts(count)
    {
        if facts.needs_scroll(count) {
            page.call(
                "Runtime.evaluate",
                json!({"expression":viewport::SHOW_CHART}),
            )?;
        }
        return Ok(None);
    }
    Ok(facts.sample())
}

fn capture(
    spec: &Project,
    build: &Build,
    url: &Url,
    html: &[u8],
    [width, height]: [u32; 2],
) -> Result<Capture> {
    let mut served = Served::new(spec, build, url, html)?;
    let mut page = Page::open(&[], Box::new(move |event| Ok(served.answer(event))))?;
    page.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width":width,"height":height,"mobile":false,"deviceScaleFactor":1}),
    )?;
    let determinism = determinism::apply(&mut page)?;
    page.call(
        "Emulation.setEmulatedMedia",
        json!({"features":[
            {"name":"prefers-color-scheme","value":COLOR_SCHEME},
            {"name":"prefers-reduced-motion","value":"reduce"},
        ]}),
    )?;
    page.call("Fetch.enable", json!({"patterns":[{"urlPattern":"*"}]}))?;
    let navigation = page.call("Page.navigate", json!({"url":url.as_str()}))?;
    ensure!(
        navigation["errorText"].as_str().is_none_or(str::is_empty),
        "Chrome navigation failed"
    );
    let mut last = None;
    let mut stable = 0;
    for _ in 0..50 {
        page.wait(Duration::from_millis(250))?;
        let now = sample(&mut page, spec.chart_count)?;
        stable = if now == last { stable + 1 } else { 0 };
        last.clone_from(&now);
        let Some(now) = now.filter(|now| stable >= 4 && now.has_content()) else {
            continue;
        };
        ensure!(now.href == url.as_str(), "Original route redirected");
        ensure!(now.broken == 0, "Original viewport has missing images");
        let png = page.screenshot()?;
        ensure!(
            files::png_size(&png) == Some([width, height]),
            "Viewport mismatch"
        );
        if sample(&mut page, spec.chart_count)?.as_ref() == Some(&now) {
            return Ok(Capture {
                png,
                sample: now,
                determinism,
            });
        }
    }
    Err("Original viewport empty or unsettled".into())
}

/// Both sizes of one project. Returns whether each of them was captured.
fn reference(spec: &Project, projects: &Path, out: &Path) -> Result<bool> {
    let key = &spec.key;
    ensure!(
        !spec.has_initial_storage(),
        "Unsupported initial state: {key}"
    );
    let build = prepare::verify(spec, &projects.join(key))?;
    let url = address(spec)?;
    let target = std::path::absolute(out)?.join(key);
    fs::create_dir_all(&target)?;
    ensure!(
        target.canonicalize()? != build.checkout.canonicalize()?,
        "Choose a separate output directory"
    );
    // A failed refresh must not leave usable evidence from a previous attempt.
    for [width, _] in VIEWPORTS {
        files::remove(&target.join(width.to_string()).join("result.json"))?;
    }
    let html = initial_html(spec, &build, &url)?;
    fs::write(target.join("initial.html"), &html)?;
    let mut complete = true;
    for size in VIEWPORTS {
        let [width, height] = size;
        let directory = target.join(width.to_string());
        fs::create_dir_all(&directory)?;
        let file = directory.join("original.png");
        files::remove(&file)?;
        let mut result = json!({
            "key": key,
            "commit": spec.commit,
            "route": spec.route,
            "width": width,
            "height": height,
            "buildSha256": build.digest,
            "initialHtmlSha256": files::hex(&html),
            "colorScheme": COLOR_SCHEME,
            "locale": LOCALE,
            "reducedMotion": true,
            "nodes": 0,
            "visible": 0,
        });
        match capture(spec, &build, &url, &html, size) {
            Ok(Capture {
                png,
                sample,
                determinism,
            }) => {
                fs::write(&file, &png)?;
                result["determinism"] = determinism;
                result["status"] = "captured".into();
                result["nodes"] = sample.nodes.into();
                result["visible"] = sample.visible.into();
                result["imageSha256"] = files::hex(&png).into();
            }
            Err(error) => {
                eprintln!("{key} {width} {error}");
                result["status"] = "unavailable".into();
                result["reason"] = "Could not verify the original viewport".into();
                complete = false;
            }
        }
        fs::write(directory.join("result.json"), files::pretty(&result)?)?;
        println!(
            "{key} {width} {} {} {}",
            result["status"].as_str().unwrap_or(""),
            result["nodes"],
            result["visible"]
        );
    }
    Ok(complete)
}

pub(crate) fn run(args: &[String]) -> Result {
    let args = Args::parse(args, &["projects", "out", "only"], &["capture"])?;
    ensure!(
        args.flag("capture") && args.rest.is_empty(),
        "{}",
        crate::USAGE
    );
    let (projects, out) = (args.required("projects")?, args.required("out")?);
    let specs = catalog::select(catalog::comparisons()?, args.only())?;
    let mut complete = true;
    for spec in &specs {
        complete &= reference(spec, Path::new(projects), Path::new(out))?;
    }
    ensure!(complete, "Some original viewports are unavailable");
    Ok(())
}
