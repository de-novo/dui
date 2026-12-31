//! Regenerate measured Cupertino tokens or Flutter route fixtures from the repository root.
mod cupertino;
mod routes;
use serde_json::{Value as V, json};
use std::{
    env, fs,
    io::Write,
    process::{Command, Stdio},
};

fn checked(cmd: &mut Command) -> Result<Vec<u8>, String> {
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    Ok(out.stdout)
}

fn copy_package(source: &std::path::Path, dest: &std::path::Path) -> std::io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_package(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn take() -> Result<V, String> {
    let flutter = env::var("DUI_FLUTTER")
        .map_err(|_| "DUI_FLUTTER must name the flutter command of an installed SDK")?;
    let folder = env::current_dir()
        .map_err(|e| e.to_string())?
        .join("target/flutter-host");
    let package = folder.join("package");
    copy_package(
        std::path::Path::new("scripts/platforms/flutter-host"),
        &package,
    )
    .map_err(|e| e.to_string())?;
    let mut get = Command::new(&flutter);
    get.current_dir(&package).args(["pub", "get"]);
    if env::var_os("DUI_FLUTTER_OFFLINE").is_some_and(|v| !v.is_empty()) {
        get.arg("--offline");
    }
    checked(&mut get)?;
    let out = folder.join("routes.json");
    checked(
        Command::new(&flutter)
            .current_dir(package)
            .args(["test", "--no-pub", "test/routes_test.dart"])
            .env("DUI_ROUTES_OUT", &out),
    )?;
    let version: V = serde_json::from_slice(&checked(
        Command::new(flutter).args(["--version", "--machine"]),
    )?)
    .map_err(|e| e.to_string())?;
    let mut taken: V = serde_json::from_slice(&fs::read(out).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    taken["source"] = json!(format!(
        "Measured by scripts/platforms/flutter-host with flutter test, Flutter {}, Dart {}, routes_test.dart",
        version["frameworkVersion"]
            .as_str()
            .ok_or("missing Flutter version")?,
        version["dartSdkVersion"]
            .as_str()
            .ok_or("missing Dart version")?
    ));
    Ok(taken)
}

// Use the same schema-validating converter as the other motion recordings.
fn convert(fact: &V) -> Result<V, String> {
    let mut fact = fact.clone();
    fact["from"] = json!({"syntax":"modifier","text":"sample","location":{"file":"a","line":1,"column":1,"start":0,"end":6}});
    fact["platform"] = json!("Flutter");
    let mut child = Command::new("node")
        .args(["adapters/native-map/offline-styles.mts", "--motion"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .ok_or("missing converter stdin")?
        .write_all(
            json!({"facts":[fact],"target":"card"})
                .to_string()
                .as_bytes(),
        )
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("motion converter exited with {}", out.status));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("cupertino") => {
            let path = "rules/controls/cupertino.v1.json";
            let current = fs::read_to_string(path)?;
            let measured =
                serde_json::from_slice(&fs::read("rules/controls/measured/flutter.v1.json")?)?;
            let text = cupertino::rewrite(&current, &measured)?;
            if args.any(|s| s == "--write") {
                fs::write(path, text)?;
                println!("wrote {path}")
            } else if text == current {
                println!("cupertino look: same as generated")
            } else {
                println!("cupertino look: differs from the measured file");
                std::process::exit(1)
            }
        }
        Some("routes") => {
            let data: V = if let Some(file) = args.next() {
                serde_json::from_slice(&fs::read(file)?)?
            } else {
                take()?
            };
            let rows = routes::rows(&data, convert)?;
            let lines = rows
                .as_array()
                .ok_or("missing rows")?
                .iter()
                .map(|row| format!("    {row}"))
                .collect::<Vec<_>>()
                .join(",\n");
            let taken = json!({"plain":data["plain"],"timed":data["timed"]});
            let text = format!(
                "{{\n  \"source\": {},\n  \"stepMs\": {},\n  \"width\": {},\n  \"taken\": {taken},\n  \"rows\": [\n{lines}\n  ]\n}}\n",
                data["source"], data["stepMs"], data["width"]
            );
            fs::write("fixtures/native-motion/flutter-routes.json", text)?;
        }
        _ => return Err("expected cupertino [--write] or routes [TAKEN.json]".into()),
    }
    Ok(())
}
