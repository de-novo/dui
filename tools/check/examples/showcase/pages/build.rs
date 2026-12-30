//! Build the GPUI viewer and the archive of the public demo into `site/demo`. This installs, builds
//! and captures the pinned projects, so only an explicit command starts it.
//! `SHOWCASE_PROJECTS=dui-site` selects the local demo without upstream builds.
use super::{
    expand::Dui,
    export::{self, Stats},
    list, required, string,
};
use crate::{
    Result, canvas,
    catalog::{self, Archive, ArchiveKind, Project},
    command, files, pack, prepare,
    reference::Server,
    repository,
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const OUTPUT_LIMIT: u64 = 64 * 1024 * 1024;
/// How many projects are captured at once.
const BATCH: usize = 3;
const FIRST_PORT: u16 = 4310;

/// Runs a build step. Its output is progress, not a result.
fn step(command: &mut Command) -> Result {
    let status = command
        .stdin(Stdio::null())
        .stdout(std::io::stderr())
        .status()?;
    let name = command.get_program().to_string_lossy();
    ensure!(status.success(), "{name} failed with {status}");
    Ok(())
}

/// How to capture the site. Every page of it is a screen, never its notices or images.
fn site_profile(site: &Path) -> Result<(Value, usize)> {
    let mut pages = fs::read_dir(site)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>>>()?;
    pages.retain(|name| name.ends_with(".html") && name != "index.html");
    pages.sort();
    let scenarios: Vec<_> = pages
        .iter()
        .map(|name| json!({"path":format!("/{name}")}))
        .collect();
    let count = 1 + scenarios.len();
    let profile =
        json!({"path":"/","scenarios":scenarios,"maxRoutes":count,"discoverOverlays":true});
    Ok((profile, count))
}

/// The showcase page before it had its gallery, so that visitors can compare two captures.
pub(super) fn baseline(html: &str) -> Result<String> {
    const TITLE: &str = r#"<h1 data-i18n="heroTitle">Make the code the single source of truth for development and UI.</h1>"#;
    const SECTION: &str = r#"<section class="section" id="live-oss-showcase">"#;
    const END: &str = "</section>";
    let missing = "The showcase page no longer has the parts that its baseline changes";
    let start = html.find(SECTION).ok_or(missing)?;
    let end = start + html[start..].find(END).ok_or(missing)? + END.len();
    ensure!(html.contains(TITLE), "{missing}");
    Ok(format!("{}{}", &html[..start], &html[end..]).replacen(
        TITLE,
        "<h1>Deterministic UI review from your real compiler.</h1>",
        1,
    ))
}

/// The snapshots of the two runs hold private build paths. Only the public keys and the
/// difference itself belong in the archive.
pub(super) fn public_diff(mut diff: Value) -> Result<Value> {
    fn overlay(entry: &mut Value) {
        let image = entry
            .pointer("/pixelDiff/overlayImage")
            .and_then(Value::as_str)
            .and_then(|path| Path::new(path).file_name())
            .map(|name| name.to_string_lossy().into_owned());
        if let Some(name) = image {
            entry["pixelDiff"]["overlayImage"] = name.into();
        }
    }
    let object = diff.as_object_mut().ok_or("Invalid diff report")?;
    object.retain(|key, _| key != "before" && key != "after");
    object.insert("beforeRunKey".into(), "dui-site-baseline".into());
    object.insert("afterRunKey".into(), "dui-site".into());
    for key in ["changed", "added", "removed", "unchanged"] {
        if let Some(entries) = object.get_mut(key).and_then(Value::as_array_mut) {
            entries.iter_mut().for_each(overlay);
        }
    }
    for screen in object
        .get_mut("screens")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(cells) = screen.get_mut("cells").and_then(Value::as_array_mut) {
            cells.iter_mut().for_each(overlay);
        }
    }
    Ok(diff)
}

/// Reusing a compiled viewer can leave files of an older build in the archive.
pub(super) fn write_runs(archive: &Path, runs: &[Value]) -> Result {
    ensure!(
        runs.iter().all(|run| run["key"] != "locale-products"),
        "The bilingual regression fixture is local only"
    );
    let local = archive.join("locale-products");
    if local.exists() {
        fs::remove_dir_all(&local)?;
    }
    fs::write(archive.join("runs.json"), serde_json::to_vec_pretty(runs)?)?;
    Ok(())
}

