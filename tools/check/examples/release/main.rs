//! Local packaging and dry-run metadata. Publication remains outside this tool.
mod archive;
#[cfg(test)]
mod tests;
use regex::Regex;
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const TARGETS: [&str; 3] = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-unknown-linux-gnu",
];

fn output(cmd: &mut Command) -> Result<String> {
    let o = cmd.output()?;
    if !o.status.success() {
        return Err(format!("{cmd:?}: {}", String::from_utf8_lossy(&o.stderr)).into());
    }
    Ok(String::from_utf8(o.stdout)?.trim().into())
}
fn run(cmd: &mut Command) -> Result {
    if !cmd.status()?.success() {
        return Err(format!("failed: {cmd:?}").into());
    }
    Ok(())
}
fn version(raw: &str) -> Result<&str> {
    let raw = raw.trim();
    let v = raw.strip_prefix('v').unwrap_or(raw);
    if !Regex::new(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$")?.is_match(v){return Err("Invalid SemVer version".into())}
    Ok(v)
}
fn installer(v: &str, tag: &str) -> Result<String> {
    if version(v)? != v || format!("v{}", version(tag)?) != tag {
        return Err("Invalid release version or tag".into());
    }
    Ok(include_str!("../../../../scripts/install.sh.in")
        .replacen("@VERSION@", v, 1)
        .replacen("@TAG@", tag, 1))
}
fn channel(tag: &str, base: &str) -> Result<&'static str> {
    if version(base)? != base || base.contains(['+', '-']) {
        return Err("invalid workspace version".into());
    }
    let rest = tag
        .strip_prefix(&format!("v{base}"))
        .ok_or("tag must match workspace version")?;
    if rest.is_empty() {
        return Ok("stable");
    }
    if Regex::new(r"^-rc\.(0|[1-9][0-9]*)$")?.is_match(rest) {
        return Ok("rc");
    }
    let date = Regex::new(r"^-nightly\.([0-9]{4})([0-9]{2})([0-9]{2})\.(0|[1-9][0-9]*)$")?
        .captures(rest)
        .ok_or("unsupported release channel")?;
    let year = date[1].parse::<u32>()?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match date[2].parse::<u8>()? {
        2 => 28 + u8::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    if !(1..=days).contains(&date[3].parse::<u8>()?) {
        return Err("invalid nightly date".into());
    }
    Ok("nightly")
}
fn release_notes(changelog: &str, tag: &str) -> Result<String> {
    let heading = Regex::new(&format!(
        r"^## \[{}\] - [0-9]{{4}}-[0-9]{{2}}-[0-9]{{2}}$",
        regex::escape(tag)
    ))?;
    let mut lines = changelog.lines();
    lines
        .find(|line| heading.is_match(line))
        .ok_or("missing dated release section")?;
    let body = lines
        .take_while(|line| !line.starts_with("## ") && !line.starts_with("[Unreleased]:"))
        .collect::<Vec<_>>()
        .join("\n");
    let body = body.trim();
    if body.is_empty() {
        return Err("empty release section".into());
    }
    Ok(format!("{body}\n"))
}

fn assets(v: &str, dir: &Path, read: impl Fn(&str) -> String) -> Result {
    let event = read("EVENT_NAME");
    let push = event == "push" && read("REF_TYPE") == "tag";
    let publish = push || (event == "workflow_dispatch" && read("DRY_RUN") == "false");
    let input = read("INPUT_TAG");
    let tag = if push {
        read("REF_NAME")
    } else if publish || input.starts_with('v') {
        input
    } else {
        format!("v{v}")
    };
    let script = installer(v, &tag)?;
    let mut kind = "preview";
    if publish || !read("EXPECTED_SHA").is_empty() {
        let notes = release_notes(&fs::read_to_string(dir.join("CHANGELOG.md"))?, &tag)?;
        fs::write(dir.join("dist/assets/release-notes.md"), notes)?;
        let metadata: serde_json::Value =
            serde_json::from_str(&output(Command::new("cargo").args([
                "metadata",
                "--locked",
                "--no-deps",
                "--format-version",
                "1",
            ]))?)?;
        let base = metadata["packages"]
            .as_array()
            .ok_or("packages")?
            .iter()
            .find(|p| p["name"] == "dui")
            .and_then(|p| p["version"].as_str())
            .ok_or("missing dui")?;
        kind = channel(&tag, base)?;
        let git = |args: &[&str]| output(Command::new("git").args(args));
        if git(&[
            "rev-parse",
            "--verify",
            &format!("refs/tags/{tag}^{{commit}}"),
        ])? != git(&["rev-parse", "HEAD"])?
        {
            return Err("tag does not match HEAD".into());
        }
        if v != base
            && (kind == "stable"
                || v != format!("{base}-dev+{}", git(&["rev-parse", "--short=12", "HEAD"])?))
        {
            return Err("unexpected archive version".into());
        }
    }
    let path = read("GITHUB_OUTPUT");
    if path.is_empty() {
        return Err("missing GITHUB_OUTPUT".into());
    }
    fs::write(dir.join("dist/assets/install.sh"), script)?;
    writeln!(
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)?,
        "version={v}\ntag={tag}\npublish={publish}\nchannel={kind}"
    )?;
    Ok(())
}
fn checksum(raw: &str, name: &str) -> Result<String> {
    let mut lines = raw.lines().map(str::trim).filter(|s| !s.is_empty());
    let first = lines.next().ok_or("missing checksum")?;
    if lines.next().is_some() {
        return Err("multiple checksum lines".into());
    }
    let c = Regex::new(r"^([0-9a-fA-F]{64})(?:\s+\*?(\S+))?$")?
        .captures(first)
        .ok_or("invalid sha256")?;
    if let Some(path) = c.get(2)
        && Path::new(path.as_str()).file_name() != Some(name.as_ref())
    {
        return Err("checksum filename mismatch".into());
    }
    Ok(c[1].to_ascii_lowercase())
}
type Options = BTreeMap<String, String>;
fn formula(opts: &Options) -> Result<String> {
    let v = version(opts.get("version").ok_or("--version required")?)?;
    let dir = Path::new(opts.get("checksum-dir").ok_or("--checksum-dir required")?);
    let tag = opts
        .get("tag")
        .map_or_else(|| format!("v{v}"), |s| s.trim().to_owned());
    let repo = opts.get("repo").map_or("de-novo/dui", |s| s.trim());
    if !Regex::new(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$")?.is_match(repo)
        || format!("v{}", version(&tag)?) != tag
    {
        return Err("invalid repository or tag".into());
    }
    let mut text = format!(
        r#"class Dui < Formula
  desc "Capture and inspect UI screens across states and widths"
  homepage "https://dui.sh"
  version "{v}"
  license "Apache-2.0"

  on_macos do
"#
    );
    for (i, target) in TARGETS.iter().enumerate() {
        let name = format!("dui-{v}-{target}.tar.gz");
        let digest = checksum(
            &fs::read_to_string(dir.join(format!("{name}.sha256")))?,
            &name,
        )?;
        if i == 2 {
            text.push_str("  end\n\n  on_linux do\n")
        }
        if i == 1 {
            text.push('\n')
        }
        let arch = if i == 0 { "arm" } else { "intel" };
        text.push_str(&format!("    on_{arch} do\n      url \"https://github.com/{repo}/releases/download/{tag}/{name}\"\n      sha256 \"{digest}\"\n    end\n"));
    }
    text.push_str(
        r##"  end

  def install
    bin.install "dui"
    bin.install "dui-desktop" if OS.mac? && File.exist?("dui-desktop")
    prefix.install "THIRD_PARTY_NOTICES" if File.exist?("THIRD_PARTY_NOTICES")
    prefix.install "licenses" if Dir.exist?("licenses")
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/dui --version")
  end
end
"##,
    );
    Ok(text)
}
fn main() -> Result {
    let mut args = env::args().skip(1);
    let cmd = args.next().ok_or("expected package, assets or formula")?;
    if cmd == "assets" {
        let v = args.next().ok_or("missing version")?;
        if args.next().is_some() {
            return Err("unexpected argument".into());
        }
        return assets(&v, Path::new("."), |k| env::var(k).unwrap_or_default());
    }
    let mut opts = Options::new();
    while let Some(arg) = args.next() {
        let raw = arg.strip_prefix("--").ok_or("expected option")?;
        let (key, value) = raw
            .split_once('=')
            .map_or((raw, None), |(k, v)| (k, Some(v)));
        let val = match (cmd.as_str(), key) {
            ("package", "with-desktop") if value.is_none() => String::new(),
            ("package", "target" | "out-dir")
            | ("formula", "version" | "checksum-dir" | "repo" | "tag" | "out") => value
                .map(String::from)
                .or_else(|| args.next())
                .filter(|v| !v.is_empty() && !v.starts_with("--"))
                .ok_or("missing option value")?,
            _ => return Err(format!("invalid option: {arg}").into()),
        };
        opts.insert(key.into(), val);
    }
    match cmd.as_str() {
        "package" => archive::package(&opts),
        "formula" => {
            let text = formula(&opts)?;
            if let Some(out) = opts.get("out") {
                let path = env::current_dir()?.join(out);
                fs::create_dir_all(path.parent().ok_or("invalid output")?)?;
                fs::write(&path, text)?;
                println!("{}", path.display())
            } else {
                print!("{text}")
            }
            Ok(())
        }
        _ => Err("unknown command".into()),
    }
}
