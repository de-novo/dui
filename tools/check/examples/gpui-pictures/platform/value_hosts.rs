//! Draws the cases of `scripts/platforms/value-cases` with Apple's own toolkits: small trees that
//! set one native input each, for the values of the model that no browser can show. The UIKit
//! host runs under Mac Catalyst without a simulator, the AppKit host as a tool. Opt-in: it needs
//! a Mac with Xcode. The pictures stay in target/uikit-values and target/appkit-values, where
//! `gpui-pictures platform --host uikit-values` reads them.
//!
//! It writes the tools and the names of the cases to
//! rules/controls/measured/uikit-values.v1.json and appkit-values.v1.json. With `--iphone` it
//! draws only the cases of an iPhone, on a simulator, and writes iphone-values.v1.json.
//! `--record` draws nothing and writes the file again from the last pictures, for a case that
//! got or lost a known difference.
use super::{
    Result,
    json::{Json, obj, read},
    native::{Native, call},
};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub const USAGE: &str = "gpui-pictures values [--iphone] [--only A,B | --record]";
const SCRIPTS: &str = "scripts/platforms";
/// An iPhone with two pixels for a point, the scale of the comparison.
const PHONE: &str = "com.apple.CoreSimulator.SimDeviceType.iPhone-SE-3rd-generation";
/// How long the start of the device or the cases may take, and anything else there.
const LONGEST: Duration = Duration::from_secs(540);
const SHORT: Duration = Duration::from_secs(90);

#[derive(Debug, Default, PartialEq)]
struct Options {
    iphone: bool,
    only: Option<String>,
    record: bool,
}

fn parse(args: &[OsString]) -> Result<Options> {
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--iphone") => options.iphone = true,
            Some("--record") => options.record = true,
            Some("--only") => {
                let names = args.next().and_then(|names| names.to_str());
                let names = names.filter(|names| !names.starts_with("--"));
                options.only = Some(names.ok_or(USAGE)?.into());
            }
            _ => return Err(USAGE.into()),
        }
    }
    if options.record && options.only.is_some() {
        return Err(USAGE.into());
    }
    Ok(options)
}

#[derive(Clone, Copy)]
enum Host {
    UiKit,
    AppKit,
    Phone,
}

impl Host {
    fn name(self) -> &'static str {
        match self {
            Host::UiKit => "uikit",
            Host::AppKit => "appkit",
            Host::Phone => "iphone",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Host::UiKit => "scripts/platforms/value-host under Mac Catalyst with the iPad idiom",
            Host::AppKit => "scripts/platforms/appkit-value-host",
            Host::Phone => "scripts/platforms/value-host on a simulated iPhone SE",
        }
    }
}

/// The text that a command prints.
fn told(command: &mut Command) -> Result<String> {
    let output = command.stderr(Stdio::inherit()).output()?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        return Err(format!("{command:?} ended with {}: {text}", output.status).into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().into())
}

/// Runs a command that writes to the terminal.
fn shown(command: &mut Command) -> Result<()> {
    let status = command.status()?;
    if !status.success() {
        return Err(format!("{command:?} ended with {status}").into());
    }
    Ok(())
}

fn ended(child: &mut Child, limit: Duration) -> Result<std::process::ExitStatus> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if start.elapsed() > limit {
            child.kill()?;
            child.wait()?;
            return Err(format!("stopped after {} seconds", limit.as_secs()).into());
        }
        thread::sleep(Duration::from_millis(20));
    }
}

/// The text that a command prints, which has only so much time.
fn told_within(command: &mut Command, limit: Duration) -> Result<String> {
    let program = format!("{command:?}");
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut output = child.stdout.take().ok_or("a command without output")?;
    let reader = thread::spawn(move || {
        let mut text = String::new();
        output.read_to_string(&mut text).map(|_| text)
    });
    let status = ended(&mut child, limit).map_err(|e| format!("{program}: {e}"))?;
    if !status.success() {
        return Err(format!("{program} ended with {status}").into());
    }
    let text = reader.join().map_err(|_| "a reader broke off")??;
    Ok(text.trim().into())
}

