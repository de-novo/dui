//! Local evidence for the viewer's release gate: replay coverage, readiness, capture
//! comparison and load. Never writes to a measured project, its map or a report.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]

mod assess;
mod cache;
mod causes;
mod collect;
mod dom;
mod files;
mod fixture;
mod json;
mod layout;
mod load;
mod locale;
mod measure;
mod plan;
mod process;
mod proof;
mod readiness;
mod replay;
mod score;
mod summary;
#[cfg(test)]
mod tests;
mod watch;

use files::{absolute, join, parent, read};
use json::{Json, obj};
use proof::require;
use std::{
    env,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
};

type Error = Box<dyn std::error::Error + Send + Sync>;
type Result<T = ()> = std::result::Result<T, Error>;

const COVERAGE: &str = "usage: viewer-evidence coverage SPEC.json [--app=ID] [--route=/path] [--jobs=1|2|3] [--reuse=LOCAL.json] | coverage --summary REPORT.json";
const READINESS: &str = "usage: viewer-evidence readiness INVENTORY.json [--preflight [--coverage=SPEC.json ...] | --collect --coverage=SPEC.json ... [--jobs=1|2|3] | --proof=MEASUREMENTS.json ...]";
const DIGEST: &str =
    "usage: viewer-evidence digest build FOLDER | digest inputs FILE | digest stylesheets FOLDER";
const MEASURE: &str = "usage: viewer-evidence measure ASSESSMENT.json PAIRS.json";
const LOAD: &str = "usage: viewer-evidence load INVENTORY.json DUI [--map-rss] [--observe-inputs]";

/// A deep document nests far beyond the stack of a default thread.
const STACK: usize = 256 * 1024 * 1024;

/// What a command prints, and whether its check passed. An error prints no result.
struct Report {
    text: String,
    passed: bool,
}

fn report(text: String) -> Result<Report> {
    Ok(Report { text, passed: true })
}

/// The digests an independent inventory pins for reviewed files.
fn digest(args: &[&str]) -> Result<Report> {
    let result = match args {
        ["build", folder] => obj! { "build" => files::digest(Path::new(folder))? },
        ["inputs", file] => {
            let (inputs, assets) = files::input_evidence(Some(Path::new(file)))?;
            obj! { "inputsHash" => inputs, "inputAssetsHash" => assets }
        }
        ["stylesheets", folder] => {
            obj! { "stylesheetCacheHash" => cache::snapshot(Path::new(folder))?.hash }
        }
        _ => return Err(DIGEST.into()),
    };
    report(result.pretty())
}

/// The value of `--name=value`. An empty value is not an option.
fn option<'a>(arg: &'a str, name: &str) -> Option<&'a str> {
    arg.strip_prefix(name)?
        .strip_prefix('=')
        .filter(|value| !value.is_empty())
}

fn jobs(value: &str) -> Result<usize> {
    match value {
        "1" => Ok(1),
        "2" => Ok(2),
        "3" => Ok(3),
        _ => Err("Expected --jobs=1, 2 or 3".into()),
    }
}

fn coverage(args: &[&str]) -> Result<Report> {
    if let ["--summary", file] = args {
        let saved = collect::saved_report(Path::new(file))?;
        let summary = summary::summarize(saved["rows"].items(), saved["projects"].items());
        return report(summary.pretty());
    }
    let [spec, rest @ ..] = args else {
        return Err(COVERAGE.into());
    };
    let mut options = collect::Options::default();
    for arg in rest {
        if let Some(route) = option(arg, "--route") {
            options.route = Some(route);
        } else if let Some(app) = option(arg, "--app") {
            options.app = Some(app);
        } else if let Some(report) = option(arg, "--reuse") {
            options.reuse = Some(Path::new(report));
        } else if let Some(count) = option(arg, "--jobs") {
            options.jobs = Some(jobs(count)?);
        } else {
            return Err(COVERAGE.into());
        }
    }
    let spec = Path::new(spec).canonicalize()?;
    let result = collect::collect(&spec, options, &replay::replay)?;
    report(result.pretty())
}

fn specs(args: &[&str]) -> Result<Vec<PathBuf>> {
    args.iter()
        .map(|arg| absolute(option(arg, "--coverage").ok_or("Invalid arguments")?))
        .collect()
}

/// The coverage reports an inventory names, relative to it.
fn reports(inventory: &Path, plan: &Json) -> Result<Vec<Json>> {
    let names = plan["reports"].strings().ok_or("Expected report paths")?;
    let inventory = absolute(inventory)?;
    names
        .into_iter()
        .map(|name| read(&join(parent(&inventory), name)))
        .collect()
}

