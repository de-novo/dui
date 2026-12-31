//! Opt-in GPUI versus Chrome comparison. Both tools read the same staged models.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod args;
mod audit;
mod cells;
pub mod image;
mod jobs;
mod models;
mod output;
mod platform;
mod report;
mod unparsed;
mod verdicts;

use args::Options;
use report::Row;
use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;

fn main() -> Result<ExitCode> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        println!("{}", args::USAGE);
        println!("gpui-pictures stripes RUNS HOST");
        println!("gpui-pictures corners RUNS HOST_DIR");
        println!("gpui-pictures text RUNS HOST [--draw-omissions] [--tool FILE]");
        println!("{}", platform::USAGE);
        println!("gpui-pictures platform --metric-lengths [--host NAME] [OPTIONS]");
        println!("gpui-pictures sizes MODELS");
        println!("{}", platform::VALUES_USAGE);
        println!("{}", platform::VECTORS_USAGE);
        println!("{}", cells::USAGE);
        println!("{}", cells::INHERIT_USAGE);
        println!("{}", unparsed::USAGE);
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "platform"
    {
        return platform::run(&repo, options);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "values"
    {
        platform::draw_values(&repo, options)?;
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "vectors"
    {
        return platform::vectors(&repo, options);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "cells"
    {
        cells::run(&repo, options)?;
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, options @ ..] = args.as_slice()
        && mode == "inherit"
    {
        cells::inherit(&repo, options)?;
        return Ok(ExitCode::SUCCESS);
    }
    if args.len() == 1 && args[0] == "unparsed" {
        unparsed::run()?;
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, models] = args.as_slice()
        && mode == "sizes"
    {
        platform::sizes(&repo, Path::new(models))?;
        return Ok(ExitCode::SUCCESS);
    }
    if let [mode, runs, host, options @ ..] = args.as_slice()
        && matches!(mode.to_str(), Some("corners" | "stripes" | "text"))
    {
        return Ok(audit::run(mode, Path::new(runs), host, options));
    }
    run(&repo, args::parse(&repo, args)?)?;
    Ok(ExitCode::SUCCESS)
}

fn relative(cwd: &Path, path: &Path) -> PathBuf {
    for base in cwd.ancestors() {
        if let Ok(rest) = path.strip_prefix(base) {
            let mut result = PathBuf::new();
            for _ in cwd.components().skip(base.components().count()) {
                result.push("..");
            }
            return result.join(rest);
        }
    }
    path.to_owned()
}

fn run(repo: &Path, options: Options) -> Result<()> {
    let work = output::stage(&options.out)?;
    let report_file = |path: &PathBuf| output::report_path(&options.out, path);
    let json = options.json.as_ref().map(report_file).transpose()?;
    let verdicts = options.verdicts.as_ref().map(report_file).transpose()?;
    if let (Some(json), Some(verdicts)) = (&json, &verdicts)
        && output::same_report(json, verdicts)?
    {
        return Err("expected separate --json and --verdicts files".into());
    }
    let out = work.path();
    let origins = models::prepare(
        repo,
        out,
        options.dirs.as_deref(),
        options.filters.as_deref(),
        options.line_height.as_deref().map(str::parse).transpose()?,
    )?;
    let names: Vec<_> = origins
        .iter()
        .filter(|(name, _)| !name.contains("--unresolved"))
        .map(|(name, _)| name.clone())
        .collect();
    let browser = jobs::draw(
        repo,
        out,
        &names,
        &options.tool,
        &options.width,
        &options.height,
    )?;
    let rows = report::rows(out, &names, options.color, options.pixels)?;
    output::publish(&options.out, &work)?;
    for line in report::lines(&rows) {
        println!("{line}");
    }
    if let Some(file) = json {
        let mut data = serde_json::to_vec(&rows)?;
        data.push(b'\n');
        let mut output =
            tempfile::NamedTempFile::new_in(file.parent().ok_or("missing report parent")?)?;
        std::io::Write::write_all(&mut output, &data)?;
        output.persist(file)?;
    }
    if let Some(path) = verdicts {
        let result = Command::new(&browser).arg("--version").output()?;
        if !result.status.success() {
            return Err(format!("{} --version failed", browser.display()).into());
        }
        let version = std::str::from_utf8(&result.stdout)?.trim();
        if version.is_empty() {
            return Err("missing Chrome version".into());
        }
        let count = verdicts::record(
            &path,
            version,
            options.line_height.as_deref(),
            &rows,
            &origins,
        )?;
        let cwd = env::current_dir()?;
        println!(
            "wrote the verdicts of {count} cell pictures to {}",
            relative(&cwd, &path).display()
        );
    }
    for line in report::totals(&rows) {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
