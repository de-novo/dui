//! Small recorders of Apple's own frameworks. Each builds one Swift file from scripts/platforms
//! with Xcode, runs it and writes what it prints. They need a Mac, start no simulator and show
//! no window. Run from the workspace root:
//!
//!   cargo run --locked -p dui-check --example motion-host -- record NAME [--write]
//!
//! Without `--write` a recorder only counts its cases. `appkit-frames` always writes, and
//! `uikit-names` compares UIKit with rules/input/content.v1.json and writes nothing.
use super::json::{self, Json, obj};
use super::{Fields, Path, PathBuf, Result, apple, run};
use regex::Regex;
use serde_json::value::RawValue;
use std::{
    collections::BTreeSet,
    fs,
    process::{Command, Stdio},
};

const MAC: &str = "arm64-apple-macos26.0";
const CATALYST: &str = "arm64-apple-ios26.0-macabi";

/// What a command prints. Its messages stay visible, and a failure is an error.
fn printed(cmd: &mut Command) -> Result<Vec<u8>> {
    let output = cmd.stderr(Stdio::inherit()).output()?;
    if !output.status.success() {
        return Err(format!("{:?} exited with {}", cmd.get_program(), output.status).into());
    }
    Ok(output.stdout)
}
fn line(cmd: &mut Command) -> Result<String> {
    Ok(String::from_utf8(printed(cmd)?)?.trim().to_owned())
}
fn xcrun(args: &[&str]) -> Command {
    let mut cmd = Command::new("xcrun");
    cmd.args(args);
    cmd
}
fn source(root: &Path, name: &str) -> PathBuf {
    root.join("scripts/platforms").join(format!("{name}.swift"))
}

/// Builds one Swift file as a signed Mac Catalyst app and returns its executable.
fn catalyst(root: &Path, bundle: &Path, name: &str, optimized: bool) -> Result<PathBuf> {
    let contents = bundle.join("Contents");
    fs::create_dir_all(contents.join("MacOS"))?;
    fs::copy(
        root.join("scripts/platforms/uikit-host/Info.plist"),
        contents.join("Info.plist"),
    )?;
    let sdk = line(&mut xcrun(&["--sdk", "macosx", "--show-sdk-path"]))?;
    let executable = contents.join("MacOS/uikit-host");
    let mut build = xcrun(&["--sdk", "macosx", "swiftc"]);
    if optimized {
        build.arg("-O");
    }
    build
        .args(["-target", CATALYST, "-Fsystem"])
        .arg(format!("{sdk}/System/iOSSupport/System/Library/Frameworks"))
        .arg(source(root, name))
        .arg("-o")
        .arg(&executable);
    printed(&mut build)?;
    printed(
        Command::new("codesign")
            .args(["--sign", "-", "--force"])
            .arg(bundle),
    )?;
    Ok(executable)
}
fn catalyst_facts(root: &Path, name: &str) -> Result<Json> {
    let bundle = root.join("target/uikit-host").join(format!("{name}.app"));
    json::parse(&printed(&mut Command::new(catalyst(
        root, &bundle, name, true,
    )?))?)
}
/// The versions of the tools that a Catalyst host was built with.
fn toolchain() -> Result<String> {
    let sdk = line(&mut xcrun(&["--sdk", "macosx", "--show-sdk-version"]))?;
    let xcode = line(Command::new("xcodebuild").arg("-version"))?.replace('\n', " ");
    Ok(format!("{xcode}, macOS SDK {sdk}"))
}
/// What a plain Mac program prints, and the version of the SDK that built it.
fn mac_facts(root: &Path, name: &str, sdk: &[&str]) -> Result<(Json, String)> {
    let folder = tempfile::Builder::new().prefix(name).tempdir()?;
    let binary = folder.path().join("tool");
    printed(
        xcrun(sdk)
            .arg("swiftc")
            .args(
                (!sdk.is_empty())
                    .then_some(["-target", MAC])
                    .iter()
                    .flatten(),
            )
            .arg(source(root, name))
            .arg("-o")
            .arg(&binary),
    )?;
    let facts = json::parse(&printed(&mut Command::new(binary))?)?;
    Ok((facts, line(xcrun(sdk).arg("--show-sdk-version"))?))
}