/// The versions of the tools that a host was built with.
fn toolchain() -> Result<String> {
    let sdk = told(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-version"]))?;
    let xcode = told(Command::new("xcodebuild").arg("-version"))?;
    Ok(format!("{}, macOS SDK {sdk}", xcode.replace('\n', " ")))
}

struct Drawer<'a> {
    repo: &'a Path,
    cases: Json,
    pictures: Json,
}

impl Drawer<'_> {
    /// Every Swift file of a folder.
    fn swift(&self, folder: &str) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        for entry in fs::read_dir(self.repo.join(SCRIPTS).join(folder))? {
            let file = entry?.path();
            if file.extension() == Some(OsStr::new("swift")) {
                files.push(file);
            }
        }
        files.sort();
        Ok(files)
    }

    fn taken(&self, folder: &str, names: &[&str]) -> Vec<PathBuf> {
        let folder = self.repo.join(SCRIPTS).join(folder);
        let file = |name: &&str| folder.join(format!("{name}.swift"));
        names.iter().map(file).collect()
    }

    fn uikit_sources(&self) -> Result<Vec<PathBuf>> {
        let mut files = self.swift("value-host")?;
        files.extend(self.swift("value-shared")?);
        files.extend(self.taken("uikit-host", &["Capture"]));
        Ok(files)
    }

    /// A Mac Catalyst app. The result is its executable.
    fn catalyst(&self) -> Result<PathBuf> {
        let bundle = self.repo.join("target/uikit-host/uikit-values.app");
        let contents = bundle.join("Contents");
        fs::create_dir_all(contents.join("MacOS"))?;
        fs::copy(
            self.repo.join(SCRIPTS).join("uikit-host/Info.plist"),
            contents.join("Info.plist"),
        )?;
        let sdk = told(Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"]))?;
        let executable = contents.join("MacOS/uikit-host");
        told(
            Command::new("xcrun")
                .args(["--sdk", "macosx", "swiftc", "-O"])
                .args(["-target", "arm64-apple-ios26.0-macabi", "-Fsystem"])
                .arg(format!("{sdk}/System/iOSSupport/System/Library/Frameworks"))
                .args(self.uikit_sources()?)
                .arg("-o")
                .arg(&executable),
        )?;
        told(
            Command::new("codesign")
                .args(["--sign", "-", "--force"])
                .arg(&bundle),
        )?;
        Ok(executable)
    }

    /// An executable of AppKit, which needs no bundle: it never becomes an application on screen.
    fn tool(&self) -> Result<PathBuf> {
        let executable = self.repo.join("target/appkit-values/host");
        let mut files = self.swift("appkit-value-host")?;
        files.extend(self.swift("value-shared")?);
        files.extend(self.taken("host-shared", &["Edge", "Mark", "Runs"]));
        files.extend(self.taken("appkit-host", &["Capture", "Facts", "Layers", "Staged"]));
        shown(
            Command::new("xcrun")
                .args(["--sdk", "macosx", "swiftc", "-O"])
                .args(["-target", "arm64-apple-macos26.0"])
                .args(files)
                .arg("-o")
                .arg(&executable),
        )?;
        Ok(executable)
    }

    /// An application of the simulator. The result is its bundle.
    fn phone(&self) -> Result<PathBuf> {
        let bundle = self.repo.join("target/iphone-values/iphone-values.app");
        fs::create_dir_all(&bundle)?;
        fs::copy(
            self.repo.join(SCRIPTS).join("iphone-value-host/Info.plist"),
            bundle.join("Info.plist"),
        )?;
        let mut build = Command::new("xcrun");
        build
            .args(["--sdk", "iphonesimulator", "swiftc", "-Onone", "-j", "2"])
            .args(["-target", "arm64-apple-ios26.0-simulator"])
            .args(self.uikit_sources()?)
            .arg("-o")
            .arg(bundle.join("iphone-values"));
        told_within(&mut build, LONGEST)?;
        let mut sign = Command::new("codesign");
        sign.args(["--sign", "-", "--force"]).arg(&bundle);
        told_within(&mut sign, SHORT)?;
        Ok(bundle)
    }

    fn output(&self, host: Host) -> PathBuf {
        self.repo.join(format!("target/{}-values", host.name()))
    }

    fn draw(&self, host: Host, only: Option<&str>) -> Result<()> {
        let output = self.output(host);
        fs::create_dir_all(output.join("given"))?;
        for (name, picture) in self.pictures.entries() {
            fs::write(output.join(format!("given/{name}.png")), bytes(picture)?)?;
        }
        let cases = &self.cases[host.name()];
        fs::write(output.join("cases.json"), cases.text())?;
        // The hosts write the names of their files behind this.
        let mut args = vec![format!("{}/", output.display())];
        if let Some(only) = only {
            args.extend(["--only".into(), only.into()]);
        }
        match host {
            Host::UiKit => shown(Command::new(self.catalyst()?).args(args)),
            Host::AppKit => shown(Command::new(self.tool()?).args(args)),
            Host::Phone => on_a_phone(&self.phone()?, &args),
        }
    }

    /// The color of the window behind the cases: the corner of a picture in each scene.
    fn window(&self, host: Host) -> Result<Json> {
        let mut colors = obj! {};
        for scene in ["light", "dark"] {
            let shows = |one: &Json| {
                let mut scenes = one["scenes"].items().iter();
                let is_plain = !one.has("scenes") && scene == "light";
                is_plain || scenes.any(|name| name.is(scene))
            };
            let mut cases = self.cases[host.name()].entries().iter();
            if let Some((id, _)) = cases.find(|(_, one)| shows(one)) {
                let file = format!("pictures/{id}-{scene}@2x.png");
                let picture = crate::image::read(&self.output(host).join(file))?;
                let [red, green, blue, ..] = picture.pixels[..] else {
                    return Err(format!("{id}: an empty picture").into());
                };
                colors.set(scene, format!("#{red:02x}{green:02x}{blue:02x}"));
            }
        }
        Ok(colors)
    }

    fn record(&self, host: Host) -> Result<()> {
        let mut cases = obj! {};
        for (id, one) in self.cases[host.name()].entries() {
            let gap = one["gap"].told();
            cases.set(id.as_str(), obj! { "size" => &one["size"], "gap" => gap });
        }
        // The system that drew the last pictures of the host.
        let system = read(&self.output(host).join("system.json"))?;
        let head = obj! {
            "schemaVersion" => 1,
            "source" => format!("Drawn by {}, {}", host.source(), toolchain()?),
            "system" => system,
            "window" => self.window(host)?,
        };
        let file = format!("rules/controls/measured/{}-values.v1.json", host.name());
        fs::write(self.repo.join(file), written(&head, &cases))?;
        Ok(())
    }
}

