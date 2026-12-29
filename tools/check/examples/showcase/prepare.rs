//! Pinned inputs for explicit demo generation. Verification never installs or runs project code.
use crate::{
    Result,
    args::Args,
    catalog::{self, Kind, Project, is_relative},
    command, files,
};
use regex::bytes::Regex;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const GIT_LIMIT: u64 = 32 * 1024 * 1024;

fn git(root: &Path, args: &[&str]) -> Result<String> {
    command::output(
        Command::new("git")
            .arg("--no-optional-locks")
            .args(args)
            .current_dir(root),
        Duration::from_secs(1800),
        GIT_LIMIT,
    )
}

/// Rejects a link in any intermediate directory, including the application root of a monorepo.
fn directory(root: &Path, relative: &str) -> Result<PathBuf> {
    let invalid = || format!("Invalid showcase directory: {relative}");
    ensure!(is_relative(relative), "{}", invalid());
    let joined = |root: &Path| match relative {
        "." => root.to_owned(),
        _ => root.join(relative),
    };
    let dir = joined(root);
    let real = dir.canonicalize().map_err(|_| invalid())?;
    ensure!(
        real == joined(&root.canonicalize()?) && real.is_dir(),
        "{}",
        invalid()
    );
    Ok(dir)
}

struct Source {
    tracked_changes: u64,
    tracked_diff_sha256: Option<String>,
}

fn source(spec: &Project, dir: &Path) -> Result<Source> {
    let key = &spec.key;
    ensure!(
        Path::new(git(dir, &["rev-parse", "--show-toplevel"])?.trim()) == dir.canonicalize()?,
        "{key}: expected a Git checkout root"
    );
    ensure!(
        git(dir, &["rev-parse", "HEAD"])?.trim() == spec.commit
            && git(dir, &["remote", "get-url", "origin"])?.trim() == spec.repo,
        "{key}: repository or revision does not match pin"
    );
    let file = dir.join(&spec.license_file);
    let license = if files::is_plain_file(&file) {
        files::read(&file)?
    } else {
        Vec::new()
    };
    ensure!(
        files::hex(&license) == spec.license_sha256
            && Regex::new(r"(?i-u)\bMIT License\b")?.is_match(&license),
        "{key}: missing or changed MIT license"
    );
    let diff = |options: &[&str]| {
        let mut args = vec!["diff", "--no-ext-diff", "--no-textconv"];
        args.extend(options);
        args.extend(["HEAD", "--"]);
        git(dir, &args)
    };
    let changed = diff(&["--name-only", "-z"])?;
    let tracked_changes = changed.split('\0').filter(|s| !s.is_empty()).count() as u64;
    Ok(Source {
        tracked_changes,
        tracked_diff_sha256: if tracked_changes == 0 {
            None
        } else {
            Some(files::hex(diff(&["--binary"])?))
        },
    })
}