/// The items of a list that a host must give.
fn listed<'a>(facts: &'a Json, name: &str) -> Result<&'a [Json]> {
    facts
        .arr()
        .ok_or_else(|| format!("the host gave no {name}").into())
}
fn raw(value: &Json) -> Result<Box<RawValue>> {
    Ok(RawValue::from_string(value.text())?)
}
/// A fixture with one measured row on each line.
fn rows(source: &str, facts: &[Json], more: &[(&str, &Json)]) -> Result<String> {
    let facts = Json::Arr(facts.to_vec());
    let groups = Fields(vec![("rows".into(), raw(&facts)?)]);
    let more = more
        .iter()
        .map(|(name, value)| Ok(((*name).to_owned(), raw(value)?)));
    let more = Fields(more.collect::<Result<_>>()?);
    apple::rows(raw(&source.into())?, groups, more)
}
/// An indented fixture with one case on each line.
fn cases(source: &str, more: &[(&str, &Json)], cases: &[Json]) -> String {
    let more = more
        .iter()
        .map(|(name, value)| format!("  \"{name}\": {},\n", value.text()));
    let lines = cases.iter().map(|one| format!("    {}", one.text()));
    format!(
        "{{\n  \"source\": {},\n{}  \"cases\": [\n{}\n  ]\n}}\n",
        Json::from(source).text(),
        more.collect::<String>(),
        lines.collect::<Vec<_>>().join(",\n")
    )
}

/// A file to write and what to say about it.
struct Recorded {
    file: &'static str,
    text: String,
    says: String,
}

fn copy_delay(facts: &Json, toolchain: &str) -> Result<Recorded> {
    let found = listed(&facts["rows"], "rows")?;
    let source = format!(
        "Measured by scripts/platforms/copy-delay.swift under Mac Catalyst, {toolchain}. A square fades from 0.2 to 0.8 in a second and shows wholly without the animation. at: the share of each copy that shows, at each of the times in ms after the animation begins."
    );
    Ok(Recorded {
        file: "fixtures/native-motion/copy-delay.json",
        text: rows(&source, found, &[("times", &facts["times"])])?,
        says: format!("{} cases", found.len()),
    })
}
fn tile_fade(facts: &Json, toolchain: &str) -> Result<Recorded> {
    let found = listed(facts, "rows")?;
    let source = format!(
        "Measured by scripts/platforms/tile-fade.swift under Mac Catalyst, {toolchain}. at: seconds since the first look, and the share of the tile that shows."
    );
    Ok(Recorded {
        file: "fixtures/native-motion/tile-fade.json",
        text: rows(&source, found, &[])?,
        says: format!("{} cases", found.len()),
    })
}
fn glass_joins(facts: &Json, toolchain: &str) -> Result<Recorded> {
    let found = listed(facts, "cases")?;
    let source = format!(
        "Measured by scripts/platforms/glass-joins.swift under Mac Catalyst, {toolchain}. pieces: x y width height radius; outline: x and the first y of the glass, in points."
    );
    Ok(Recorded {
        file: "fixtures/native-glass/joins.json",
        text: cases(&source, &[], found),
        says: format!("{} cases", found.len()),
    })
}
fn continuous_corners(facts: &Json, sdk: &str) -> Result<Recorded> {
    let found = listed(&facts["cases"], "cases")?;
    let expansion = &facts["expansion"];
    let source = format!(
        "Path of RoundedRectangle and UnevenRoundedRectangle with style .continuous, recorded by scripts/platforms/continuous-corners.swift, macOS SDK {sdk}. radii: across and down from the top left corner on, clockwise; topLeft, topRight: three cubic curves from the vertical side on, in points. expansion: CALayer.cornerCurveExpansionFactor(.continuous)."
    );
    Ok(Recorded {
        file: "fixtures/native-corners/continuous.json",
        text: cases(&source, &[("expansion", expansion)], found),
        says: format!("{} cases, {} radii", found.len(), expansion.text()),
    })
}
fn swiftui_shapes(facts: &Json, sdk: &str) -> Result<Recorded> {
    let found = listed(&facts["cases"], "cases")?;
    let source = format!(
        "Path of composed SwiftUI shapes in a box, recorded by scripts/platforms/swiftui-shapes.swift, macOS SDK {sdk}. path: the kind of each segment, then its handles and its end, in points."
    );
    Ok(Recorded {
        file: "fixtures/native-corners/swiftui-shapes.json",
        text: cases(&source, &[], found),
        says: format!("{} cases", found.len()),
    })
}

