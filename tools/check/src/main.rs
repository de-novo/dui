//! Repository checks. Run from the repository root.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
mod additive;
mod borrowed_controls;
mod catalog;
mod column;
mod deps;
mod example_tests;
mod gpui_style;
mod gpui_web_build;
mod icon_tables;
mod independence;
mod inheritance;
mod inventory;
mod json_schema;
mod licenses;
mod matrix;
mod pages;
mod replay_project;
mod review;
mod rust_policy;
mod schema;
mod swift_map;
mod version;
mod web_api;

use serde::Deserialize;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("swift-map-summary") => return swift_map::run(&args[1..]),
        Some("gpui-web-build") => gpui_web_build::run(&args[1..]),
        Some("borrowed-controls") => match &args[1..] {
            [] => borrowed_controls::run(false),
            [flag] if flag == "--write" => borrowed_controls::run(true),
            _ => Err("usage: dui-check borrowed-controls [--write]".into()),
        },
        Some("icon-tables") => icon_tables::run(&args[1..]),
        Some("version") => version::check(args.iter().any(|s| s == "--published")),
        Some("deps") => deps::check(),
        Some("gpui-style") => match &args[1..] {
            [] => gpui_style::run(false),
            [flag] if flag == "--record" => gpui_style::run(true),
            _ => Err("usage: dui-check gpui-style [--record]".into()),
        },
        Some("apple-safe") => match &args[1..] {
            [] => column::apple_safe::run(false),
            [flag] if flag == "--record" => column::apple_safe::run(true),
            _ => Err("usage: dui-check apple-safe [--record]".into()),
        },
        Some("shape-controls") => match &args[1..] {
            [] => column::shape_controls::run(false),
            [flag] if flag == "--record" => column::shape_controls::run(true),
            _ => Err("usage: dui-check shape-controls [--record]".into()),
        },
        Some("apple-controls") => match &args[1..] {
            [] => column::apple_controls::run(false),
            [flag] if flag == "--record" => column::apple_controls::run(true),
            _ => Err("usage: dui-check apple-controls [--record]".into()),
        },
        Some("custom-arrows") => match &args[1..] {
            [] => column::arrows::run(false),
            [flag] if flag == "--record" => column::arrows::run(true),
            _ => Err("usage: dui-check custom-arrows [--record]".into()),
        },
        Some("column") => column::run(args.iter().any(|s| s == "--write"), args.iter().any(|s| s == "--list")),
        Some("column-docs") => column::update(args.iter().any(|s| s == "--check")),
        Some("inventory") => match &args[1..] {
            [input, output] => inventory::run(input, output),
            _ => Err("usage: dui-check inventory <input> <output>".into()),
        },
        Some("rust-policy") => rust_policy::check(&args[1..]),
        Some("web-api") => web_api::run(&args[1..]),
        Some("review-inventory") => match &args[1..] {
            [file] => review::run(file),
            _ => Err("usage: dui-check review-inventory <file|->".into()),
        },
        Some("replay-project") => replay_project::run(&args[1..]),
        Some("matrix") => matrix::run(args.iter().any(|s| s == "--check")),
        Some("demo-routes") => match &args[1..] {
            [site] => pages::check(Path::new(site)),
            _ => Err("usage: dui-check demo-routes <site>".into()),
        },
        Some("model") => schema::check(),
        Some("additive") => additive::check(),
        Some("catalog") => catalog::check(args.iter().any(|s| s == "--write")),
        Some("licenses") => licenses::check(),
        Some("style") => {
            version::check(false)?;
            example_tests::check()?;
            independence::check()
        }
        Some("example-tests") => example_tests::check(),
        Some("independence") => independence::check(),
        _ => Err(format!("usage: dui-check swift-map-summary <map> <graph-copy> | borrowed-controls [--write] | icon-tables [--check] [DIR] | version [--published] | style | inventory <input> <output> | rust-policy <base> | {} | review-inventory <file|-> | {} | matrix [--check] | model | gpui-web-build [--pages | --viewer] [--offline] | demo-routes <site> | additive | gpui-style [--record] | custom-arrows [--record] | shape-controls [--record] | apple-controls [--record] | apple-safe [--record] | column [--write | --list] | column-docs [--check] | deps | example-tests | independence | catalog [--write] | licenses", web_api::USAGE, replay_project::USAGE).into()),
    }?;
    Ok(ExitCode::SUCCESS)
}

#[derive(Deserialize)]
struct Package {
    name: String,
    version: String,
    #[serde(default)]
    manifest_path: PathBuf,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    rename: Option<String>,
    kind: Option<String>,
    target: Option<String>,
    #[serde(default)]
    uses_default_features: bool,
    #[serde(default)]
    features: Vec<String>,
}

fn output(command: &mut Command) -> Result<String> {
    let out = command.output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .trim()
            .to_owned()
            .into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

// With --no-deps the package list contains only workspace members.
fn packages(manifest: &str) -> Result<Vec<Package>> {
    #[derive(Deserialize)]
    struct Metadata {
        packages: Vec<Package>,
    }
    let json = output(Command::new("cargo").args([
        "metadata",
        "--locked",
        "--no-deps",
        "--format-version=1",
        "--manifest-path",
        manifest,
    ]))?;
    Ok(serde_json::from_str::<Metadata>(&json)?.packages)
}

fn rust_sources(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = vec![];
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            files.extend(rust_sources(&path)?);
        } else if path.extension().is_some_and(|s| s == "rs") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}
