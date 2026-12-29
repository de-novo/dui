//! Run only the developer's installed Xcode tools. Scenes start a new
//! application. Panels share a running application until a capture fails.
use super::*;
use std::{
    io::Write,
    process::{Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};
const APP: &str = "dui.reference.ios-panels";
const SOURCES: [&str; 15] = [
    "Cases",
    "Sheets",
    "Bars",
    "Columns",
    "Popovers",
    "Knobs",
    "StatusBar",
    "PasteButtons",
    "GlassGrounds",
    "Interactions",
    "LaunchScenes",
    "ScreenEdges",
    "Files",
    "SystemParts",
    "main",
];
fn command(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .output()?;
    if !out.status.success() {
        return Err(format!(
            "Command failed: {program} {}\n{}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr)
        )
        .into());
    }
    Ok(String::from_utf8(out.stdout)?)
}
fn sim(args: &[&str]) -> Result<String> {
    command("xcrun", &[&["simctl"][..], args].concat())
}
fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
fn build(host: &Path, bundle: &Path) -> Result {
    fs::create_dir_all(bundle)?;
    fs::copy(host.join("Info.plist"), bundle.join("Info.plist"))?;
    let mut args = vec![
        "--sdk",
        "iphonesimulator",
        "swiftc",
        "-Onone",
        "-j",
        "2",
        "-target",
        "arm64-apple-ios26.0-simulator",
    ];
    let files = SOURCES.map(|s| host.join(format!("{s}.swift")).display().to_string());
    args.extend(files.iter().map(String::as_str));
    let executable = bundle.join("ios-panels");
    let executable = executable.to_string_lossy();
    args.extend(["-o", &executable]);
    command("xcrun", &args)?;
    command(
        "codesign",
        &["--sign", "-", "--force", &bundle.to_string_lossy()],
    )?;
    Ok(())
}
fn cases(host: &Path) -> Result<Vec<(String, bool)>> {
    let mut out = Vec::new();
    for (kind, scene) in [("Panel", false), ("Scene", true)] {
        let pattern = regex::Regex::new(&format!(r#"{kind}Case\(id: "([^"]+)""#))?;
        for file in SOURCES {
            let src = fs::read_to_string(host.join(format!("{file}.swift")))?;
            out.extend(
                pattern
                    .captures_iter(&src)
                    .map(|m| (m[1].to_owned(), scene)),
            );
        }
    }
    Ok(out)
}
fn check_language(languages: &str) -> Result {
    let pattern = regex::Regex::new(r#"([a-z]{2})[-"\s,)]"#)?;
    let first = pattern
        .captures(languages)
        .and_then(|m| m.get(1))
        .map_or("undefined", |s| s.as_str());
    if first != "en" {
        return Err(format!(
            "the simulator speaks {first}, not English: set AppleLanguages and boot it again"
        )
        .into());
    }
    Ok(())
}

trait Device {
    fn wait(&self, ms: u64);
    fn launch(&self, panel: &str) -> Result;
    fn screenshot(&self) -> Result<Vec<u8>>;
}
struct Simulator<'a> {
    id: &'a str,
    take: PathBuf,
}
impl Device for Simulator<'_> {
    fn wait(&self, ms: u64) {
        sleep(Duration::from_millis(ms));
    }
    fn launch(&self, panel: &str) -> Result {
        let args = [
            "simctl",
            "launch",
            "--terminate-running-process",
            self.id,
            APP,
        ];
        let mut child = Command::new("xcrun")
            .args(args)
            .env("SIMCTL_CHILD_DUI_PANEL", panel)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err(format!("Command failed: xcrun {}", args.join(" ")).into());
                }
                return Ok(());
            }
            if start.elapsed() >= Duration::from_secs(60) {
                child.kill()?;
                child.wait()?;
                return Ok(());
            }
            self.wait(50);
        }
    }
    fn screenshot(&self) -> Result<Vec<u8>> {
        sim(&[
            "io",
            self.id,
            "screenshot",
            "--type",
            "png",
            &self.take.to_string_lossy(),
        ])?;
        Ok(fs::read(&self.take)?)
    }
}
struct Host<D> {
    device: D,
    documents: PathBuf,
    questions: usize,
    open: bool,
}
impl<D: Device> Host<D> {
    fn launch(&mut self, name: &str, scene: bool) -> Result {
        remove(&self.documents.join("ask.txt"))?;
        self.open = false;
        let file = self.documents.join(format!("{name}.json"));
        for _ in 0..3 {
            remove(&file)?;
            self.device.launch(if scene { name } else { "" })?;
            for _ in 0..20 {
                if file.exists() {
                    self.open = !scene;
                    return Ok(());
                }
                self.device.wait(500);
            }
        }
        Err("the application did not open".into())
    }
    fn show(&mut self, name: &str, scene: bool, empty: Option<&[u8]>) -> Result<(Vec<u8>, usize)> {
        let facts = self.documents.join(format!("{name}.json"));
        let thrown = self.documents.join(format!("{name}.txt"));
        if scene {
            self.launch(name, true)?;
        } else {
            if !self.open {
                self.launch("page", false)?;
            }
            remove(&facts)?;
            remove(&thrown)?;
            self.questions += 1;
            let next = self.documents.join("next.txt");
            fs::write(&next, format!("{} {name}", self.questions))?;
            fs::rename(next, self.documents.join("ask.txt"))?;
        }
        let mut last = None;
        for count in 1..=20 {
            self.device.wait(700);
            let now = self.device.screenshot()?;
            if last.as_ref() == Some(&now) && empty != Some(now.as_slice()) && facts.exists() {
                return Ok((now, count));
            }
            if thrown.exists() {
                self.open = false;
                return Err(format!("UIKit threw: {}", fs::read_to_string(thrown)?).into());
            }
            last = Some(now);
        }
        self.open = false;
        Err(if !facts.exists() {
            "it did not open"
        } else if empty == last.as_deref() {
            "it opened and drew nothing"
        } else {
            "its picture never stood still"
        }
        .into())
    }
}

