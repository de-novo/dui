//! Builds the reference hosts of AppKit and UIKit (scripts/platforms/*-host) and draws their cases
//! in an app with a tint of its own. It needs a Mac with Xcode, and for an iPhone the runtime of an
//! iOS simulator, of which no device is started.
use crate::{flat::flat, indented::without, native::Read};
use dui_native_map::foundation::fact::FactValue as F;
use std::{fs, path::Path, thread};

/// What a command says, and whether it came to its end.
pub(crate) struct Said {
    pub out: String,
    pub errors: String,
    pub ended: bool,
}
pub(crate) type Run<'a> = &'a (dyn Fn(&str, &[&str]) -> Read<Said> + Sync);

/// The commands of a Mac, the scripts of the hosts and the folder that takes what they draw.
/// Both folders end with a slash.
#[derive(Clone, Copy)]
pub(crate) struct Mac<'a> {
    pub run: Run<'a>,
    pub scripts: &'a str,
    pub target: &'a str,
}
pub(crate) fn read(path: &str) -> Read<F> {
    let text = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("{path}: {error}"))
}
pub(crate) fn write(path: &str, text: &str) -> Read<()> {
    fs::write(path, text).map_err(|error| format!("{path}: {error}"))
}
pub(crate) fn folder(path: &str) -> Read<()> {
    fs::create_dir_all(path).map_err(|error| format!("{path}: {error}"))
}
fn emptied(path: &str) -> Read<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!("{path}: {error}"))
        }
        Ok(()) | Err(_) => Ok(()),
    }
}
/// The names of the files in a folder in their order.
fn names(path: &str) -> Read<Vec<String>> {
    let files = fs::read_dir(path).map_err(|error| format!("{path}: {error}"))?;
    let names = files.filter_map(|file| file.ok()?.file_name().into_string().ok());
    let mut names: Vec<_> = names.collect();
    names.sort();
    Ok(names)
}
fn is_empty_box(value: &F) -> bool {
    let is_zero = |side| value.at(side).number() == Some(0.);
    is_zero("width") && is_zero("height")
}
/// Leaves out the names of pictures, empty boxes and empty records.
fn pruned(record: &F) -> F {
    let is_kept = |(name, value): &&(String, F)| {
        let is_empty = value.is_object() && value.pairs().is_empty();
        !name.starts_with("picture@") && !is_empty_box(value) && !is_empty
    };
    let kept = record.pairs().iter().filter(is_kept).map(|(name, value)| {
        let value = match value.is_object() {
            true => pruned(value),
            false => value.clone(),
        };
        (name.clone(), value)
    });
    F::Record(kept.collect())
}
/// A case as the measured files have it: without what a reader finds elsewhere, and without the
/// ink of a scene that is that of the light one.
fn compact(one: &F) -> Read<F> {
    let scenes = one.at("scenes");
    let ink = |scene: &F| scene.field("ink").map(|ink| flat(ink, "")).transpose();
    let light = ink(scenes.field("light").ok_or("a case has no light scene")?)?;
    let mut kept = F::object([]);
    for (name, scene) in scenes.pairs() {
        let has_own_ink = name == "light" || ink(scene)? != light;
        let mut facts = F::object([]);
        if let Some(own) = scene.field("ink").filter(|_| has_own_ink) {
            facts.put("ink", own.clone());
        }
        for (name, value) in without(scene, &["ink"]).pairs() {
            facts.put(name, value.clone());
        }
        let facts = pruned(&facts);
        // A scene without ink of its own that is not like the light one stays, if only as empty.
        if has_own_ink || !facts.pairs().is_empty() {
            kept.put(name, facts);
        }
    }
    let mut case = pruned(&without(one, &["id", "scenes"]));
    case.put("scenes", kept);
    Ok(case)
}
fn cases<'a>(all: impl IntoIterator<Item = (&'a str, &'a F)>) -> Read<F> {
    let mut cases = F::object([]);
    for (id, one) in all {
        cases.put(id, compact(one).map_err(|error| format!("{id}: {error}"))?);
    }
    Ok(cases)
}
/// `facts` with these cases, and the same in the file that the comparison of pictures reads.
fn kept(mut facts: F, cases: F, file: Option<String>) -> Read<F> {
    facts.put("cases", cases);
    if let Some(file) = file {
        write(&file, &flat(&facts, "")?)?;
    }
    Ok(facts)
}
/// Runs `one` for each share of the work at once.
fn at_once<T: Send, S: Sync>(
    shares: &[S],
    one: impl Fn(usize, &S) -> Read<T> + Sync,
) -> Read<Vec<T>> {
    let one = &one;
    thread::scope(|scope| {
        let shares = shares.iter().enumerate();
        let runs = shares.map(|(at, share)| scope.spawn(move || one(at, share)));
        let runs: Vec<_> = runs.collect();
        let lost = |_| Err("a run of the host was lost".to_owned());
        runs.into_iter()
            .map(|run| run.join().unwrap_or_else(lost))
            .collect()
    })
}
/// Which cases to draw, and with which tint. All of them stay for the comparison of pictures.
#[derive(Clone, Copy)]
pub(crate) struct Drawing<'a> {
    pub tint: &'a str,
    pub only: Option<&'a [&'a str]>,
}
/// The first tint, whose pictures lie in the folder itself and not in one with its name.
pub(crate) const FIRST: &str = "#2e7d32";

