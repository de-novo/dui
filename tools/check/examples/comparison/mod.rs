//! Shared command, file and Chrome operations for the two opt-in picture comparisons.
use base64::{Engine, engine::general_purpose::STANDARD};
use dui_chromium::Chrome;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub const ROOT: &str = "adapters/render-gpui";

pub struct Run {
    pub out: PathBuf,
    pub dui: PathBuf,
    pub width: u32,
    pub height: u32,
}

pub fn option(key: &str) -> Option<String> {
    env::args().skip_while(|s| s != key).nth(1)
}
pub fn path(key: &str, default: &str) -> Result<PathBuf> {
    Ok(std::path::absolute(
        option(key).as_deref().unwrap_or(default),
    )?)
}

pub fn copy_tree(from: &Path, to: &Path) -> Result {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn answer(cmd: &mut Command) -> Result<Value> {
    let output = cmd.output()?;
    if !output.status.success() {
        return Err(format!(
            "{}{}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        )
        .trim()
        .to_owned()
        .into());
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

impl Run {
    pub fn cli(&self, dir: &Path, project: &Path, command: &str) -> Command {
        let mut cmd = Command::new(&self.dui);
        cmd.current_dir(project)
            .env("HOME", dir.join("home"))
            .arg(command);
        cmd
    }

    pub fn expand_command(&self, dir: &Path, project: &Path, source: &Path) -> Command {
        let mut cmd = self.cli(dir, project, "expand");
        cmd.arg(source).args([
            "--width",
            &self.width.to_string(),
            "--height",
            &self.height.to_string(),
            "--omit-expansion-report",
        ]);
        cmd
    }

    pub fn with_tabs<P>(
        &self,
        pages: &[P],
        mut capture: impl FnMut(&mut Tab<'_>, &P) -> Result,
    ) -> Result {
        let mut options = vec![
            "--hide-scrollbars",
            "--disable-component-update",
            "--disable-translate",
        ];
        if cfg!(target_os = "linux") {
            options.extend(["--no-sandbox", "--disable-dev-shm-usage"]);
        }
        let executable = std::env::var("DUI_CHROME").or_else(|_| dui_chromium::installed())?;
        let mut chrome = Chrome::start(&executable, &options)?;
        for page in pages {
            let session = chrome.open_tab()?;
            let mut tab = Tab {
                chrome: &mut chrome,
                session,
                animations: vec![],
            };
            let target =
                tab.send("Target.getTargetInfo", json!({}))?["targetInfo"]["targetId"].clone();
            tab.send("Page.enable", json!({}))?;
            tab.send("Runtime.enable", json!({}))?;
            tab.send(
                "Emulation.setEmulatedMedia",
                json!({"features":[{"name":"prefers-color-scheme","value":"light"}]}),
            )?;
            tab.send(
                "Emulation.setDeviceMetricsOverride",
                json!({
                    "width": self.width, "height": self.height,
                    "screenWidth": self.width, "screenHeight": self.height,
                    "deviceScaleFactor": 1, "mobile": false
                }),
            )?;
            capture(&mut tab, page)?;
            chrome.call(None, "Target.closeTarget", json!({"targetId":target}))?;
        }
        Ok(())
    }
}

pub struct Tab<'a> {
    chrome: &'a mut Chrome,
    session: String,
    pub animations: Vec<Value>,
}

impl Tab<'_> {
    pub fn send(&mut self, method: &str, params: Value) -> Result<Value> {
        Ok(self.chrome.call(Some(&self.session), method, params)?)
    }
    pub fn evaluate(&mut self, expr: &str) -> Result {
        self.chrome.evaluate(&self.session, expr)?;
        Ok(())
    }
    pub fn events(&mut self, method: &str) -> bool {
        let mut seen = false;
        for event in self.chrome.take_events() {
            if event["sessionId"] != self.session {
                continue;
            }
            if event["method"] == "Animation.animationStarted" {
                self.animations.push(event["params"]["animation"].clone());
            }
            seen |= event["method"] == method;
        }
        seen
    }
    pub fn wait(&mut self, method: &str) -> Result {
        let start = Instant::now();
        while !self.events(method) {
            if start.elapsed() > Duration::from_secs(40) {
                return Err(format!("timeout waiting for {method}").into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
    pub fn screenshot(&mut self) -> Result<Vec<u8>> {
        let reply = self.send(
            "Page.captureScreenshot",
            json!({"format":"png","fromSurface":true,"captureBeyondViewport":false}),
        )?;
        Ok(STANDARD.decode(reply["data"].as_str().ok_or("no screenshot")?)?)
    }
    pub fn navigate(&mut self, file: &Path) -> Result {
        let url = url::Url::from_file_path(file).map_err(|_| "invalid page path")?;
        self.events("");
        self.send("Page.navigate", json!({"url":url.as_str()}))?;
        self.wait("Page.loadEventFired")
    }
}

/// Distribute independent CLI processes while collecting their replies in input order.
pub fn expand_pages<P: Sync, T: Send>(
    pages: &[P],
    expand: impl Fn(&P) -> Result<T> + Sync,
) -> Result<Vec<T>> {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let workers = cores.saturating_sub(2).clamp(1, 4).min(pages.len());
    let mut replies = Vec::with_capacity(pages.len());
    std::thread::scope(|scope| {
        let mut jobs = Vec::new();
        for offset in 0..workers {
            let expand = &expand;
            jobs.push(scope.spawn(move || {
                pages
                    .iter()
                    .enumerate()
                    .skip(offset)
                    .step_by(workers)
                    .map(|(i, page)| (i, expand(page)))
                    .collect::<Vec<_>>()
            }));
        }
        for job in jobs {
            replies.extend(job.join().expect("page expansion worker panicked"));
        }
    });
    replies.sort_unstable_by_key(|(i, _)| *i);
    replies.into_iter().map(|(_, reply)| reply).collect()
}

/// Keep one foreground tab for autofocus while the CLI works on the same pages.
pub fn compare_in_parallel<T>(
    capture: impl FnOnce() -> Result + Send,
    draw: impl FnOnce() -> Result<T>,
) -> Result<T> {
    std::thread::scope(|scope| {
        let chrome = scope.spawn(capture);
        let frames = draw();
        chrome.join().expect("Chrome capture panicked")?;
        frames
    })
}

#[test]
fn replies_stay_in_input_order() -> Result {
    let pages = (0..17).collect::<Vec<_>>();
    let replies = expand_pages(&pages, |i| Ok(*i))?;
    assert_eq!(replies, pages);
    assert!(expand_pages::<u8, _>(&[], |i| Ok(*i))?.is_empty());
    Ok(())
}
