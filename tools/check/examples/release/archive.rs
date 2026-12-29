use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
const WASM: &str = "wasm32-unknown-unknown";
const VIEWER: &str = "adapters/render-gpui";
const DESKTOP: &str = "apps/desktop/Cargo.toml";

#[derive(Deserialize)]
struct Package {
    name: String,
    version: String,
    source: Option<String>,
    manifest_path: PathBuf,
    license_file: Option<PathBuf>,
}
#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
    target_directory: PathBuf,
}

fn metadata(target: &str, manifest: &str) -> Result<Metadata> {
    Ok(serde_json::from_str(&output(Command::new("cargo").args(
        [
            "metadata",
            "--locked",
            "--format-version",
            "1",
            "--filter-platform",
            target,
            "--manifest-path",
            manifest,
        ],
    ))?)?)
}
fn viewer() -> Result<PathBuf> {
    if let Some(path) = env::var_os("DUI_GPUI_WEB_DIR").filter(|s| !s.is_empty()) {
        return Ok(env::current_dir()?.join(path));
    }
    output(Command::new("trunk").arg("--version"))
        .map_err(|_| "install Trunk 0.22.2 or set DUI_GPUI_WEB_DIR")?;
    let lib = output(Command::new("rustc").args(["--print", "target-libdir", "--target", WASM]))?;
    if !fs::read_dir(lib)?.flatten().any(|e| {
        let n = e.file_name();
        let s = n.to_string_lossy();
        s.starts_with("libstd-") && s.ends_with(".rlib")
    }) {
        return Err("install wasm32-unknown-unknown or set DUI_GPUI_WEB_DIR".into());
    }
    run(Command::new("cargo").args([
        "run",
        "--locked",
        "-p",
        "dui-check",
        "--",
        "gpui-web-build",
        "--viewer",
    ]))?;
    Ok(env::current_dir()?.join(VIEWER).join("target/web"))
}
fn verify_viewer(web: &Path, binary: &Path) -> Result {
    let index = fs::read_to_string(web.join("index.html"))?;
    let bytes = fs::read(binary)?;
    let mut names = vec!["index.html".to_owned()];
    for ext in [".js", ".wasm"] {
        let name = fs::read_dir(web)?
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .find(|n| n.starts_with("dui-render-gpui-web") && n.ends_with(ext) && index.contains(n))
            .ok_or_else(|| format!("missing referenced {ext}"))?;
        names.push(name);
    }
    for name in &names {
        let path = web.join(name);
        let asset = fs::read(&path)?;
        if asset.is_empty() || !bytes.windows(asset.len()).any(|w| w == asset) {
            return Err(format!("packaged dui does not embed {name}").into());
        }
        if name.ends_with(".wasm") {
            // Ask the same Node engine to compile the module without instantiation.
            let temp = tempfile::tempdir()?;
            fs::write(temp.path().join("viewer.wasm"), asset)?;
            run(Command::new("node").current_dir(temp.path()).args([
                "--input-type=module",
                "--eval",
                r#"import source viewer from "./viewer.wasm""#,
            ]))?;
        }
    }
    println!("Verified embedded GPUI viewer: {}", names.join(", "));
    Ok(())
}

fn assert_no_build_only_artifacts(dir: &Path) -> Result {
    let banned = Regex::new(r"(?i)^lightningcss(?:-[a-z0-9-]+)?(?:\.|$)|\.node$")?;
    let mut pending = vec![dir.to_owned()];
    while let Some(path) = pending.pop() {
        for e in fs::read_dir(path)? {
            let e = e?;
            if banned.is_match(&e.file_name().to_string_lossy()) {
                return Err(format!("build-only artifact: {}", e.path().display()).into());
            }
            if e.file_type()?.is_dir() {
                pending.push(e.path())
            }
        }
    }
    Ok(())
}

fn upstream(id: &str, dest: &Path) -> Result {
    let pins: BTreeMap<String, [String; 2]> = serde_json::from_str(include_str!("licenses.json"))?;
    let [url, expected] = pins
        .get(id)
        .ok_or_else(|| format!("no license file found for {id}"))?;
    let response = Command::new("curl")
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--max-time",
            "30",
            "--proto",
            "=https",
            "--write-out",
            "%{http_code}",
            url,
        ])
        .output()?;
    let bytes = response
        .stdout
        .strip_suffix(b"200")
        .ok_or("license fetch failed")?;
    if !response.status.success()
        || bytes.is_empty()
        || STANDARD.encode(Sha256::digest(bytes)) != *expected
    {
        return Err(format!("invalid license for {id}").into());
    }
    fs::write(dest.join("LICENSE"), bytes)?;
    Ok(())
}

fn notices(dir: &Path, packages: impl Iterator<Item = Package>) -> Result {
    fs::create_dir(dir)?;
    let fonts = Path::new(VIEWER).join("fonts");
    fs::copy(fonts.join("NOTICE"), dir.join("DroidSansFallback-NOTICE"))?;
    fs::copy(
        fonts.join("RobotoMono-LICENSE.txt"),
        dir.join("RobotoMono-LICENSE.txt"),
    )?;
    let pattern = Regex::new(r"(?i)^(licen[sc]e|copying|copyright|notice|unlicense)([-._]|$)")?;
    for pkg in packages.filter(|p| p.source.is_some()) {
        let id = format!("{}-{}", pkg.name, pkg.version);
        let dest = dir.join(&id);
        if dest.exists() {
            continue;
        }
        fs::create_dir(&dest)?;
        let source = pkg
            .manifest_path
            .parent()
            .ok_or("missing manifest parent")?;
        let mut files = BTreeSet::new();
        for e in fs::read_dir(source)? {
            let e = e?;
            if e.file_type()?.is_file() && pattern.is_match(&e.file_name().to_string_lossy()) {
                files.insert(e.path());
            }
        }
        if let Some(file) = pkg.license_file {
            files.insert(source.join(file));
        }
        if files.is_empty() {
            upstream(&id, &dest)?
        }
        for file in files {
            fs::copy(&file, dest.join(file.file_name().ok_or("license path")?))?;
        }
    }
    let rust = PathBuf::from(output(Command::new("rustc").args(["--print", "sysroot"]))?)
        .join("share/doc/rust/COPYRIGHT-library.html");
    if rust.exists() {
        fs::copy(rust, dir.join("rust-std.html"))?;
    }
    Ok(())
}

