//! Fixed-color SwiftUI and detached AppKit controls. The SDK supplies the
//! reference. Only the model uses inheritance, tokens and font-relative units.
mod measurements;
#[cfg(test)]
mod tests;

use super::{Host, Proofs, Result, Row, apple, apple_controls as controls};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

const BASE: &str = "8ec21b6f27d7df822c611ff5a2aa864a9608e79b";
const DIR: &str = ".github/pr-evidence/apple-safe";
pub(crate) const SAFE: &str = "swiftui-safe-area";
pub(crate) const OVERLAY: &str = "mac-appkit-anchored-overlay";
pub(super) const HOSTS: [&str; 2] = [SAFE, OVERLAY];
pub(crate) const DIRECT: &str = ".github/pr-evidence/apple-safe/effects.tsv";
pub(crate) const EDGES: &str = ".github/pr-evidence/apple-safe/after.tsv";
pub(crate) const METRICS: &str = ".github/pr-evidence/apple-safe/metrics.tsv";
const SIDES: [&str; 4] = ["Left", "Right", "Top", "Bottom"];
const INSETS: [&str; 7] = [
    "start",
    "end",
    "top",
    "bottom",
    "start end",
    "all",
    "container",
];
const PLACES: [&str; 4] = ["start", "end", "over", "bottom"];

fn archive() -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    for sub in ["", "captures", "before", "after"] {
        for file in fs::read_dir(root.join(DIR).join(sub))? {
            let path = file?.path();
            if matches!(
                path.extension().and_then(|s| s.to_str()),
                Some("swift" | "mts" | "sh" | "png" | "tsv" | "mp4")
            ) {
                files.push(path);
            }
        }
    }
    files.extend(
        [
            ".github/pr-evidence/apple-arrows/render.mts",
            ".github/pr-evidence/apple-metrics/inputs.mts",
            ".github/pr-evidence/apple-metrics/reference.swift",
            "adapters/render-gpui/fonts/DroidSansFallback.ttf",
            ".github/pr-evidence/appkit-ticks/scores.tsv",
        ]
        .map(|p| root.join(p)),
    );
    files.sort_by_key(|p| p.to_string_lossy().replace('\\', "/"));
    let mut hash = Sha256::new();
    for path in files {
        hash.update(
            path.strip_prefix(&root)?
                .to_string_lossy()
                .replace('\\', "/"),
        );
        hash.update(Sha256::digest(fs::read(path)?));
    }
    let actual = format!("{:x}", hash.finalize());
    if actual != "91e750ff40dcf9471f78bd47f3e115697848a2b78968256faa3671b10d19a393" {
        return Err(format!("changed Apple safe-area evidence {actual}").into());
    }
    measurements::verify(&root.join(DIR))
}

fn expected() -> Proofs {
    let mut ledger = Proofs::default();
    for (host, source) in [
        (
            SAFE,
            "macOS SwiftUI ImageRenderer, explicit asymmetric container padding in both writing directions (light)",
        ),
        (
            OVERLAY,
            "Detached macOS AppKit overlay, Auto Layout constraints painted by CARenderer in both writing directions (fixed colors)",
        ),
    ] {
        ledger.hosts.insert(
            host.into(),
            Host {
                host: host.into(),
                source: source.into(),
                options: vec![],
            },
        );
    }
    let mut add = |host: &str, cell: String, finding: String| {
        let key = format!("{host} style.{cell}");
        ledger.cells.insert(key.clone(), finding);
        ledger.series.insert(
            key,
            controls::VIEWS
                .map(|v| (format!("{}x", v.replace('-', "@")), "equal".into()))
                .into(),
        );
    };
    for word in INSETS {
        add(
            SAFE,
            format!("safeAreaInsets={word}"),
            format!(
                "shown in SwiftUI ignoring {word} with asymmetric container insets and no keyboard"
            ),
        );
    }
    for form in ["token", "inherit"] {
        add(
            SAFE,
            format!("safeAreaInsets={form}"),
            format!("same picture as the proven SwiftUI top and bottom edges with {form}"),
        );
    }
    for word in PLACES {
        add(
            OVERLAY,
            format!("anchorPlacement={word}"),
            format!("shown in custom AppKit overlay constrained to {word}"),
        );
    }
    for side in SIDES {
        let prop = format!("placementMargin{side}");
        add(
            OVERLAY,
            format!("{prop}=length:dp"),
            format!("shown in detached AppKit {prop} at 40 and 60 points"),
        );
        for unit in apple::UNITS {
            add(
                OVERLAY,
                format!("{prop}=length:{unit}"),
                format!(
                    "same picture as the proven AppKit {prop} with 40 and 60 points expressed in {unit}"
                ),
            );
        }
    }
    ledger
}

pub(super) fn comparison<'a>(host: &str, cell: &'a str, detail: String) -> Row<'a> {
    let fixture = if matches!(
        cell,
        "style.safeAreaInsets=start" | "style.safeAreaInsets=end"
    ) {
        EDGES
    } else if cell.starts_with("style.placementMargin") && !cell.ends_with(":dp") {
        METRICS
    } else {
        DIRECT
    };
    let mapping = if host == SAFE {
        "SwiftUI ignores selected container edges without a keyboard"
    } else {
        "Explicit anchor or edge clearance on a detached AppKit overlay"
    };
    Row {
        cell,
        status: "supported",
        mapping: Some(mapping.into()),
        fixture: Some(fixture.into()),
        check: Some("cargo run --locked --quiet -p dui-check -- apple-safe".into()),
        reason: None,
        detail: Some(detail),
    }
}

pub(super) fn verify(proofs: &Proofs) -> Result {
    archive()?;
    controls::check(proofs, &expected())
}

pub(crate) fn run(record: bool) -> Result {
    controls::execute(record, DIR, |proofs| {
        controls::history::preserve(proofs, BASE, (43, 2487, 246, 6042))?;
        controls::register(proofs, &expected())
    })
}