pub(super) fn run(root: &Path, args: &[String]) -> Result {
    let device = env::var("DUI_SIMULATOR")
        .ok()
        .filter(|v| !v.is_empty())
        .ok_or("DUI_SIMULATOR must name a booted simulator")?;
    check_language(&sim(&[
        "spawn",
        &device,
        "defaults",
        "read",
        "-g",
        "AppleLanguages",
    ])?)?;
    let only = args
        .iter()
        .position(|a| a == "--only")
        .map(|i| args.get(i + 1).ok_or("--only requires case ids"))
        .transpose()?;
    let enabled = |flag: &str| args.iter().any(|a| a == flag);
    let source = root.join("scripts/platforms/ios-panels-host");
    let target = root.join("target/ios-panels");
    let screens = target.join("screens");
    fs::create_dir_all(&screens)?;
    let bundle = target.join("ios-panels.app");
    if !enabled("--built") {
        build(&source, &bundle)?;
    }
    sim(&["install", &device, &bundle.to_string_lossy()])?;
    let data = sim(&["get_app_container", &device, APP, "data"])?;
    let documents = Path::new(data.trim()).join("Documents");
    fs::create_dir_all(&documents)?;
    let mut host = Host {
        device: Simulator {
            id: &device,
            take: target.join("take.png"),
        },
        documents,
        questions: 0,
        open: false,
    };
    let missed = target.join("missed.txt");
    remove(&missed)?;
    sim(&[
        "status_bar",
        &device,
        "override",
        "--time",
        "9:41",
        "--dataNetwork",
        "wifi",
        "--wifiBars",
        "3",
        "--cellularMode",
        "active",
        "--cellularBars",
        "4",
        "--batteryState",
        "discharging",
        "--batteryLevel",
        "100",
    ])?;
    let cases = cases(&source)?;
    for scheme in SCHEMES {
        let path = |id: &str| screens.join(format!("{id}-{scheme}.png"));
        let wanted = cases
            .iter()
            .filter(|(id, _)| {
                only.is_none_or(|names| names.split(',').any(|s| s == id))
                    && !(enabled("--missing") && path(id).exists())
            })
            .collect::<Vec<_>>();
        if wanted.is_empty() {
            continue;
        }
        sim(&["ui", &device, "appearance", scheme])?;
        let (empty, _) = host.show("page", false, None)?;
        for (id, scene) in wanted {
            let mut take = || -> Result<usize> {
                let (_, count) = host.show(id, *scene, Some(&empty))?;
                let name = format!("{id}.json");
                fs::copy(host.documents.join(&name), screens.join(name))?;
                fs::rename(&host.device.take, path(id))?;
                Ok(count)
            };
            match take() {
                Ok(count) => println!("{id} {scheme}: {count} pictures"),
                Err(error) => {
                    if host.device.take.exists() {
                        fs::copy(
                            &host.device.take,
                            target.join(format!("missed-{id}-{scheme}.png")),
                        )?;
                    }
                    let mut log = fs::OpenOptions::new()
                        .append(true)
                        .create(true)
                        .open(&missed)?;
                    writeln!(
                        log,
                        "{id} {scheme}: {}",
                        error.to_string().split('\n').next().unwrap_or_default()
                    )?;
                }
            }
        }
    }
    if missed.exists() {
        println!("not taken:\n{}", fs::read_to_string(missed)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
