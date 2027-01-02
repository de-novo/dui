//! Measures the controls of the Flutter host, or its style cases, and compares them with the
//! record or writes it.
//!
//! `--styles` draws the cases of test/styles.dart, each of which sets a style value through
//! Flutter's own API. `--seed #2e7d32` draws the cases in an app whose color scheme Flutter makes
//! from that color: its pictures and facts stay in a folder of their own, for gpui-pictures
//! platform with the same option, and nothing is recorded. `DUI_FLUTTER_KINDS=slider,avatar` draws
//! the cases of these kinds alone and keeps the others as they are, for work on one look. A
//! complete run follows before the record is committed.
use crate::{
    host::{Sdk, copy_package, said},
    record::{self, Part},
};
use dui_native_map::foundation::fact::FactValue as F;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// The picture that a style case shows, one color in each quarter.
const PICTURE: &str = "scripts/platforms/android-host/app/res/drawable-nodpi/quarters.png";

#[derive(Default)]
struct Options {
    styles: bool,
    write: bool,
    seed: Option<String>,
}

impl Options {
    fn of(mut args: impl Iterator<Item = String>) -> Result<Self, String> {
        let mut options = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--styles" => options.styles = true,
                "--write" => options.write = true,
                "--seed" => options.seed = Some(args.next().ok_or("--seed needs a color")?),
                _ => return Err(format!("unknown option: {arg}")),
            }
        }
        Ok(options)
    }
}

/// Removes the pictures of the looks that the host is about to draw.
fn emptied(folder: &Path, look: Option<&str>) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name();
        if look.is_none_or(|look| name.to_string_lossy().contains(&format!("-{look}"))) {
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
    }
    Ok(())
}

/// Where `pub get` put a package. The URI is absolute, or relative to the file that says so.
fn package_folder(package: &Path, name: &str) -> Result<PathBuf, String> {
    let config = package.join(".dart_tool");
    let bytes = fs::read(config.join("package_config.json")).map_err(said)?;
    let said: serde_json::Value = serde_json::from_slice(&bytes).map_err(said)?;
    let mut packages = said["packages"].as_array().into_iter().flatten();
    let uri = packages.find(|one| one["name"] == name);
    let uri = uri.and_then(|one| one["rootUri"].as_str());
    let uri = uri.ok_or_else(|| format!("pub get did not get {name}"))?;
    Ok(config.join(unescaped(uri.strip_prefix("file://").unwrap_or(uri))?))
}

/// The path that a URI writes with `%20` for a space and the like.
fn unescaped(uri: &str) -> Result<String, String> {
    let mut parts = uri.split('%');
    let mut bytes = parts.next().unwrap_or("").as_bytes().to_vec();
    for part in parts {
        let digits = part.get(..2).unwrap_or(part);
        let byte = u8::from_str_radix(digits, 16).map_err(|_| format!("{uri}: %{digits}"))?;
        bytes.push(byte);
        bytes.extend(part.bytes().skip(2));
    }
    String::from_utf8(bytes).map_err(said)
}

/// Draws the cases and returns what the host wrote about them.
fn measure(sdk: &Sdk, package: &Path, options: &Options, part: &Part) -> Result<F, String> {
    let target = package.parent().ok_or("the package has no folder")?;
    let out = if options.styles {
        target.join("styles")
    } else {
        target.to_owned()
    };
    if part.kinds.is_none() {
        emptied(&out.join("pictures"), part.look).map_err(said)?;
    }
    // A test that the host no longer has would still run.
    fs::remove_dir_all(package.join("test")).map_err(said)?;
    copy_package(package).map_err(said)?;
    fs::copy(PICTURE, package.join("quarters.png")).map_err(said)?;
    let mut test = sdk.test(package, "host_test.dart");
    test.env("DUI_FLUTTER_OUT", &out)
        .env("DUI_FLUTTER_FONTS", sdk.fonts())
        .env(
            "DUI_CUPERTINO_ICONS",
            package_folder(package, "cupertino_icons")?.join("assets"),
        );
    if let Some(seed) = &options.seed {
        test.env("DUI_FLUTTER_SEED", seed);
    }
    if options.styles {
        test.env("DUI_FLUTTER_STYLES", "1");
    }
    if let Some(look) = part.look {
        test.env("DUI_FLUTTER_LOOKS", look);
    }
    let status = test.status().map_err(said)?;
    if !status.success() {
        return Err(format!("flutter test exited with {status}"));
    }
    parsed(&out.join("facts.json"))
}

fn parsed(path: &Path) -> Result<F, String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()))
}

/// Whether the measured cases are those of the record, or are written to it.
pub fn run(args: impl Iterator<Item = String>) -> Result<bool, String> {
    let options = Options::of(args)?;
    let (name, output) = if options.styles {
        ("flutter styles", "flutter-styles")
    } else {
        ("flutter", "flutter")
    };
    let output = PathBuf::from(format!("rules/controls/measured/{output}.v1.json"));
    // The controls of iOS write in Apple's own font, which only a Mac has: elsewhere their
    // recorded cases and pictures stay, and the host draws the Material ones.
    let mac = Path::new("/System/Library/Fonts/SFNS.ttf").exists();
    let kinds = env::var("DUI_FLUTTER_KINDS").ok();
    let part = Part {
        kinds: kinds.map(|kinds| kinds.split(',').map(str::to_owned).collect()),
        look: (!options.styles && !mac).then_some("material3"),
    };
    let sdk = Sdk::named()?;
    if part.look.is_some() {
        println!("no San Francisco on this machine: the cupertino cases stay as recorded");
    }
    let folder = if options.seed.is_some() {
        "flutter-host-seeded"
    } else {
        "flutter-host"
    };
    let package = sdk.packaged(folder)?;
    let facts = measure(&sdk, &package, &options, &part)?;
    let mut cases = record::compact(facts.field("cases").unwrap_or(&F::Null))?;
    if options.seed.is_none() {
        cases = part.merged(&parsed(&output)?, cases);
    }
    // The windows the cases stand on, and the colors of the Material theme and of iOS by name.
    let named: &[_] = if options.styles && options.seed.is_none() {
        &["colors"]
    } else {
        &["cupertinoColors", "materialColors", "colors"]
    };
    let count = cases.len();
    let document = record::document(&sdk.source()?, &facts, named, cases)?;
    if options.seed.is_some() {
        let folder = package.parent().ok_or("the package has no folder")?;
        let folder = folder.join(if options.styles { "styles" } else { "" });
        let text = record::line(&F::Record(document));
        fs::write(folder.join("measured.v1.json"), text).map_err(said)?;
        return Ok(true);
    }
    let text = record::text(document);
    if options.write {
        fs::write(&output, text).map_err(said)?;
        println!("wrote {count} cases");
        return Ok(true);
    }
    let same = fs::read_to_string(&output).map_err(said)? == text;
    let found = if same {
        "same as recorded"
    } else {
        "differ from the recorded file"
    };
    println!("{name} controls: {found}");
    Ok(same)
}
