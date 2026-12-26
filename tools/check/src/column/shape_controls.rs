//! Three independent host series. The first successful host supplies the
//! column row, while the matrix retains both platforms for a shared clip.
mod android;
mod archive;
mod mac;
mod replay;
#[cfg(test)]
mod tests;

use super::{Host, Proofs, Result, Row, apple::UNITS, apple_controls as controls};
use controls::VIEWS;
use std::{collections::BTreeMap, fs, path::Path};

const BASE: &str = "a8166bb9009f0f22dcbed40188b4d7dfb6cabb7a";
const ANDROID: &str = "android-shapes";
pub(crate) const TILES: &str = "swiftui-overflow-tiles";
pub(crate) const LINES: &str = "mac-appkit-explicit-gaps";
pub(super) const HOSTS: [&str; 3] = [ANDROID, TILES, LINES];
pub(crate) const SHAPES: &str = ".github/pr-evidence/android-shapes/host.tsv";
pub(crate) const FORMS: &str = ".github/pr-evidence/apple-treatments/forms.tsv";
pub(crate) const SCORES: &str = ".github/pr-evidence/apple-lines/scores.tsv";
const RADIUS: &str = "overflowClipRadius";

fn lengths() -> impl Iterator<Item = String> {
    "px rem em pt dp vw vh svw svh lvw lvh dvw dvh vmin vmax cqw cqh cqi cqb cqmin cqmax sp"
        .split_whitespace()
        .chain(UNITS)
        .map(|u| format!("length:{u}"))
        .chain(["clamp".into()])
}

// Droid Sans Fallback. The two local faces are 16 and 23, with an
// independent 18 unit root in both fixtures. Values are binary fractions.
fn basis(unit: &str, android: bool) -> Option<f64> {
    let own = if android {
        [8.8125, 8.5625, 11.4375, 16., 21.]
    } else {
        [12.66796875, 12.30859375, 16.44140625, 23., 30.]
    };
    let root = [9.9140625, 9.6328125, 12.8671875, 18., 24.];
    UNITS
        .into_iter()
        .zip(own.into_iter().chain(root))
        .find(|(u, _)| *u == unit)
        .map(|(_, n)| n)
}

type Findings = BTreeMap<String, String>;

fn series(set: &mut Proofs, host: &str, source: &str, findings: Findings) {
    set.hosts.insert(
        host.into(),
        Host {
            host: host.into(),
            source: source.into(),
            options: vec![],
        },
    );
    for (cell, note) in findings {
        let key = format!("{host} {cell}");
        set.series.insert(
            key.clone(),
            VIEWS
                .map(|view| (format!("{}x", view.replace('-', "@")), "equal".into()))
                .into(),
        );
        set.cells.insert(key, note);
    }
}

fn audited() -> Result<Proofs> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    archive::check(&root)?;
    let mut set = Proofs::default();
    series(
        &mut set,
        ANDROID,
        "Android layoutlib 17.1.1, Canvas clip tiles and GradientDrawable dashed strokes, paired programs archived 2026-12-27 KST",
        android::read(&root.join(".github/pr-evidence/android-shapes"))?,
    );
    series(
        &mut set,
        TILES,
        "macOS 26.5 SwiftUI ImageRenderer, descendant tile visibility only, paired programs archived 2026-12-27 KST",
        mac::read(&root.join(".github/pr-evidence/apple-treatments"), false)?,
    );
    series(
        &mut set,
        LINES,
        "macOS 26.5 AppKit TextKit 1, explicit interline gaps in Droid Sans Fallback with zero intrinsic leading, archived 2026-12-27 KST",
        mac::read(&root.join(".github/pr-evidence/apple-lines"), true)?,
    );
    Ok(set)
}

pub(super) fn comparison<'a>(host: &str, cell: &'a str, detail: String) -> Row<'a> {
    let (fixture, mapping) = match host {
        ANDROID if cell.starts_with("style.overflowClipRadius=") => (
            SHAPES,
            "Android rounded clip of twelve descendant tiles, excluding filled edge coverage",
        ),
        ANDROID => (
            SHAPES,
            "Android explicit dash length or gap at fixed stroke width and fixed companion parameter",
        ),
        TILES => (
            FORMS,
            "SwiftUI rounded clip of twelve descendant tiles, excluding filled edge coverage",
        ),
        LINES => (
            SCORES,
            "AppKit three-line text with explicit 8 and 16 point gaps, excluding system leading",
        ),
        _ => unreachable!("unknown shape comparison host"),
    };
    Row {
        cell,
        status: "supported",
        mapping: Some(mapping.into()),
        fixture: Some(fixture.into()),
        check: Some("cargo run --locked --quiet -p dui-check -- shape-controls".into()),
        reason: None,
        detail: Some(detail),
    }
}

fn check(proofs: &Proofs, required: &Proofs) -> Result {
    controls::check(proofs, required)?;
    for name in required.cells.keys() {
        let (_, cell) = name.split_once(' ').ok_or("invalid comparison name")?;
        if proofs.cells.keys().any(|k| {
            k.split_once(' ')
                .is_some_and(|(host, id)| id == cell && !HOSTS.contains(&host))
        }) {
            return Err(format!("prior host declaration for {cell} needs review").into());
        }
    }
    Ok(())
}

pub(super) fn verify(proofs: &Proofs, web: &serde_json::Value) -> Result {
    // Legacy snapshots have none of these observations. Never silently add
    // them during a normal column write. A partial registration is invalid.
    if !proofs
        .hosts
        .iter()
        .any(|(key, h)| HOSTS.contains(&key.as_str()) || HOSTS.contains(&h.host.as_str()))
        && !proofs.cells.keys().chain(proofs.series.keys()).any(|k| {
            k.split_once(' ')
                .is_some_and(|(host, _)| HOSTS.contains(&host))
        })
    {
        return Ok(());
    }
    let required = audited()?;
    let inventory: BTreeMap<_, _> = super::inventory(web)?.into_iter().collect();
    for name in required.cells.keys() {
        let (_, cell) = name.split_once(' ').ok_or("missing shape cell")?;
        if inventory
            .get(cell)
            .is_none_or(|r| r["status"] != "unsupported" || r["reason"] != super::NO_PROOF)
        {
            return Err(format!("ineligible web cell {cell}").into());
        }
    }
    check(proofs, &required)
}

pub(crate) fn run(record: bool) -> Result {
    let original = fs::read(super::LEDGER)?;
    let mut proofs: Proofs = serde_json::from_slice(&original)?;
    let required = audited()?;
    if record {
        controls::history::preserve(&proofs, BASE, (45, 2544, 303, 6042))?;
    }
    controls::register(&mut proofs, &required)?;
    super::validate_proofs(&proofs)?;
    replay::run()?;
    let cells = required
        .cells
        .keys()
        .filter_map(|k| k.split_once(' ').map(|(_, c)| c))
        .collect::<std::collections::BTreeSet<_>>();
    println!(
        "Verified {} host observations for {} distinct cells",
        required.cells.len(),
        cells.len()
    );
    if record {
        // Never replace a concurrent registration while the hosts ran.
        if original != fs::read(super::LEDGER)? {
            return Err("platform ledger changed during replay".into());
        }
        check(&proofs, &audited()?)?;
        fs::write(
            super::LEDGER,
            format!("{}\n", serde_json::to_string_pretty(&proofs)?),
        )?;
    }
    Ok(())
}