const ACCENT_APP: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.dui.appkit-host</string>
<key>CFBundleExecutable</key><string>appkit-host</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSAccentColorName</key><string>Accent</string>
<key>LSUIElement</key><true/>
</dict></plist>
"#;
/// The kinds that open a window, which a bundled host must not, and text, which AppKit does not
/// draw in a transparent window. The actions of a swiped row do not follow the accent, and AppKit
/// opens them too late on a busy machine. All of these keep the colors of the usual run.
const LEFT_OUT: &str =
    "menu,popover,suggestion-list,alert-dialog,font-picker,status-item,text-area,swipe-actions";
/// Processes that draw at once, each its share of the cases.
const PARTS: usize = 4;

impl Mac<'_> {
    /// What a command says that has to come to its end.
    fn done(&self, command: &str, args: &[&str]) -> Read<String> {
        let said = (self.run)(command, args)?;
        match said.ended {
            true => Ok(said.out),
            false => Err(format!("{command} {}: {}", args.join(" "), said.errors)),
        }
    }
    fn folder_of(&self, host: &str, tint: &str) -> String {
        let own = match tint == FIRST {
            true => String::new(),
            false => format!("{}/", &tint[1..]),
        };
        format!("{}{host}-seeded/{own}", self.target)
    }
    /// The Swift files of a host and the code the hosts share.
    fn sources(&self, host: &str) -> Read<Vec<String>> {
        let mut sources = Vec::new();
        for folder in [host, "host-shared"] {
            let folder = format!("{}{folder}/", self.scripts);
            let names = names(&folder)?.into_iter();
            let swift = names.filter(|name| name.ends_with(".swift"));
            sources.extend(swift.map(|name| format!("{folder}{name}")));
        }
        Ok(sources)
    }
    fn swiftc(&self, sdk: &str, options: &[&str], host: &str, executable: &str) -> Read<()> {
        let sources = self.sources(host)?;
        let mut args = vec!["--sdk", sdk, "swiftc"];
        args.extend(options);
        args.extend(sources.iter().map(String::as_str));
        args.extend(["-o", executable]);
        self.done("xcrun", &args).map(drop)
    }
    /// The versions of the tools that a host was built with.
    pub fn toolchain(&self) -> Read<String> {
        let sdk = self.done("xcrun", &["--sdk", "macosx", "--show-sdk-version"])?;
        let xcode = self.done("xcodebuild", &["-version"])?;
        let xcode = xcode.trim().replace('\n', " ");
        Ok(format!("{xcode}, macOS SDK {}", sdk.trim()))
    }

    pub fn appkit_host(&self) -> Read<String> {
        folder(&format!("{}appkit-host", self.target))?;
        let executable = format!("{}appkit-host/appkit-host", self.target);
        let options = ["-O", "-target", "arm64-apple-macos26.0"];
        self.swiftc("macosx", &options, "appkit-host", &executable)?;
        Ok(executable)
    }
    /// The AppKit host as an app with this accent color; returns its executable.
    fn accent_app(&self, host: &str, tint: &str) -> Read<String> {
        let target = self.folder_of("appkit-host", FIRST);
        let app = format!("{target}appkit-host.app");
        let (contents, catalog) = (
            format!("{app}/Contents"),
            format!("{target}Colors.xcassets"),
        );
        let (resources, accent) = (
            format!("{contents}/Resources"),
            format!("{catalog}/Accent.colorset"),
        );
        for path in [&format!("{contents}/MacOS"), &resources, &accent] {
            folder(path)?;
        }
        let info = r#""info":{"author":"xcode","version":1}"#;
        let [red, green, blue] = [1, 3, 5].map(|at| format!("0x{}", &tint[at..at + 2]));
        let color = format!(
            r#"{{"color-space":"srgb","components":{{"red":"{red}","green":"{green}","blue":"{blue}","alpha":"1.000"}}}}"#
        );
        write(&format!("{catalog}/Contents.json"), &format!("{{{info}}}"))?;
        write(
            &format!("{accent}/Contents.json"),
            &format!(r#"{{{info},"colors":[{{"idiom":"universal","color":{color}}}]}}"#),
        )?;
        let compile = [
            "actool",
            &catalog,
            "--compile",
            &resources,
            "--platform",
            "macosx",
        ];
        let lowest = ["--minimum-deployment-target", "26.0"];
        self.done("xcrun", &[&compile[..], &lowest].concat())?;
        write(&format!("{contents}/Info.plist"), ACCENT_APP)?;
        let executable = format!("{contents}/MacOS/appkit-host");
        fs::copy(host, &executable).map_err(|error| format!("{host}: {error}"))?;
        self.done("codesign", &["--sign", "-", "--force", &app])?;
        Ok(executable)
    }
    /// The facts of the cases that AppKit draws with an accent color.
    pub fn appkit(&self, host: &str, Drawing { tint, only }: Drawing, reuse: bool) -> Read<F> {
        let target = self.folder_of("appkit-host", tint);
        let file = format!("{target}measured.v1.json");
        if only.is_none() && reuse {
            return read(&file);
        }
        folder(&target)?;
        let executable = self.accent_app(host, tint)?;
        let names = only.map(|only| only.join(","));
        let parts = at_once(&[(); PARTS], |index, ()| {
            let part = format!("{index}/{PARTS}");
            let mut args = vec![
                &*target, "--scales", "2", "--skip", LEFT_OUT, "--part", &part,
            ];
            args.extend(names.iter().flat_map(|names| ["--only", names]));
            self.done(&executable, &args)?;
            read(&format!("{target}facts-{index}.json"))
        })?;
        // The host lists its cases by their place among all.
        let mut all = Vec::new();
        for one in parts.iter().flat_map(|part| part.at("cases").items()) {
            let id = one.string("id").ok_or("a case has no id")?;
            let at = one
                .at("at")
                .number()
                .ok_or_else(|| format!("{id} has no place"))?;
            all.push((at, id, without(one, &["at"])));
        }
        all.sort_by(|(one, ..), (other, ..)| one.total_cmp(other));
        let cases = cases(all.iter().map(|(_, id, one)| (*id, one)))?;
        kept(parts[0].clone(), cases, only.is_none().then_some(file))
    }

    /// The UIKit host as a Mac Catalyst app; returns its executable.
    pub fn catalyst_host(&self) -> Read<String> {
        let contents = format!("{}uikit-host/uikit-host.app/Contents", self.target);
        folder(&format!("{contents}/MacOS"))?;
        let info = format!("{}uikit-host/Info.plist", self.scripts);
        fs::copy(&info, format!("{contents}/Info.plist"))
            .map_err(|error| format!("{info}: {error}"))?;
        let sdk = self.done("xcrun", &["--sdk", "macosx", "--show-sdk-path"])?;
        let frameworks = format!("{}/System/iOSSupport/System/Library/Frameworks", sdk.trim());
        let options = [
            "-O",
            "-target",
            "arm64-apple-ios26.0-macabi",
            "-Fsystem",
            &frameworks,
        ];
        let executable = format!("{contents}/MacOS/uikit-host");
        self.swiftc("macosx", &options, "uikit-host", &executable)?;
        let app = contents.trim_end_matches("/Contents");
        self.done("codesign", &["--sign", "-", "--force", app])?;
        Ok(executable)
    }
    /// The facts of the cases that Mac Catalyst draws with a tint.
    pub fn catalyst(&self, host: &str, Drawing { tint, only }: Drawing) -> Read<F> {
        let target = self.folder_of("uikit-host", tint);
        folder(&target)?;
        let scales = if only.is_some() { "2" } else { "1,2" };
        let names = only.map(|only| only.join(","));
        let mut args = vec![&*target, "--scales", scales, "--tint", tint];
        args.extend(names.iter().flat_map(|names| ["--only", names]));
        self.done(host, &args)?;
        let facts = read(&format!("{target}facts.json"))?;
        let all = facts.at("cases").pairs().iter();
        let cases = cases(all.map(|(id, one)| (id.as_str(), one)))?;
        let file = only.is_none().then(|| format!("{target}measured.v1.json"));
        kept(facts, cases, file)
    }

    /// The UIKit host built for an iPhone whose runtime is installed.
    pub fn phone_host(&self) -> Read<Phone> {
        let list = ["simctl", "list", "devices", "available", "--json"];
        let list = self.done("xcrun", &list)?;
        let list: F = serde_json::from_str(&list).map_err(|error| format!("simctl: {error}"))?;
        let runtimes = list.at("devices").pairs().iter();
        let mut devices = runtimes
            .filter(|(runtime, _)| runtime.contains("iOS"))
            .flat_map(|(_, devices)| devices.items());
        let phone = devices.find(|one| {
            let name = one.string("name");
            name.is_some_and(|name| name.starts_with("iPhone"))
        });
        let device = phone.and_then(|phone| phone.string("udid"));
        let device = device.ok_or("no iPhone simulator is installed")?.to_owned();
        folder(&format!("{}uikit-phone", self.target))?;
        let executable = format!("{}uikit-phone/uikit-host", self.target);
        let options = [
            "-Onone",
            "-j",
            "2",
            "-target",
            "arm64-apple-ios26.0-simulator",
        ];
        self.swiftc("iphonesimulator", &options, "uikit-host", &executable)?;
        Ok(Phone { device, executable })
    }
    /// Runs the host alone in the files of a simulator.
    fn alone(&self, phone: &Phone, args: &[&str]) -> Read<Said> {
        let spawn = [
            "simctl",
            "spawn",
            "--standalone",
            &phone.device,
            &phone.executable,
        ];
        (self.run)("xcrun", &[&spawn[..], args].concat())
    }
    /// The facts of some cases, and the names of those that stopped the host twice: some stop it only
    /// now and then. The host goes through them in its own order, so after a stop it goes on with
    /// the last it began, or with the ones behind it.
    fn answered(&self, phone: &Phone, target: &str, names: &[&str], tint: &str) -> Read<Answered> {
        let (mut stopped, mut unanswered) = (Vec::new(), Vec::new());
        emptied(target)?;
        let mut left = names;
        while !left.is_empty() {
            let cases = left.join(",");
            let args = [target, "--scales", "3", "--cases", &cases, "--tint", tint];
            let said = self.alone(phone, &args)?;
            if said.ended {
                break;
            }
            let last = said
                .errors
                .lines()
                .rev()
                .find_map(|line| line.strip_prefix("case "));
            let last = last.ok_or_else(|| {
                let from = said.errors.len().saturating_sub(400);
                let end = said.errors.get(from..).unwrap_or(&said.errors);
                format!("the host did not start: {end}")
            })?;
            let at = left.iter().position(|name| *name == last);
            let at = at.ok_or_else(|| format!("the host began {last}, which was not asked"))?;
            let is_second = stopped.contains(&left[at]);
            if is_second {
                unanswered.push(left[at].to_owned());
            }
            stopped.push(left[at]);
            left = &left[at + usize::from(is_second)..];
        }
        let file = format!("{target}/cases.jsonl");
        let text = fs::read_to_string(&file).map_err(|error| format!("{file}: {error}"))?;
        // A case that was drawn twice counts as it was drawn last.
        let mut told = F::object([]);
        for line in text.trim().lines() {
            let one: F = serde_json::from_str(line).map_err(|error| format!("{file}: {error}"))?;
            let named = one.string("name").zip(one.string("id"));
            let (name, id) = named.ok_or_else(|| format!("{file} has a case without a name"))?;
            if !unanswered.iter().any(|one| one == name) {
                told.put(&format!("{name} {id}"), one.clone());
            }
        }
        let cases = told.pairs().iter().map(|(_, one)| one.clone()).collect();
        Ok(Answered { cases, unanswered })
    }
    /// The facts of the cases that an iPhone draws with a tint. The pictures come to stand in one
    /// folder.
    pub fn phone(&self, phone: &Phone, Drawing { tint, only }: Drawing) -> Read<F> {
        let target = self.folder_of("uikit-phone", tint);
        let listed = self.alone(phone, &["--list"])?.out;
        let listed: Vec<_> = listed.trim().lines().collect();
        let is_asked =
            |name: &&&str| only.is_none_or(|only| only.iter().any(|part| name.contains(part)));
        let mut shares = vec![Vec::new(); PARTS];
        for (at, name) in listed.iter().filter(is_asked).enumerate() {
            shares[at % PARTS].push(*name);
        }
        shares.retain(|share| !share.is_empty());
        folder(&target)?;
        let part = |at: usize| format!("{target}part-{at}");
        let parts = at_once(&shares, |at, share| {
            self.answered(phone, &part(at), share, tint)
        })?;
        let pictures = format!("{target}pictures");
        emptied(&pictures)?;
        folder(&pictures)?;
        for at in 0..parts.len() {
            let from = format!("{}/pictures", part(at));
            for name in names(&from)? {
                fs::rename(format!("{from}/{name}"), format!("{pictures}/{name}"))
                    .map_err(|error| format!("{from}/{name}: {error}"))?;
            }
        }
        // What the host says of the system, which is no case.
        let general = format!("{target}general");
        self.alone(
            phone,
            &[&general, "--scales", "3", "--cases", "none", "--tint", tint],
        )?;
        let general = read(&format!("{general}/facts.json"))?;
        let mut found: Vec<_> = parts.iter().flat_map(|part| &part.cases).collect();
        found.sort_by_key(|one| {
            listed
                .iter()
                .position(|name| one.string("name") == Some(name))
        });
        let found = found.into_iter();
        let cases = cases(found.filter_map(|one| Some((one.string("id")?, one.at("facts")))))?;
        let mut unanswered: Vec<_> = parts.into_iter().flat_map(|part| part.unanswered).collect();
        unanswered.sort();
        let facts = F::object([
            ("system", general.at("system").clone()),
            ("colors", general.at("colors").clone()),
            (
                "unanswered",
                F::List(unanswered.into_iter().map(F::Text).collect()),
            ),
        ]);
        let file = only.is_none().then(|| format!("{target}measured.v1.json"));
        kept(facts, cases, file)
    }
}
pub(crate) struct Phone {
    device: String,
    executable: String,
}
struct Answered {
    cases: Vec<F>,
    unanswered: Vec<String>,
}
/// Runs a command of this machine.
pub(crate) fn run(command: &str, args: &[&str]) -> Read<Said> {
    let said = std::process::Command::new(Path::new(command))
        .args(args)
        .output();
    let said = said.map_err(|error| format!("{command}: {error}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ok(Said {
        out: text(&said.stdout),
        errors: text(&said.stderr),
        ended: said.status.success(),
    })
}

#[cfg(test)]
#[path = "hosts_tests.rs"]
mod tests;