pub(super) fn package(opts: &Options) -> Result {
    let out = opts
        .get("out-dir")
        .map(|s| env::current_dir().map(|d| d.join(s)))
        .transpose()?;
    env::set_current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    let rustc = output(Command::new("rustc").arg("-vV"))?;
    let host = rustc
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .ok_or("missing rustc host")?;
    let target = opts.get("target").map_or(host, String::as_str);
    let desktop = opts.contains_key("with-desktop");
    if desktop && !target.ends_with("-apple-darwin") {
        return Err("--with-desktop requires macOS".into());
    }
    let web = viewer()?;
    let meta = metadata(target, "Cargo.toml")?;
    let cli = meta
        .packages
        .iter()
        .find(|p| p.source.is_none() && p.name == "dui")
        .ok_or("missing dui")?;
    run(Command::new("cargo")
        .args([
            "build",
            "--release",
            "--locked",
            "--bin",
            "dui",
            "--target",
            target,
        ])
        .env("DUI_EMBED_GPUI_WASM", "1")
        .env("DUI_GPUI_WEB_DIR", &web))?;
    let binary = meta.target_directory.join(target).join("release/dui");
    let v = if target == host {
        let data: serde_json::Value =
            serde_json::from_str(&output(Command::new(&binary).arg("--version"))?)?;
        data["version"]
            .as_str()
            .ok_or("missing version")?
            .to_owned()
    } else {
        cli.version.clone()
    };
    let script = installer(&v, &format!("v{v}"))?;
    let out = out.unwrap_or_else(|| meta.target_directory.join("dist"));
    fs::create_dir_all(&out)?;
    let stage = tempfile::Builder::new()
        .prefix(".package-")
        .tempdir_in(&out)?;
    let name = format!("dui-{v}-{target}");
    let dir = stage.path().join(&name);
    fs::create_dir(&dir)?;
    fs::copy(binary, dir.join("dui"))?;
    verify_viewer(&web, &dir.join("dui"))?;
    let mut packages = meta.packages;
    packages.extend(metadata(WASM, "adapters/render-gpui/Cargo.toml")?.packages);
    if desktop {
        let desktop = metadata(target, DESKTOP)?;
        run(Command::new("cargo").args([
            "build",
            "--release",
            "--locked",
            "--manifest-path",
            DESKTOP,
            "--bin",
            "dui-desktop",
            "--target",
            target,
        ]))?;
        fs::copy(
            desktop
                .target_directory
                .join(target)
                .join("release/dui-desktop"),
            dir.join("dui-desktop"),
        )?;
        packages.extend(desktop.packages);
    }
    for file in ["LICENSE", "NOTICE", "THIRD_PARTY_NOTICES"] {
        fs::copy(file, dir.join(file))?;
    }
    fs::copy("docs/binary-install.md", dir.join("README.md"))?;
    notices(&dir.join("licenses"), packages.into_iter())?;
    assert_no_build_only_artifacts(&dir)?;
    let filename = format!("{name}.tar.gz");
    let archive = stage.path().join(&filename);
    run(Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(stage.path())
        .arg(&name)
        .env("COPYFILE_DISABLE", "1"))?;
    let digest = Sha256::digest(fs::read(&archive)?);
    let checksum = format!("{filename}.sha256");
    fs::write(
        stage.path().join(&checksum),
        format!("{digest:x}  {filename}\n"),
    )?;
    let install = stage.path().join("install.sh");
    fs::write(&install, script)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(install, fs::Permissions::from_mode(0o755))?;
    }
    for file in [&filename[..], &checksum, "install.sh"] {
        fs::rename(stage.path().join(file), out.join(file))?
    }
    println!("{}", out.join(filename).display());
    Ok(())
}

#[test]
fn rejects_build_artifacts_and_invalid_modules() -> Result {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir(root.join("sub"))?;
    for name in [
        "sub/lightningcss-linux-x64.node",
        "sub/example.NODE",
        "lightningcss.js",
    ] {
        let path = root.join(name);
        fs::write(&path, "x")?;
        assert!(assert_no_build_only_artifacts(root).is_err());
        fs::remove_file(path)?;
    }
    assert_no_build_only_artifacts(root)?;
    let index = "dui-render-gpui-web.js dui-render-gpui-web.wasm";
    fs::write(root.join("index.html"), index)?;
    fs::write(root.join("dui-render-gpui-web.js"), "script")?;
    let binary = root.join("binary");
    for wasm in [b"\0asm\x01\0\0\0".as_slice(), b"invalid"] {
        fs::write(root.join("dui-render-gpui-web.wasm"), wasm)?;
        fs::write(&binary, index)?;
        assert!(verify_viewer(root, &binary).is_err());
        fs::write(&binary, [index.as_bytes(), b"script", wasm].concat())?;
        assert_eq!(
            verify_viewer(root, &binary).is_ok(),
            wasm.starts_with(b"\0asm")
        );
    }
    Ok(())
}
