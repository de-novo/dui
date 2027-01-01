//! Measure Flutter's controls, styles, routes and scroll physics with its reference host, and
//! regenerate the Cupertino tokens, from the repository root.
mod controls;
mod cupertino;
mod host;
mod physics;
mod record;
mod routes;
use dui_native_map::foundation::fact::FactValue as F;
use host::{Sdk, checked, said};
use serde::de::DeserializeOwned;
use serde_json::{Value as V, json};
use std::{
    env, fs,
    io::Write,
    process::{Command, Stdio},
};

/// Runs one test of the host that writes its samples to `<name>.json`, named by `variable`.
fn take(name: &str, variable: &str) -> Result<V, String> {
    let sdk = Sdk::named()?;
    let package = sdk.packaged("flutter-host")?;
    let out = package.with_file_name(format!("{name}.json"));
    let test = format!("{name}_test.dart");
    checked(sdk.test(&package, &test).env(variable, &out))?;
    let mut taken: V = serde_json::from_slice(&fs::read(out).map_err(said)?).map_err(said)?;
    taken["source"] = json!(format!("{}, {test}", sdk.source()?));
    Ok(taken)
}

/// The samples in a file, or fresh ones from the host.
fn samples(file: Option<String>, name: &str, variable: &str) -> Result<V, String> {
    match file {
        Some(file) => serde_json::from_slice(&fs::read(file).map_err(said)?).map_err(said),
        None => take(name, variable),
    }
}

/// The place that every sample names, in the order in which the animations repeat it.
const FROM: &str = r#"{"syntax":"modifier","text":"sample","location":{"file":"a","line":1,"column":1,"start":0,"end":6}}"#;

// Use the same schema-validating converter as the other motion recordings.
fn convert<T: DeserializeOwned>(fact: &V) -> Result<T, String> {
    let (from, fact): (F, F) = (
        serde_json::from_str(FROM).map_err(said)?,
        serde_json::from_value(fact.clone()).map_err(said)?,
    );
    let mut fields = vec![
        ("from".to_owned(), from),
        ("platform".to_owned(), F::Text("Flutter".to_owned())),
    ];
    fields.extend(fact.pairs().iter().cloned());
    let input = F::object([
        ("facts", F::List(vec![F::Record(fields)])),
        ("target", F::Text("card".to_owned())),
    ]);
    let mut child = Command::new("node")
        .args(["adapters/native-map/offline-styles.mts", "--motion"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(said)?;
    child
        .stdin
        .take()
        .ok_or("missing converter stdin")?
        .write_all(record::line(&input).as_bytes())
        .map_err(said)?;
    let out = child.wait_with_output().map_err(said)?;
    if !out.status.success() {
        return Err(format!("motion converter exited with {}", out.status));
    }
    serde_json::from_slice(&out.stdout).map_err(said)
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
            let data = samples(args.next(), "routes", "DUI_ROUTES_OUT")?;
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
        Some("physics") => {
            let data = samples(args.next(), "physics", "DUI_PHYSICS_OUT")?;
            let source = data["source"].as_str().ok_or("missing source")?;
            let text = physics::text(source, &physics::rows(&data, convert)?);
            fs::write("fixtures/native-motion/flutter-physics.json", text)?;
        }
        Some("controls") => {
            if !controls::run(args)? {
                std::process::exit(1)
            }
        }
        _ => {
            return Err("expected controls [--styles] [--write | --seed COLOR], \
                        cupertino [--write], physics [TAKEN.json] or routes [TAKEN.json]"
                .into());
        }
    }
    Ok(())
}