fn wait_for(url: &str, server: &mut Server) -> Result {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .timeout_global(Some(Duration::from_millis(1500)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(90) {
        ensure!(!server.has_exited()?, "The server of {url} stopped");
        if agent
            .get(url)
            .call()
            .is_ok_and(|reply| reply.status().as_u16() < 500)
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    Err(format!("Timed out waiting for {url}").into())
}

/// One project in the list of the viewer.
fn entry(key: &str, project: &str, branch: &str, version: &str) -> Value {
    json!({
        "key": key,
        "projectId": format!("oss-{}", key.strip_suffix("-baseline").unwrap_or(key)),
        "project": project,
        "branch": branch,
        "version": version,
        "diffWith": [],
        "liveAvailable": false,
    })
}

fn pinned(spec: &Project, project: &str) -> Value {
    entry(
        &spec.key,
        project,
        &format!("{} · {}", spec.license, spec.stack),
        &spec.commit[..8],
    )
}

/// Checks the committed recordings of a native source preview against their fixtures, and names
/// the source card of each. A fixture that changed after its capture never shows a stale image.
pub(super) fn recordings(
    root: &Path,
    graph: &Value,
    snapshot: &Value,
    target: &Path,
) -> Result<Value> {
    let directory = root.join("fixtures/source-preview-native/recordings");
    let mut captures = vec![];
    for runtime in ["ios", "android"] {
        let record: Value = files::json(&directory.join(format!("{runtime}.json")))?;
        let (fixture, host) = (string(&record, "fixture")?, string(&record, "host")?);
        let (name, source) = (string(&record, "image")?, string(&record, "source")?);
        let image = directory.join(name);
        ensure!(
            files::digest(&root.join(fixture))? == string(&record, "sourceSha256")?,
            "{fixture} changed after its {runtime} capture. Run the \"Source preview native captures\" workflow and commit its {runtime}.png and {runtime}.json."
        );
        ensure!(
            files::digest(&root.join(host))? == string(&record, "hostSha256")?,
            "{host} changed after its {runtime} capture."
        );
        ensure!(
            files::digest(&image)? == string(&record, "imageSha256")?,
            "{name} does not match its recorded SHA-256."
        );
        let node = list(graph, "nodes")
            .iter()
            .find(|node| node["nativeSource"]["source"] == *source)
            .ok_or_else(|| format!("No source card for {source}"))?;
        fs::copy(&image, target.join(name))?;
        captures.push(json!({
            "screenId": node["id"],
            "runtime": runtime,
            "observedPath": node["label"],
            "width": record["width"],
            "image": name,
        }));
    }
    Ok(json!({"sourceSnapshot":snapshot["id"],"captures":captures}))
}

/// One build of the demo.
struct Demo {
    root: PathBuf,
    binary: PathBuf,
    archive: PathBuf,
    work: PathBuf,
    only: Option<BTreeSet<String>>,
}

impl Demo {
    fn selected(&self, key: &str) -> bool {
        self.only.as_ref().is_none_or(|keys| keys.contains(key))
    }

    /// A home of its own for each project, so that parallel runs share no archive.
    fn home(&self, key: &str) -> Result<String> {
        let home = self.work.join(format!("home-{key}"));
        fs::create_dir_all(&home)?;
        Ok(home.to_str().ok_or("Invalid home")?.to_owned())
    }

    fn work_home(&self) -> Result<String> {
        Ok(self.work.to_str().ok_or("Invalid home")?.to_owned())
    }

    fn dui<'a>(&'a self, home: &'a str) -> Dui<'a> {
        Dui {
            binary: &self.binary,
            home,
        }
    }

    fn command(&self, home: &str) -> Command {
        let mut command = Command::new(&self.binary);
        command.current_dir(&self.root).env("HOME", home);
        command
    }

    /// Maps a project. Cells that need a review give the command an exit status of its own, so its
    /// report counts.
    fn map(&self, command: &mut Command, key: &str, seconds: u64) -> Result<PathBuf> {
        let (status, text) = command::report(command, Duration::from_secs(seconds), OUTPUT_LIMIT)?;
        let report: Value = serde_json::from_str(&text)
            .map_err(|error| format!("dui map printed no report for {key} ({status}): {error}"))?;
        ensure!(
            report["sourceModelError"].is_null(),
            "dui map failed for {key}: {}",
            report["sourceModelError"]
        );
        command::mapped(&report).map_err(|error| format!("{key}: {error}: {text}").into())
    }

    fn capture(&self, directory: &Path, key: &str, home: &str, seconds: u64) -> Result<PathBuf> {
        let mut command = self.command(home);
        command.arg("map").arg(directory).arg("--capture");
        self.map(&mut command, key, seconds)
    }

    /// Captures can hold only browser evidence. A map of the same sources names the real screens
    /// of the model and their relationships.
    fn model(
        &self,
        key: &str,
        source: &Path,
        options: &[&str],
        home: &str,
        spec: Option<(&Project, &Archive)>,
    ) -> Result {
        let mut command = self.command(home);
        command.arg("map").arg(source).args(options);
        let run = self.map(&mut command, key, 300)?;
        export::mapped(self.dui(home), &run, &self.archive, key, spec)
    }

    /// Maps a standalone application, so that discovery finds its own build even in a linked
    /// worktree. The installed packages stay outside the mapped sources.
    fn examples(&self) -> Result<Vec<Value>> {
        let fixture = self.root.join("adapters/render-gpui/fixtures/workspace");
        let workspace = self.work.join("workspace");
        let build = self.work.join("workspace-build");
        fs::create_dir(&workspace)?;
        fs::create_dir(&build)?;
        for file in [
            "App.tsx",
            "dui.json",
            "client.tsx",
            "index.html",
            "package.json",
            "package-lock.json",
        ] {
            fs::copy(fixture.join(file), build.join(file))?;
            fs::copy(fixture.join(file), workspace.join(file))?;
        }
        for args in [
            &["ci", "--ignore-scripts", "--no-audit", "--no-fund"][..],
            &["run", "build"],
        ] {
            step(Command::new("npm").args(args).current_dir(&build))?;
        }
        fs::rename(build.join("dist"), workspace.join("dist"))?;
        // The privacy check then also finds the path of the workspace.
        let home = self.work_home()?;
        self.model(
            "workspace",
            &workspace,
            &["--entry", "App.tsx"],
            &home,
            None,
        )?;
        self.model("dispatch", Path::new("examples/dispatch"), &[], &home, None)?;
        Ok(vec![
            json!({"key":"workspace","project":"Workspace · TSX"}),
            json!({"key":"dispatch","project":"Dispatch · HTML + CSS"}),
        ])
    }

    fn capture_project(
        &self,
        spec: &Project,
        archive: &Archive,
        checkout: &Path,
        home: &str,
        port: u16,
    ) -> Result<PathBuf> {
        let built = checkout.join(&spec.static_subdir);
        if archive.kind != ArchiveKind::NextDev && !built.exists() {
            prepare::build(spec, checkout)?;
        }
        let mut manifest = json!({
            "path": archive.start_path.as_deref().unwrap_or("/"),
            "widths": [375, 1280],
            "routeSelector": "a[href]",
            "discoverOverlays": true,
            "maxRoutes": archive.max_routes,
        });
        let port = port.to_string();
        let address = format!("http://127.0.0.1:{port}");
        let mut server = match archive.kind {
            ArchiveKind::StaticBuild => None,
            ArchiveKind::VitePreview => {
                let mut command = Command::new("pnpm");
                command.args(["exec", "vite", "preview", "--host", "127.0.0.1"]);
                command.args(["--port", &port, "--strictPort"]);
                Some(command)
            }
            ArchiveKind::NextDev => {
                let mut command = Command::new(checkout.join("node_modules/.bin/next"));
                command.args(["dev", "-H", "127.0.0.1", "-p", &port]);
                Some(command)
            }
        }
        .map(|mut command| {
            command
                .current_dir(checkout)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            Server::spawn(&mut command)
        })
        .transpose()?;
        let (directory, seconds) = if let Some(server) = &mut server {
            wait_for(&address, server)?;
            manifest["host"] = "url".into();
            manifest["url"] = address.into();
            (checkout, 240)
        } else {
            manifest["host"] = "static".into();
            (built.as_path(), 180)
        };
        let file = directory.join("dui.json");
        fs::write(&file, serde_json::to_vec_pretty(&manifest)?)?;
        let run = self.capture(directory, &spec.key, home, seconds);
        // The model is mapped from the unchanged checkout, also after a failure.
        fs::remove_file(&file)?;
        run
    }

    fn project(
        &self,
        spec: &Project,
        archive: &Archive,
        checkout: &Path,
        port: u16,
    ) -> Result<Value> {
        let key = &spec.key;
        let home = self.home(key)?;
        let run = self.capture_project(spec, archive, checkout, &home, port)?;
        let Stats { cells, verified } = export::captured(
            self.dui(&home),
            &run,
            &self.archive.join(key),
            Some(checkout),
        )?;
        if archive.kind == ArchiveKind::NextDev
            && !checkout.join(&spec.static_subdir).join("BUILD_ID").exists()
        {
            prepare::build(spec, checkout)?;
        }
        self.model(key, checkout, &[], &home, Some((spec, archive)))?;
        eprintln!("[pages-demo] exported {key}: {cells} cells ({verified} verified)");
        Ok(pinned(spec, &spec.project))
    }

    /// Captures the projects that show several routes. The other ones use their reviewed packs, so
    /// a new example never runs its build scripts here.
    fn projects(&self, specs: &[Project]) -> Result<Vec<Value>> {
        let cache = env::var_os("OSS_CACHE_DIR")
            .filter(|path| !path.is_empty())
            .map_or_else(|| self.work.join("oss-repos"), PathBuf::from);
        let mut prepared = vec![];
        for (spec, port) in specs
            .iter()
            .filter(|spec| self.selected(&spec.key))
            .filter_map(|spec| Some((spec, spec.archive.as_ref()?)))
            .zip(FIRST_PORT..)
        {
            let (spec, archive) = spec;
            eprintln!(
                "[pages-demo] preparing {} ({})...",
                spec.project, spec.license
            );
            let checkout = prepare::checkout(spec, &cache)?;
            prepare::install(spec, &checkout)?;
            prepared.push((spec, archive, checkout, port));
        }
        let mut runs = vec![];
        for batch in prepared.chunks(BATCH) {
            let results = thread::scope(|scope| {
                let started: Vec<_> = batch
                    .iter()
                    .map(|(spec, archive, checkout, port)| {
                        scope.spawn(move || {
                            self.project(spec, archive, checkout, *port)
                                .map_err(|error| format!("{}: {error}", spec.key))
                        })
                    })
                    .collect();
                started
                    .into_iter()
                    .map(|thread| thread.join().map_err(|_| "A capture panicked".to_owned())?)
                    .collect::<Vec<_>>()
            });
            for result in results {
                runs.push(result?);
            }
        }
        Ok(runs)
    }

    fn site_capture(&self, key: &str, site: &Path) -> Result<PathBuf> {
        let (profile, pages) = site_profile(site)?;
        let manifest = site.join("dui.json");
        fs::write(&manifest, profile.to_string())?;
        let home = self.home(key)?;
        let run = self.capture(site, key, &home, 120)?;
        let destination = self.archive.join(key);
        let Stats { cells, verified } =
            export::captured(self.dui(&home), &run, &destination, Some(&self.root))?;
        fs::remove_file(manifest)?;
        self.model(key, site, &[], &home, None)?;
        if verified != cells || cells < 2 * pages {
            let capture: Value = files::json(&destination.join("capture.json"))?;
            let open: Vec<_> = list(&capture, "cells")
                .iter()
                .filter(|cell| cell["status"] != "verified")
                .map(|cell| json!({"path":cell["path"],"width":cell["width"],"reason":cell["reason"]}))
                .collect();
            return Err(format!(
                "Incomplete capture of {key}: {verified} of {cells} cells verified for {pages} pages, unverified: {}",
                json!(open)
            )
            .into());
        }
        eprintln!("[pages-demo] exported {key}: {cells} cells ({verified} verified)");
        Ok(run)
    }

    /// Maps the site and its baseline, and keeps a difference of their captures for the inspector.
    fn site(&self) -> Result<Vec<Value>> {
        let built = self.root.join("site/dist");
        let site = self.work.join("site-current");
        files::copy_tree(&built, &site)?;
        let current = self.site_capture("dui-site", &site)?;
        let site = self.work.join("site-baseline");
        files::copy_tree(&built, &site)?;
        let page = site.join("showcase.html");
        fs::write(&page, baseline(&fs::read_to_string(&page)?)?)?;
        let before = self.site_capture("dui-site-baseline", &site)?;

        let diffs = self.archive.join("diffs");
        fs::create_dir_all(&diffs)?;
        let mut command = self.command(&self.home("dui-site")?);
        command.arg("diff").args([&before, &current]);
        command.arg("--overlay-dir").arg(&diffs);
        // Differences give the command an exit status of its own.
        let (status, text) = command::report(&mut command, Duration::from_secs(60), OUTPUT_LIMIT)?;
        let diff = serde_json::from_str(&text)
            .map_err(|error| format!("dui diff printed no report ({status}): {error}"))?;
        fs::write(
            diffs.join("dui-site-baseline__dui-site.json"),
            serde_json::to_vec(&public_diff(diff)?)?,
        )?;
        let branch = "Apache-2.0 · Zero-dep HTML";
        let mut run = entry("dui-site", "dui.sh", branch, "Current capture");
        run["diffWith"] = json!(["dui-site-baseline"]);
        Ok(vec![
            run,
            entry(
                "dui-site-baseline",
                "dui.sh baseline",
                branch,
                "Baseline capture",
            ),
        ])
    }

    fn native_preview(&self) -> Result<Value> {
        let key = "native-source-preview";
        let project = self.work.join(key);
        for (file, target) in [
            ("Settings.swift", "ios/Settings.swift"),
            ("Settings.kt", "android/Settings.kt"),
        ] {
            let target = project.join(target);
            fs::create_dir_all(target.parent().ok_or("Missing directory")?)?;
            fs::copy(self.root.join("fixtures/source-preview").join(file), target)?;
        }
        let manifest = json!({"sourcePreviews":[
            {"source":"ios/Settings.swift","entry":"Settings"},
            {"source":"android/Settings.kt","entry":"example.Settings"},
        ]});
        fs::write(
            project.join("dui.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        let home = self.home(key)?;
        let dui = || {
            let mut command = self.command(&home);
            command.env_remove("ANDROID_HOME");
            command.env_remove("ANDROID_SDK_ROOT");
            command
        };
        let mut command = dui();
        command.arg("map").arg(&project).arg("--capture");
        let run = self.map(&mut command, key, 180)?;

        let images = self.work.join("native-recordings");
        fs::create_dir(&images)?;
        let manifest = images.join("recordings.json");
        let attached = recordings(
            &self.root,
            &files::json(&run.join("graph.json"))?,
            &files::json(&run.join("snapshot.json"))?,
            &images,
        )?;
        fs::write(&manifest, attached.to_string())?;
        let text = command::output(
            dui().args(["map", "attach"]).arg(&run).arg(&manifest),
            Duration::from_secs(300),
            OUTPUT_LIMIT,
        )?;
        let report: Value = serde_json::from_str(&text)?;
        let cells = required(&report, "cells")?;
        ensure!(
            cells.len() == 2 && cells.iter().all(|cell| cell["status"] == "unverified"),
            "Native recordings must stay unverified: {text}"
        );
        export::captured(
            self.dui(&home),
            &command::mapped(&report)?,
            &self.archive.join(key),
            Some(&self.root),
        )?;
        let mut run = entry(
            key,
            "SwiftUI & Compose (native captures)",
            "Apache-2.0 · Swift 6 + Kotlin 2",
            "iPhone simulator + Android emulator",
        );
        run["captureOnly"] = true.into();
        Ok(run)
    }

    /// The "SwiftUI screen discovery" workflow mapped and captured this project on macOS. See its
    /// `provenance.json`.
    fn home_assistant(&self) -> Result<Value> {
        let key = "home-assistant-ios";
        let fixture = self.root.join("fixtures").join(key);
        let provenance: Value = files::json(&fixture.join("provenance.json"))?;
        let mut digests = vec![];
        for file in fs::read_dir(&fixture)? {
            let path = file?.path();
            if path.extension().is_some_and(|extension| extension == "png") {
                digests.push(files::digest(&path)?);
            }
        }
        for capture in required(&provenance, "captures")? {
            let digest = string(capture, "imageSha256")?;
            ensure!(
                digests.iter().filter(|found| *found == digest).count() == 1,
                "{key} capture does not match provenance"
            );
        }
        export::captured(
            self.dui(&self.work_home()?),
            &fixture,
            &self.archive.join(key),
            Some(&fixture),
        )?;
        let commit = string(&provenance, "commit")?;
        let mut run = entry(
            key,
            "home-assistant/iOS (SwiftUI)",
            &format!("Apache-2.0 · {}", commit.get(..7).unwrap_or(commit)),
            "Index store map + simulator capture",
        );
        run["captureOnly"] = true.into();
        Ok(run)
    }

    fn build(&self) -> Result<Vec<Value>> {
        let catalog = catalog::projects()?;
        let packs = self.root.join("fixtures/showcase");
        let mut runs = self.examples()?;
        // Every notice that the landing page links to must exist, also in a filtered build.
        for spec in &catalog {
            let destination = self.archive.join(&spec.key);
            fs::create_dir_all(&destination)?;
            fs::copy(
                packs.join(&spec.key).join("LICENSE"),
                destination.join("LICENSE"),
            )?;
        }
        runs.extend(self.projects(&catalog)?);
        for spec in &catalog {
            if spec.canvas_sha256.is_none() || !self.selected(&spec.key) {
                continue;
            }
            canvas::install(spec, &packs.join(&spec.key), &self.archive.join(&spec.key))?;
            let mut run = pinned(spec, &spec.name);
            run["captureOnly"] = true.into();
            runs.push(run);
        }
        let mut compared = catalog::comparisons()?;
        compared.retain(|spec| self.selected(&spec.key));
        pack::install(&self.archive, &mut runs, &packs, &compared)?;
        runs.extend(self.site()?);
        if self.selected("native-source-preview") {
            runs.push(self.native_preview()?);
        }
        if self.selected("home-assistant-ios") {
            runs.push(self.home_assistant()?);
        }
        Ok(runs)
    }
}

pub(crate) fn run(args: &[String]) -> Result {
    ensure!(args.is_empty(), "{}", crate::USAGE);
    let root = repository().canonicalize()?;
    // The privacy check and the relative example paths follow the working directory.
    env::set_current_dir(&root)?;
    let mut binary = command::dui()?;
    if !binary.exists() {
        binary = root.join("target/debug/dui");
    }
    ensure!(binary.exists(), "No dui binary. Build the CLI first");
    let demo = root.join("site/demo");
    if env::var_os("DUI_SKIP_TRUNK_BUILD").is_none_or(|value| value != "1")
        || !demo.join("index.html").exists()
    {
        step(
            Command::new("cargo")
                .args(["run", "--locked", "-p", "dui-check", "--"])
                .args(["gpui-web-build", "--pages"])
                .current_dir(&root),
        )?;
    }
    let archive = demo.join("archive");
    fs::create_dir_all(&archive)?;
    let work = tempfile::Builder::new()
        .prefix("dui-pages-demo-")
        .tempdir()?;
    let only = env::var("SHOWCASE_PROJECTS")
        .ok()
        .filter(|keys| !keys.trim().is_empty())
        .map(|keys| keys.split(',').map(|key| key.trim().to_owned()).collect());
    let build = Demo {
        root,
        binary,
        archive,
        work: work.path().canonicalize()?,
        only,
    };
    let runs = build.build()?;
    write_runs(&build.archive, &runs)?;
    let keys: Vec<_> = runs.iter().map(|run| &run["key"]).collect();
    println!(
        "{}",
        json!({"status":"ok","demoDir":demo,"count":runs.len(),"projects":keys})
    );
    work.close()?;
    Ok(())
}
