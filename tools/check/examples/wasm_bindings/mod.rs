//! Compile a crate to Wasm and generate its JavaScript bindings, the same on every host.
use regex::bytes::{Captures, Regex};
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

pub const RUSTC: &str = "1.100.1";
pub const BINDGEN: &str = "0.2.130";
const TARGET: &str = "wasm32-unknown-unknown";

/// Writes `NAME.js` and `NAME_bg.wasm` for the crate at `source` into `output`.
pub fn generate(
    source: &Path,
    library: &str,
    name: &str,
    features: &[&str],
    output: &Path,
) -> Result<(), Box<dyn Error>> {
    let version = Command::new("wasm-bindgen").arg("--version").output()?;
    if !version.status.success()
        || std::str::from_utf8(&version.stdout)?.trim() != format!("wasm-bindgen {BINDGEN}")
    {
        return Err(format!("expected wasm-bindgen-cli {BINDGEN}").into());
    }

    let repo = repository()?;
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
        .args(features.iter().flat_map(|feature| ["--features", *feature]))
        .env("CARGO_ENCODED_RUSTFLAGS", flags)
        .status()?;
    if !status.success() {
        return Err(format!("the build of {library} failed").into());
    }
    let status = Command::new("wasm-bindgen")
        .args([
            "--target",
            "web",
            "--no-typescript",
            "--omit-default-module-path",
            "--remove-name-section",
            "--remove-producers-section",
            "--out-name",
            name,
            "--out-dir",
        ])
        .arg(output)
        .arg(target.join(TARGET).join(format!("release/{library}.wasm")))
        .status()?;
    if !status.success() {
        return Err(format!("the bindings of {library} were not generated").into());
    }
    Ok(())
}

pub fn repository() -> std::io::Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
}

/// The generated JavaScript and Wasm, without names that depend on the host.
pub fn read(folder: &Path, name: &str) -> Result<(String, Vec<u8>), Box<dyn Error>> {
    let [glue, wasm] = number_crates([
        fs::read(folder.join(format!("{name}.js")))?,
        fs::read(folder.join(format!("{name}_bg.wasm")))?,
    ])?;
    Ok((String::from_utf8(glue)?, wasm))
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