fn readiness(args: &[&str]) -> Result<Report> {
    let [file, rest @ ..] = args else {
        return Err(READINESS.into());
    };
    let file = Path::new(file);
    let plan = read(file)?;
    match rest {
        ["--collect", rest @ ..] => {
            const EXPECTED: &str = "Expected --collect --coverage=SPEC.json ... [--jobs=1|2|3]";
            let (counts, rest): (Vec<&str>, Vec<&str>) =
                rest.iter().partition(|arg| arg.starts_with("--jobs="));
            let specs = specs(&rest).map_err(|_| EXPECTED)?;
            require(counts.len() <= 1 && !specs.is_empty(), EXPECTED)?;
            let count = counts.first().and_then(|arg| arg.strip_prefix("--jobs="));
            let options = collect::Options {
                jobs: count.map(jobs).transpose()?,
                ..collect::Options::default()
            };
            let result = readiness::collect_planned(&plan, &specs, options, &replay::replay)?;
            report(result.text())
        }
        ["--preflight", rest @ ..] => {
            let specs = specs(rest)?;
            let mut scope = readiness::preflight(&plan)?;
            if !specs.is_empty() {
                let options = collect::Options {
                    plan_only: true,
                    ..collect::Options::default()
                };
                let inventories: Result<Vec<Json>> = specs
                    .iter()
                    .map(|spec| collect::collect(spec, options, &replay::replay))
                    .collect();
                scope.extend(readiness::compare_inputs(&plan, &inventories?)?);
            }
            let matched = scope["inputsMatch"].bool() != Some(false);
            Ok(Report {
                text: scope.pretty(),
                passed: scope["scopeComplete"].truthy() && matched,
            })
        }
        proofs => {
            let parts: Option<Vec<&str>> =
                proofs.iter().map(|arg| option(arg, "--proof")).collect();
            let parts = parts.ok_or("Invalid arguments")?;
            let reports = reports(file, &plan)?;
            let parts: Result<Vec<Json>> = parts.into_iter().map(|p| read(Path::new(p))).collect();
            let parts = parts?;
            let combined = match &parts[..] {
                [] => None,
                [part] => Some(part.clone()),
                _ => Some(proof::combine(&parts)?),
            };
            let result = readiness::evaluate(&plan, &reports, combined.as_ref())?;
            Ok(Report {
                text: result.pretty(),
                passed: result["ready"].truthy(),
            })
        }
    }
}

fn measure(args: &[&str]) -> Result<Report> {
    let [assessment, pairs] = args else {
        return Err(MEASURE.into());
    };
    let (assessment, pairs) = (Path::new(assessment), Path::new(pairs));
    let directory = measure::directory(pairs)?;
    let result = measure::compare(&read(assessment)?, &read(pairs)?, &directory)?;
    report(result.pretty())
}

fn load(args: &[&str]) -> Result<Report> {
    let [file, binary, rest @ ..] = args else {
        return Err(LOAD.into());
    };
    let mut options = load::Options::default();
    for arg in rest {
        let option = match *arg {
            "--map-rss" => &mut options.map_rss,
            "--observe-inputs" => &mut options.observe_inputs,
            _ => return Err(LOAD.into()),
        };
        require(!std::mem::replace(option, true), LOAD)?;
    }
    let file = Path::new(file);
    let inventory = read(file)?;
    let reports = reports(file, &inventory)?;
    require(
        readiness::compare_inputs(&inventory, &reports)?["inputsMatch"].truthy(),
        "Reports do not match the load inventory",
    )?;
    let assessment = readiness::evaluate(&inventory, &reports, None)?;
    let hash = inventory["binaryHash"].str().unwrap_or_default();
    let mut result = obj! {
        "version" => 1.0,
        "campaign" => &assessment["campaign"],
        "cases" => Vec::<Json>::new(),
    };
    result.extend(load::measure(
        &absolute(binary)?,
        hash,
        load::Scale::RELEASE,
        options,
    )?);
    report(result.text())
}

fn run(args: &[String]) -> Result<Report> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match &args[..] {
        ["coverage", rest @ ..] => coverage(rest),
        ["digest", rest @ ..] => digest(rest),
        ["readiness", rest @ ..] => readiness(rest),
        ["measure", rest @ ..] => measure(rest),
        ["load", rest @ ..] => load(rest),
        _ => Err([COVERAGE, DIGEST, READINESS, MEASURE, LOAD]
            .join("\n")
            .into()),
    }
}

/// Prints a result to `out` or an error to `err`. True only for a printed, passed check.
fn finish(result: Result<Report>, out: &mut impl Write, err: &mut impl Write) -> bool {
    match result {
        Ok(report) => writeln!(out, "{}", report.text).is_ok() && report.passed,
        Err(error) => {
            let _ = writeln!(err, "{error}");
            false
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let worker = thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || run(&args));
    let result = worker
        .map_err(Error::from)
        .and_then(|worker| worker.join().map_err(|_| "Evidence command panicked")?);
    if finish(result, &mut io::stdout(), &mut io::stderr()) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
