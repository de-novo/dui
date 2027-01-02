use crate::{Package, Result, output, packages};
use regex::Regex;
use serde::Serialize;
use std::{fs, process::Command};

const STABLE: &str = r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$";
const NOTES: [&str; 3] = [
    "CHANGELOG.md",
    "docs/ko/changelog.md",
    "docs/zh-CN/changelog.md",
];

pub fn check(published: bool) -> Result {
    let workspace = packages("Cargo.toml")?;
    let version = &workspace
        .iter()
        .find(|p| p.name == "dui")
        .ok_or("missing dui")?
        .version;
    let stable = Regex::new(STABLE)?;
    if !stable.is_match(version) {
        return Err(format!("expected a stable version, got {version}").into());
    }
    let desktop = packages("apps/desktop/Cargo.toml")?;
    for (file, members) in [
        ("Cargo.lock", &workspace),
        ("apps/desktop/Cargo.lock", &desktop),
    ] {
        let lock = fs::read_to_string(file)?;
        for pkg in members {
            check_package(version, file, &lock, pkg)?;
        }
    }
    let latest = published
        .then(|| output(Command::new("sh").args(["scripts/install", "--print-ref"])))
        .transpose()?;
    let mut previous = None;
    for file in NOTES {
        let contents = fs::read_to_string(file)?;
        let headings = contents
            .lines()
            .filter(|s| s.starts_with("## ["))
            .collect::<Vec<_>>();
        if previous
            .as_ref()
            .is_some_and(|old: &Vec<String>| *old != headings)
        {
            return Err(file.into());
        }
        check_notes(
            file,
            version,
            &contents,
            &headings,
            latest.as_deref().map(str::trim),
            &stable,
        )?;
        previous = Some(headings.into_iter().map(str::to_owned).collect());
    }
    #[derive(Serialize)]
    struct Report<'a> {
        version: &'a str,
        crates: Vec<&'a str>,
        notes: [&'a str; 3],
    }
    let crates = workspace
        .iter()
        .chain(&desktop)
        .map(|p| p.name.as_str())
        .collect();
    println!(
        "{}",
        serde_json::to_string(&Report {
            version,
            crates,
            notes: NOTES
        })?
    );
    Ok(())
}

fn check_package(version: &str, file: &str, lock: &str, pkg: &Package) -> Result {
    if pkg.version != version {
        return Err(pkg.name.clone().into());
    }
    let name = format!("\nname = \"{}\"\n", pkg.name);
    let block = lock
        .split("[[package]]")
        .skip(1)
        .find(|s| s.contains(&name) && !s.contains("\nsource = "));
    if !block.is_some_and(|s| s.contains(&format!("\nversion = \"{version}\"\n"))) {
        return Err(format!("{file}: {}", pkg.name).into());
    }
    Ok(())
}

// Stable components have no leading zeros, so length then digits gives numeric order.
fn components(version: &str) -> impl Iterator<Item = (usize, &str)> {
    version.split('.').map(|part| (part.len(), part))
}

fn check_notes(
    file: &str,
    version: &str,
    contents: &str,
    headings: &[&str],
    latest: Option<&str>,
    stable: &Regex,
) -> Result {
    let pending = format!("## [Unreleased] — v{version}");
    if headings == [pending.as_str()] {
        if latest.is_some_and(|tag| tag != "main") {
            return Err(format!("{file}: expected no published stable tag").into());
        }
        if !contents
            .lines()
            .any(|line| line == "[Unreleased]: https://github.com/de-novo/dui/commits/main")
        {
            return Err(format!("{file}: missing initial Unreleased history").into());
        }
        return Ok(());
    }
    let dated = Regex::new(r"^## \[(v[^\]]+)\] - [0-9]{4}-[0-9]{2}-[0-9]{2}$")?;
    let release = headings
        .get(1)
        .and_then(|s| dated.captures(s))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .filter(|s| stable.is_match(&s[1..]))
        .ok_or_else(|| format!("{file}: missing latest dated release"))?;
    let pending = headings[0] == pending;
    if !pending && (headings[0] != "## [Unreleased]" || release[1..] != *version) {
        return Err(format!(
            "{file}: workspace version must match the pending or released version"
        )
        .into());
    }
    let comparison = format!("/compare/{release}...HEAD");
    if !contents
        .lines()
        .any(|s| s.starts_with("[Unreleased]: ") && s.ends_with(&comparison))
    {
        return Err(format!("{file}: Unreleased comparison").into());
    }
    let awaiting_tag = |tag: &str| {
        release[1..] == *version
            && (tag == "main"
                || tag.strip_prefix('v').is_some_and(|remote| {
                    stable.is_match(remote) && components(remote).lt(components(version))
                }))
    };
    if let Some(tag) = latest
        && tag != release
        && !awaiting_tag(tag)
        && !(pending && tag == format!("v{version}"))
    {
        return Err(format!("{file}: latest install ref {tag} disagrees with {release}").into());
    }
    Ok(())
}

#[test]
fn first_pending_version_requires_an_unreleased_history_and_no_stable_tag() {
    let stable = Regex::new(".*").expect("valid");
    let notes = "[Unreleased]: https://github.com/de-novo/dui/commits/main";
    let check = |version: &str, body: &str, latest: Option<&str>| {
        check_notes(
            "CHANGELOG.md",
            version,
            body,
            &["## [Unreleased] — v0.0.1"],
            latest,
            &stable,
        )
    };
    assert!(check("0.0.1", notes, Some("main")).is_ok());
    assert!(check("0.0.1", notes, None).is_ok());
    assert!(check("0.0.1", "", Some("main")).is_err());
    assert!(check("0.0.2", notes, Some("main")).is_err());
    assert!(check("0.0.1", notes, Some("v0.2.1")).is_err());
}

#[test]
fn wrong_workspace_version() {
    let error = check_notes(
        "CHANGELOG.md",
        "0.2.1",
        "",
        &["## [Unreleased]", "## [v0.2.0] - 2026-12-01"],
        None,
        &Regex::new(".*").expect("valid"),
    )
    .expect_err("wrong version");
    assert_eq!(
        error.to_string(),
        "CHANGELOG.md: workspace version must match the pending or released version"
    );
}

#[test]
fn dated_workspace_release_can_await_its_tag() {
    let stable = Regex::new(STABLE).expect("valid");
    let check = |version: &str, heading: &str, tag: &str| {
        check_notes(
            "CHANGELOG.md",
            version,
            "[Unreleased]: https://github.com/de-novo/dui/compare/v1.10.9...HEAD",
            &[heading, "## [v1.10.9] - 2027-01-03"],
            Some(tag),
            &stable,
        )
    };
    for tag in ["main", "v0.99.99", "v1.9.99", "v1.10.8", "v1.10.9"] {
        assert!(check("1.10.9", "## [Unreleased]", tag).is_ok(), "{tag}");
    }
    for tag in [
        "v1.10.10",
        "v1.11.0",
        "v2.0.0",
        "v1.09.0",
        "v1.9.0-rc.1",
        "other",
    ] {
        assert!(check("1.10.9", "## [Unreleased]", tag).is_err(), "{tag}");
    }
    let pending = "## [Unreleased] — v1.11.0";
    for tag in ["main", "v1.9.0", "v1.12.0"] {
        assert!(check("1.11.0", pending, tag).is_err(), "{tag}");
    }
    assert!(check("1.11.0", pending, "v1.10.9").is_ok());
}
