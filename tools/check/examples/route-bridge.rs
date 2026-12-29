//! Check the committed Vite route bridge, or regenerate it with --write.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

use base64::{Engine, engine::general_purpose::STANDARD};
use regex::bytes::{Captures, Regex};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const RUSTC: &str = "1.100.1";
const BINDGEN: &str = "0.2.130";
const TARGET: &str = "wasm32-unknown-unknown";

#[derive(Serialize)]
struct Bridge {
    rustc: &'static str,
    bindgen: &'static str,
    glue: String,
    wasm: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let (write, checks) = match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => (false, false),
        [flag] if flag == "--write" => (true, false),
        [flag] if flag == "--test" => (false, true),
        _ => return Err("usage: route-bridge [--write | --test]".into()),
    };
    let version = Command::new("wasm-bindgen").arg("--version").output()?;
    if !version.status.success()
        || std::str::from_utf8(&version.stdout)?.trim() != format!("wasm-bindgen {BINDGEN}")
    {
        return Err(format!("expected wasm-bindgen-cli {BINDGEN}").into());
    }

    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let source = repo.join("adapters/vite/route-bridge");
    let target = env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| source.join("target"));
    let cargo_home = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".cargo")))
        .ok_or("cannot locate Cargo home")?
        .canonicalize()?;
    // Encoded flags keep paths with spaces intact. Rustc uses the last matching prefix.
    let flags = format!(
        "--remap-path-prefix={}=repo\x1f--remap-path-prefix={}=cargo",
        repo.display(),
        cargo_home.display()
    );
    let status = Command::new("rustup")
        .args([
            "run",
            RUSTC,
            "cargo",
            "build",
            "--release",
            "--locked",
            "--target",
            TARGET,
            "--manifest-path",
        ])
        .arg(source.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(&target)
        .args(
            checks
                .then_some(["--features", "checks"])
                .into_iter()
                .flatten(),
        )
        .env("CARGO_ENCODED_RUSTFLAGS", flags)
        .status()?;
    if !status.success() {
        return Err("route bridge build failed".into());
    }

    let scratch = tempfile::tempdir()?;
    let status = Command::new("wasm-bindgen")
        .args([
            "--target",
            "web",
            "--no-typescript",
            "--omit-default-module-path",
            "--remove-name-section",
            "--remove-producers-section",
            "--out-name",
            "bridge",
            "--out-dir",
        ])
        .arg(scratch.path())
        .arg(target.join(TARGET).join("release/dui_route_bridge.wasm"))
        .status()?;
    if !status.success() {
        return Err("route bridge binding generation failed".into());
    }
    if checks {
        return exercise(scratch.path());
    }
    let [glue, wasm] = number_crates([
        fs::read(scratch.path().join("bridge.js"))?,
        fs::read(scratch.path().join("bridge_bg.wasm"))?,
    ])?;
    let bridge = Bridge {
        rustc: RUSTC,
        bindgen: BINDGEN,
        glue: String::from_utf8(glue)?,
        wasm: STANDARD.encode(wasm),
    };
    let generated = format!("{}\n", serde_json::to_string_pretty(&bridge)?);
    let file = source.join("compiled.json");
    if write {
        fs::write(file, generated)?;
    } else if fs::read_to_string(&file)? != generated {
        return Err(format!(
            "{} changed. Run cargo run --locked -p dui-check --example route-bridge -- --write",
            file.display()
        )
        .into());
    }
    Ok(())
}

/// wasm-bindgen names its closure exports after the crates of their types, as in
/// `js_sys_b49e8bb316fc304b___Function`. Cargo derives that hash from the host too, so the same
/// source gives other names on macOS than on Linux. Number the hashes in the order they appear,
/// in both files alike and at the same length, which keeps the sizes inside the Wasm right.
fn number_crates(files: [Vec<u8>; 2]) -> Result<[Vec<u8>; 2], regex::Error> {
    let name = Regex::new("([a-z]_)([0-9a-f]{16})___")?;
    let mut numbers = BTreeMap::new();
    Ok(files.map(|file| {
        name.replace_all(&file, |found: &Captures| {
            let next = numbers.len();
            let number = *numbers.entry(found[2].to_vec()).or_insert(next);
            [&found[1], format!("{number:016x}___").as_bytes()].concat()
        })
        .into_owned()
    }))
}

#[test]
fn crate_hashes_do_not_depend_on_the_host() -> Result<(), regex::Error> {
    let files = |bindgen: &str, js_sys: &str| {
        [
            format!("a.wasm_bindgen_{bindgen}___invoke___js_sys_{js_sys}___Function();"),
            format!("\0js_sys_{js_sys}___Function\0wasm_bindgen_{bindgen}___invoke\0"),
        ]
        .map(String::into_bytes)
    };
    let mac = number_crates(files("60506e06aec5f652", "b49e8bb316fc304b"))?;
    let linux = number_crates(files("5bfe96f7b8525ae9", "fa5ee7a9a2129f07"))?;
    assert_eq!(mac, linux);
    assert_eq!(mac, files("0000000000000000", "0000000000000001"));
    // Another name, order or constant is still a change.
    let other = [b"1234567890abcdef".to_vec(), b"x_1234567890abcdef".to_vec()];
    assert_eq!(number_crates(other.clone())?, other);
    Ok(())
}

// The script only crosses the ESM boundary. Cases and assertions run in the
// compiled Rust module. Each fresh realm owns one registration table.
fn exercise(dir: &Path) -> Result<(), Box<dyn Error>> {
    fs::write(dir.join("package.json"), r#"{"type":"module"}"#)?;
    fs::write(
        dir.join("run.js"),
        concat!(
            "import {readFileSync} from 'node:fs';\n",
            "import {initSync, install, checkProbe} from './bridge.js';\n",
            "initSync({module:readFileSync('bridge_bg.wasm')});\n",
            "install();\n",
            "await checkProbe(process.argv[2]);\n"
        ),
    )?;
    for case in [
        "array-50",
        "array-20000",
        "element-50",
        "element-20000",
        "navigation",
        "route-getter-throw",
        "sparse-route-siblings",
        "same-output",
        "changed-directory",
    ] {
        if !Command::new("node")
            .current_dir(dir)
            .args(["run.js", case])
            .status()?
            .success()
        {
            return Err(format!("route bridge check failed: {case}").into());
        }
        println!("ok {case}");
    }
    let failure = Command::new("node")
        .current_dir(dir)
        .args(["run.js", "pending-timer"])
        .output()?;
    if failure.status.code() != Some(1) || failure.stderr != b"fixture failure\n" {
        return Err(format!("build did not terminate with its diagnostic: {failure:?}").into());
    }
    println!("ok pending-timer");
    Ok(())
}
