//! Exercise both viewer entry points against the two independent archives.
//! Stage a copy of each emitted model in its own disposable run. Do not
//! modify an existing user archive or either of the comparison inputs.
use super::*;
use std::env;

pub(super) struct Viewers {
    desktop: PathBuf,
    web: PathBuf,
    inputs: Value,
    jobs: Vec<Value>,
}

fn from_env(key: &str) -> Result<PathBuf> {
    let path = env::var_os(key).ok_or_else(|| format!("set {key} to a local GPUI build"))?;
    Ok(Path::new(&path).canonicalize()?)
}

fn stage(root: &Path, archive: &Path, model: &str) -> Result {
    let copy = |file: &Path| -> Result {
        let source = root.join(file);
        let dest = archive.join(file);
        let Some(name) = file.to_str().and_then(|s| s.strip_prefix("remote-")) else {
            return Err("invalid viewer resource".into());
        };
        if !source.symlink_metadata()?.is_file() || digest(&source)? != name {
            return Err("unexpected viewer resource bytes".into());
        }
        if !dest.try_exists()? {
            fs::copy(&source, &dest)?;
        }
        if digest(&dest)? != name {
            return Err("conflicting viewer resource".into());
        }
        Ok(())
    };
    for entry in fs::read_dir(root)? {
        let file = entry?.file_name();
        if file.to_str().is_some_and(|s| s.starts_with("remote-")) {
            copy(Path::new(&file))?;
        }
    }
    let dest = archive.join("expanded-model.json");
    if dest.try_exists()? {
        // map may already have produced a static preview. Keep it alongside
        // the CLI output so the executed card cannot be confused with it.
        let preview = root.join(format!("mapped-{model}"));
        if preview.try_exists()? || !dest.symlink_metadata()?.is_file() {
            return Err("expected a fresh viewer archive".into());
        }
        fs::rename(&dest, preview)?;
    }
    fs::copy(root.join(model), dest)?;
    Ok(())
}

impl Viewers {
    pub(super) fn new() -> Result<Self> {
        let desktop = from_env("DUI_DESKTOP_BIN")?;
        let web = from_env("DUI_GPUI_WEB_DIR")?;
        if !desktop.is_file() || !web.join("index.html").is_file() {
            return Err("missing desktop or WebAssembly viewer".into());
        }
        let inputs = json!({"desktop":digest(&desktop)?,"web":artifact_set(&web)?});
        Ok(Self {
            desktop,
            web,
            inputs,
            jobs: vec![],
        })
    }

    pub(super) fn inputs(&self) -> &Value {
        &self.inputs
    }

    pub(super) fn add(&mut self, job: &path::Job<'_>, clean: &Path) -> Result {
        let [width, height] = job.size;
        let (w, h) = (width.to_string(), height.to_string());
        for (pass, model, home, source) in [
            ("replay", "model.json", "home", job.source),
            ("clean", "clean.json", "cold", clean),
        ] {
            let home = job.root.join(home);
            let archive = source.parent().ok_or("missing viewer archive")?;
            let saved = read(archive.join("snapshot.json"))?;
            let project = saved["projectId"].as_str().ok_or("missing project")?;
            let run = saved["id"].as_str().ok_or("missing run")?;
            if !archive.starts_with(&home)
                || archive
                    != home
                        .join(".dui/projects")
                        .join(project)
                        .join("runs")
                        .join(run)
            {
                return Err("isolated archive does not match the run".into());
            }
            stage(job.root, archive, model)?;
            let started = Instant::now();
            let data = output(
                Command::new(&self.desktop)
                    .env("HOME", &home)
                    .arg("--home")
                    .arg(home.join(".dui"))
                    .args([
                        "--project",
                        project,
                        "--run",
                        run,
                        "--view",
                        "map",
                        "--card-width",
                        &w,
                        "--width",
                        &w,
                        "--height",
                        &h,
                        "--theme",
                        "light",
                        "--snapshot-out",
                    ])
                    .arg(job.root.join(format!("desktop-{pass}.png"))),
            )?;
            let elapsed = started.elapsed().as_millis();
            let report: Value = serde_json::from_str(&data)?;
            write(
                job.root.join(format!("desktop-{pass}.json")),
                &json!({
                    "state":report, "openMs":elapsed, "project":project,"run":run
                }),
            )?;
            self.jobs
                .push(json!({"caseId":job.case.key(job.size),"pass":pass,
                "size":job.size,"project":project,"run":run}));
        }
        Ok(())
    }

    pub(super) fn finish(self, binary: &Path, root: &Path) -> Result {
        write(root.join("viewer-jobs.json"), &Value::Array(self.jobs))?;
        for test in [
            "chromium::replay_project_viewers",
            "chromium::replay_project_saves",
        ] {
            let native = Command::new("cargo")
                .env("DUI_REFERENCE_DIR", root)
                .env("DUI_REFERENCE_CLI", binary)
                .env("DUI_GPUI_WEB_DIR", &self.web)
                .args([
                    "test",
                    "--locked",
                    "-p",
                    "dui",
                    "--bin",
                    "dui",
                    "--",
                    "--exact",
                    test,
                    "--ignored",
                    "--nocapture",
                ])
                .status()?;
            if !native.success() {
                return Err(format!("missing viewer observation {test}").into());
            }
        }
        if self.inputs["desktop"] != digest(self.desktop)?
            || self.inputs["web"] != artifact_set(&self.web)?
        {
            return Err("failed or changing GPUI viewers".into());
        }
        Ok(())
    }
}