/// The bytes of a `Buffer` in a reply.
fn bytes(buffer: &Json) -> Result<Vec<u8>> {
    let byte = |value: &Json| {
        let value = value.num().filter(|value| (0.0..=255.0).contains(value));
        value.map(|value| value as u8)
    };
    let bytes: Option<Vec<u8>> = buffer["data"].items().iter().map(byte).collect();
    let bytes = bytes.filter(|bytes| !bytes.is_empty());
    bytes.ok_or_else(|| "a picture without bytes".into())
}

/// One case per line, so a change shows as the lines of the cases it touches.
fn written(head: &Json, cases: &Json) -> String {
    let head = head.indented(2);
    let head = head.strip_suffix("\n}").unwrap_or(&head);
    let line = |(id, one): &(String, Json)| {
        format!("    {}: {}", Json::from(id.as_str()).text(), one.text())
    };
    let lines: Vec<String> = cases.entries().iter().map(line).collect();
    format!(
        "{head},\n  \"cases\": {{\n{}\n  }}\n}}\n",
        lines.join(",\n")
    )
}

fn simctl(args: &[&OsStr], limit: Duration) -> Result<String> {
    told_within(Command::new("xcrun").arg("simctl").args(args), limit)
}

/// Runs the application once, on a simulator of its own that is made without a window and
/// deleted at the end. Mac Catalyst has other materials, another spacing of small letters and
/// whole points for every frame, so only these pictures say what an iPhone does.
fn on_a_phone(bundle: &Path, args: &[String]) -> Result<()> {
    let listed = ["list", "runtimes", "--json"].map(OsStr::new);
    let listed = super::json::parse(&simctl(&listed, SHORT)?)?;
    let is_usable = |one: &&Json| one["platform"].is("iOS") && one["isAvailable"].truthy();
    let runtime = listed["runtimes"].items().iter().rfind(is_usable);
    let runtime = runtime.and_then(|one| one["identifier"].str());
    let runtime = runtime.ok_or("No iOS runtime is installed")?;
    let created = ["create", "dui-iphone-values", PHONE, runtime].map(OsStr::new);
    let device = simctl(&created, SHORT)?;
    let device = OsStr::new(&device);
    let run = || -> Result<()> {
        simctl(
            &[OsStr::new("bootstatus"), device, OsStr::new("-b")],
            LONGEST,
        )?;
        simctl(&[OsStr::new("install"), device, bundle.as_os_str()], SHORT)?;
        let mut launch = vec![OsStr::new("launch"), OsStr::new("--console"), device];
        launch.push(OsStr::new("dui.iphone-values"));
        launch.extend(args.iter().map(OsStr::new));
        eprint!("{}", simctl(&launch, LONGEST)?);
        Ok(())
    };
    let ran = run();
    let stopped = simctl(&[OsStr::new("shutdown"), device], SHORT);
    let deleted = simctl(&[OsStr::new("delete"), device], SHORT);
    ran.and(stopped.map(drop)).and(deleted.map(drop))
}