const FRAMES: &str = "fixtures/native-layouts/appkit-compositional.json";
/// The layouts as the host takes them, with the kinds of supplementary view that they name.
fn asked(fixture: &Json) -> Result<Json> {
    let cases = &fixture["cases"];
    let named = Regex::new(r#""elementKind":"([^"]+)""#)?;
    let mut seen = BTreeSet::new();
    let text = cases.text();
    let kinds: Vec<_> = named
        .captures_iter(&text)
        .map(|found| found[1].to_owned())
        .filter(|kind| seen.insert(kind.clone()))
        .collect();
    Ok(obj! {"view" => &fixture["view"], "kinds" => kinds, "cases" => cases})
}
/// The fixture with the frames that the host answered.
fn framed(fixture: &Json, frames: &Json) -> String {
    let head = fixture.entries().iter().filter(|(name, _)| name != "cases");
    let head = head.map(|(name, value)| {
        let name = Json::from(name.as_str());
        format!("  {}: {},", name.text(), value.text())
    });
    let lines = fixture["cases"].entries().iter().map(|(name, one)| {
        let mut one = one.clone();
        one.set("frames", &frames[name.as_str()]);
        format!("    {}: {}", Json::from(name.as_str()).text(), one.text())
    });
    format!(
        "{{\n{}\n  \"cases\": {{\n{}\n  }}\n}}\n",
        head.collect::<Vec<_>>().join("\n"),
        lines.collect::<Vec<_>>().join(",\n")
    )
}
/// Asks AppKit for the frames of the recorded layouts and writes them beside the layouts.
fn appkit_frames(root: &Path) -> Result<()> {
    let fixture = json::parse(&fs::read(root.join(FRAMES))?)?;
    let folder = tempfile::Builder::new().prefix("appkit-frames").tempdir()?;
    let [input, output, tool] =
        ["cases.json", "frames.json", "frames"].map(|name| folder.path().join(name));
    fs::write(&input, asked(&fixture)?.text())?;
    run(xcrun(&["--sdk", "macosx", "swiftc", "-target", MAC])
        .arg(source(root, "appkit-frames"))
        .arg("-o")
        .arg(&tool))?;
    run(Command::new(tool).arg(input).arg(&output))?;
    let frames = json::parse(&fs::read(output)?)?;
    if !frames.is_object() {
        return Err("the host gave no frames".into());
    }
    fs::write(root.join(FRAMES), framed(&fixture, &frames))?;
    Ok(())
}

fn symbol(item: &Json) -> Json {
    item["arguments"]["systemName"].clone()
}
/// An entry of the content table in the words of the host. The look draws the chevron of a row.
fn entry(one: &Json) -> Json {
    let mut out = Json::Obj(Vec::new());
    if one["label"].truthy() {
        out.set("label", &one["label"]);
    }
    let mut symbols = vec![symbol(&one["icon"]), symbol(&one["trailing"])];
    if one["numbers"]["chevron"].truthy() {
        symbols.push("chevron.forward".into());
    }
    symbols.retain(Json::truthy);
    out.set("symbols", symbols);
    out
}
fn same(place: &str, table: &Json, shown: &Json) -> Result<()> {
    if table == shown {
        return Ok(());
    }
    let (table, shown) = (table.text(), shown.text());
    Err(format!("{place}: the table says {table}, and UIKit shows {shown}").into())
}
/// What the table says UIKit's own names show, against what UIKit shows for them.
fn names(tables: &Json, shown: &Json) -> Result<()> {
    let ios = &tables["platforms"]["ios"];
    let (entries, types) = (&ios["entries"], &ios["types"]);
    let all = |table: &str| {
        let mut out = Json::Obj(Vec::new());
        for (name, one) in entries[table].entries() {
            out.set(name.as_str(), entry(one));
        }
        out
    };
    let symbols = |items: &Json, owner: &str| -> Result<Vec<Json>> {
        let items = items.arr();
        let items = items.ok_or_else(|| format!("the table has no content for {owner}"))?;
        Ok(items.iter().map(symbol).collect())
    };
    same("tabBarItem", &all("tabBarItem"), &shown["tabBarItem"])?;
    let search = &types["UIKit.UISearchTab"]["$content"];
    let search = obj! {
        "label" => &search["label"][0],
        "symbols" => symbols(&search["icon"], "the icon of UIKit.UISearchTab")?,
    };
    same("searchTab", &search, &shown["searchTab"]["search"])?;
    let table = all("cellAccessory");
    same("cellAccessory", &table, &shown["cellAccessory"])?;
    for (name, one) in shown["UICellAccessory"].entries() {
        let kind = format!("UIKit.UICellAccessory.{name}");
        let content = &types[kind.as_str()]["$content"]["content"];
        let table = obj! {"symbols" => symbols(content, &kind)?};
        same(name, &table, one)?;
    }
    Ok(())
}
fn uikit_names(root: &Path) -> Result<()> {
    let bundle = root.join("target/uikit-names/uikit-host.app");
    let host = catalyst(root, &bundle, "uikit-names", false)?;
    let shown = printed(Command::new(host).args(["-AppleLanguages", "(en)"]))?;
    let tables = fs::read(root.join("rules/input/content.v1.json"))?;
    names(&json::parse(&tables)?, &json::parse(&shown)?)
}

pub(super) fn record(root: &Path, args: &[String]) -> Result<()> {
    let (name, write) = match args {
        [name] => (name.as_str(), false),
        [name, flag] if flag == "--write" => (name.as_str(), true),
        _ => return Err("expected record NAME [--write]".into()),
    };
    let macos = ["--sdk", "macosx"];
    let found = match name {
        "copy-delay" => copy_delay(&catalyst_facts(root, name)?, &toolchain()?)?,
        "tile-fade" => tile_fade(&catalyst_facts(root, name)?, &toolchain()?)?,
        "glass-joins" => glass_joins(&catalyst_facts(root, name)?, &toolchain()?)?,
        "continuous-corners" => {
            let (facts, sdk) = mac_facts(root, name, &[])?;
            continuous_corners(&facts, &sdk)?
        }
        "swiftui-shapes" => {
            let (facts, sdk) = mac_facts(root, name, &macos)?;
            swiftui_shapes(&facts, &sdk)?
        }
        "appkit-frames" => return appkit_frames(root),
        "uikit-names" => {
            uikit_names(root)?;
            println!("the names of UIKit show what the tables say");
            return Ok(());
        }
        _ => return Err(format!("no recorder is called {name}").into()),
    };
    if write {
        fs::write(root.join(found.file), found.text)?;
    }
    println!("{}", found.says);
    Ok(())
}

#[cfg(test)]
#[path = "recorders_tests.rs"]
mod tests;