/// Hashes the complete build, including assets outside the output that preview servers serve.
/// File identities are portable across checkouts. Only transient Next server state is ignored.
pub(crate) fn build_digest(spec: &Project, root: &Path) -> Result<String> {
    directory(root, &spec.static_subdir)?;
    let mut hash = Sha256::new();
    visit(spec, root, &spec.static_subdir, &mut hash)?;
    let extra = match spec.kind {
        Kind::NextStart => Some("public"),
        Kind::VitePreview => Some("static"),
        Kind::Static => None,
    };
    if let Some(extra) = extra.filter(|name| root.join(name).exists()) {
        visit(spec, root, extra, &mut hash)?;
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn visit(spec: &Project, root: &Path, relative: &str, hash: &mut Sha256) -> Result {
    let path = root.join(relative);
    let info = fs::symlink_metadata(&path)?;
    if info.is_dir() {
        let mut names = fs::read_dir(&path)?
            .map(|entry| {
                entry?
                    .file_name()
                    .into_string()
                    .map_err(|name| format!("{}: unsupported file name {name:?}", spec.key).into())
            })
            .collect::<Result<Vec<_>>>()?;
        // The recorded digests order names by UTF-16 code units.
        names.sort_by_cached_key(|name| name.encode_utf16().collect::<Vec<_>>());
        for name in names {
            let child = format!("{relative}/{name}");
            let transient = spec.kind == Kind::NextStart
                && child
                    .strip_prefix(&spec.static_subdir)
                    .and_then(|s| s.strip_prefix('/'))
                    .is_some_and(|name| {
                        matches!(
                            name,
                            "dev" | "cache" | "trace" | "trace-build" | "server/route-cache"
                        )
                    });
            if !transient {
                visit(spec, root, &child, hash)?;
            }
        }
    } else {
        ensure!(
            info.is_file(),
            "{}: unsupported link or special file in build: {relative}",
            spec.key
        );
        hash.update(serde_json::to_vec(&[relative, &files::digest(&path)?])?);
        hash.update(b"\n");
    }
    Ok(())
}

pub(crate) struct Build {
    pub(crate) checkout: PathBuf,
    pub(crate) project_root: PathBuf,
    pub(crate) build_root: PathBuf,
    pub(crate) digest: String,
    pub(crate) tracked_changes: u64,
    pub(crate) tracked_diff_sha256: Option<String>,
}

pub(crate) fn verify(spec: &Project, checkout: &Path) -> Result<Build> {
    let checkout = std::path::absolute(checkout)?;
    let source = source(spec, &checkout)?;
    let project_root = directory(&checkout, &spec.subdir)?;
    let build_root = directory(&project_root, &spec.static_subdir)?;
    let (names, directories): (&[&str], &[&str]) = match spec.kind {
        Kind::Static => (&["index.html"], &[]),
        Kind::VitePreview => (&[], &["client", "server"]),
        Kind::NextStart => (&["BUILD_ID"], &["static", "server"]),
    };
    for name in names {
        let file = build_root.join(name);
        ensure!(
            files::is_plain_file(&file) && fs::metadata(&file)?.len() > 0,
            "{}: incomplete build, missing {name}",
            spec.key
        );
    }
    for name in directories {
        let dir = build_root.join(name);
        ensure!(
            fs::symlink_metadata(&dir).is_ok_and(|info| info.is_dir())
                && fs::read_dir(&dir)?.next().is_some(),
            "{}: incomplete build, missing {name}",
            spec.key
        );
    }
    Ok(Build {
        digest: build_digest(spec, &project_root)?,
        checkout,
        project_root,
        build_root,
        tracked_changes: source.tracked_changes,
        tracked_diff_sha256: source.tracked_diff_sha256,
    })
}

/// Only run explicitly in a disposable build directory. No shell or branch tip is used.
pub(crate) fn checkout(spec: &Project, cache: &Path) -> Result<PathBuf> {
    catalog::validate(std::slice::from_ref(spec))?;
    let dir = std::path::absolute(cache)?.join(&spec.key);
    if !dir.exists() {
        fs::create_dir_all(&dir)?;
        git(&dir, &["init", "--quiet"])?;
        git(&dir, &["remote", "add", "origin", &spec.repo])?;
        git(&dir, &["fetch", "--depth=1", "origin", &spec.commit])?;
        git(&dir, &["checkout", "--quiet", "--detach", &spec.commit])?;
    }
    ensure!(
        source(spec, &dir)?.tracked_changes == 0
            && git(&dir, &["ls-files", "--others", "--exclude-standard"])?
                .trim()
                .is_empty(),
        "{}: prepare requires an unmodified checkout",
        spec.key
    );
    directory(&dir, &spec.subdir)?;
    Ok(dir)
}

fn step(spec: &Project, dir: &Path, command: &[String], build: bool) -> Result {
    let (program, args) = command.split_first().ok_or("Missing project command")?;
    let mut child = Command::new(program);
    child
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        // Standard output carries this tool's own records.
        .stdout(std::io::stderr())
        .env("CI", "true")
        .env("BROWSER", "none")
        .env("NEXT_TELEMETRY_DISABLED", "1");
    if build {
        child.envs(&spec.build_env);
    }
    let status = child
        .status()
        .map_err(|error| format!("{}: {program}: {error}", spec.key))?;
    ensure!(status.success(), "{}: {program} failed: {status}", spec.key);
    Ok(())
}

/// `checkout` establishes the revision, license and clean source before the install.
pub(crate) fn install(spec: &Project, dir: &Path) -> Result {
    let modules = dir.join("node_modules");
    if modules.exists() {
        directory(dir, "node_modules")?;
        if fs::read_dir(&modules)?.next().is_some() {
            return Ok(());
        }
    }
    step(spec, dir, &spec.install, false)
}

pub(crate) fn build(spec: &Project, dir: &Path) -> Result {
    for command in &spec.build {
        step(spec, dir, command, true)?;
    }
    Ok(())
}

pub(crate) fn prepare(spec: &Project, cache: &Path) -> Result<Build> {
    let dir = checkout(spec, cache)?;
    install(spec, &dir)?;
    build(spec, &dir)?;
    verify(spec, &dir)
}

pub(crate) fn run(args: &[String]) -> Result {
    const MODES: [&str; 4] = ["verify-only", "checkout", "build", "rebuild"];
    let args = Args::parse(args, &["root"], &MODES)?;
    let root = Path::new(args.required("root")?);
    let modes: Vec<_> = MODES.into_iter().filter(|mode| args.flag(mode)).collect();
    let [mode] = modes[..] else {
        return Err(crate::USAGE.into());
    };
    let keys = args.rest.iter().map(String::as_str).collect::<Vec<_>>();
    for spec in catalog::select(catalog::projects()?, (!keys.is_empty()).then_some(keys))? {
        let built = match mode {
            // The first half of a build, for a caller that captures a running server.
            "checkout" => {
                let dir = checkout(&spec, root)?;
                install(&spec, &dir)?;
                println!("{}", json!({"key":spec.key,"checkout":dir}));
                continue;
            }
            // The second half. The caller's own files can already be in the checkout.
            "rebuild" => {
                build(&spec, &std::path::absolute(root)?.join(&spec.key))?;
                continue;
            }
            "build" => prepare(&spec, root)?,
            _ => verify(&spec, &root.join(&spec.key))?,
        };
        println!(
            "{}",
            json!({
                "key": spec.key,
                "commit": spec.commit,
                "buildDigest": built.digest,
                "trackedChanges": built.tracked_changes,
                "trackedDiffSha256": built.tracked_diff_sha256,
            })
        );
    }
    Ok(())
}