pub fn run(repo: &Path, args: &[OsString]) -> Result<()> {
    let options = parse(args)?;
    let native = Native::new(repo);
    let folder = format!("{SCRIPTS}/value-cases");
    let none = || Json::Arr(Vec::new());
    let mut found = native.batch(vec![
        call(&format!("{folder}/index.mts#cases"), none()),
        call(&format!("{folder}/pictures.mts#pictures"), none()),
    ])?;
    let drawer = Drawer {
        repo,
        pictures: found.pop().unwrap_or_default(),
        cases: found.pop().unwrap_or_default(),
    };
    let hosts: &[Host] = if options.iphone {
        &[Host::Phone]
    } else {
        &[Host::UiKit, Host::AppKit]
    };
    for &host in hosts {
        if !options.record {
            drawer.draw(host, options.only.as_deref())?;
            let count = drawer.cases[host.name()].entries().len();
            println!("{count} cases of {}", host.name());
        }
        if options.only.is_none() {
            drawer.record(host)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_the_cases_is_never_recorded() {
        let given = |args: &[&str]| parse(&args.iter().map(OsString::from).collect::<Vec<_>>());
        let only = given(&["--iphone", "--only", "a,b"]).expect("options");
        assert_eq!((only.iphone, only.only.as_deref()), (true, Some("a,b")));
        assert_eq!(given(&[]).expect("options"), Options::default());
        for wrong in [
            &["--only"][..],
            &["--only", "--record"],
            &["--only", "a", "--record"],
            &["--phone"],
        ] {
            assert!(given(wrong).is_err(), "{wrong:?}");
        }
    }

    /// The records in the repository have this form, so writing one again changes nothing.
    #[test]
    fn a_record_is_written_as_it_was_read() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rules/controls/measured");
        for host in [Host::UiKit, Host::AppKit, Host::Phone] {
            let file = folder.join(format!("{}-values.v1.json", host.name()));
            let mut head = read(&file).expect("record");
            assert!(
                head["source"]
                    .str()
                    .expect("source")
                    .starts_with(&format!("Drawn by {}, Xcode ", host.source()))
            );
            let cases = head.take("cases");
            assert!(!cases.entries().is_empty());
            let text = fs::read_to_string(&file).expect("record");
            assert_eq!(written(&head, &cases), text, "{}", host.name());
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_command_past_its_time_is_stopped_and_named() {
        let limit = Duration::from_millis(50);
        let error = told_within(Command::new("sleep").arg("60"), limit).expect_err("a limit");
        assert!(
            error
                .to_string()
                .starts_with("\"sleep\" \"60\": stopped after")
        );
        let text = told_within(Command::new("echo").arg(" words "), SHORT);
        assert_eq!(text.expect("a text"), "words");
        assert!(told_within(&mut Command::new("false"), SHORT).is_err());
    }
}
