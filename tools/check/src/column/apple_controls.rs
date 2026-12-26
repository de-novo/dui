//! Offscreen, measured model comparisons. Only the sibling, alignment,
//! priority and frame controls share an AppKit host.
pub(super) mod history;
mod measure;
#[cfg(test)]
mod tests;

use super::{Host, Proofs, Result, Row};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) const APPKIT: &str = "mac-appkit-detached-controls";
pub(crate) const CLIPS: &str = "swiftui-concentric-tiles";
pub(crate) const LAYERS: &str = "mac-core-graphics-layers";
pub(crate) const FIXTURE: &str = ".github/pr-evidence/apple-proof/forms.tsv";
pub(crate) const BLENDS: &str = ".github/pr-evidence/apple-proof/blends.tsv";
pub(super) const VIEWS: [&str; 4] = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"];
pub(super) const HOSTS: [&str; 3] = [APPKIT, CLIPS, LAYERS];
const DIR: &str = ".github/pr-evidence/apple-proof";
const LEGACY: &str = ".github/pr-evidence/apple-inheritance/scores.tsv";

fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    Ok(fs::read_dir(dir)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?)
}

// Pin raw references, SDK code, model construction, measurements and negative
// controls together. Neither a new row nor a replacement PNG suffices.
fn archive() -> Result {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![root.join("adapters/render-gpui/fonts/DroidSansFallback.ttf")];
    for dir in ["apple-proof", "apple-inheritance", "apple-metrics"] {
        let base = root.join(".github/pr-evidence").join(dir);
        if dir == "apple-metrics" {
            files
                .extend(["batch.mts", "inputs.mts", "reference.swift"].map(|name| base.join(name)));
            files.extend(entries(&base.join("sizing"))?);
        } else {
            files.extend(entries(&base)?.into_iter().filter(|p| {
                p.is_file()
                    && matches!(
                        p.extension().and_then(|s| s.to_str()),
                        Some("mts" | "swift" | "sh" | "tsv")
                    )
            }));
        }
        files.extend(entries(&base.join("captures"))?);
    }
    files.sort_by_key(|p| p.to_string_lossy().replace('\\', "/"));
    let mut digest = Sha256::new();
    for file in files {
        digest.update(
            file.strip_prefix(&root)?
                .to_string_lossy()
                .replace('\\', "/"),
        );
        digest.update(Sha256::digest(fs::read(file)?));
    }
    let actual = format!("{:x}", digest.finalize());
    if actual != "4fa1ecc2a39234591eed8cb7859bc1c5bcac99e00e1a4ec28501793484216ae5" {
        return Err(format!("changed Apple control archive {actual}").into());
    }
    measure::trials(
        &fs::read_to_string(root.join(LEGACY))?,
        &fs::read_to_string(root.join(FIXTURE))?,
    )?;
    measure::layers(&fs::read_to_string(root.join(BLENDS))?)
}

fn expected() -> Proofs {
    let mut set = Proofs::default();
    for (name, source) in [
        (
            APPKIT,
            "Detached macOS AppKit controls, NSView Auto Layout and frame inputs painted by CARenderer",
        ),
        (
            CLIPS,
            "macOS SwiftUI ImageRenderer, visibility of twelve tiles clipped by ConcentricRectangle at 40 and 88 pt",
        ),
        (
            LAYERS,
            "macOS Core Graphics, completed source bitmap in an isolated group at 80% opacity",
        ),
    ] {
        set.hosts.insert(
            name.into(),
            Host {
                host: name.into(),
                source: source.into(),
                options: vec![],
            },
        );
    }
    let mut add = |host: &str, cell: String, finding: String| {
        let key = format!("{host} style.{cell}");
        set.cells.insert(key.clone(), finding);
        set.series.insert(
            key,
            VIEWS
                .map(|v| (format!("{}x", v.replace('-', "@")), "equal".into()))
                .into(),
        );
    };
    for property in measure::insets().chain(measure::PRIORITIES).chain([
        "edgeConstraint",
        "zIndex",
        "left",
        "top",
    ]) {
        let control = match property {
            "edgeConstraint" => "absolute position, sibling edges, centers and dimensions",
            "zIndex" => "overlapping layers",
            "top" | "left" => "frame origin",
            _ if property.starts_with("optical") => "alignment rectangles in both directions",
            _ => "intrinsic content priorities",
        };
        add(
            APPKIT,
            format!("{property}=inherit"),
            format!(
                "same picture as the proven detached AppKit {property} ({control}) with the child inheriting each setting"
            ),
        );
    }
    for form in super::apple::UNITS
        .map(|u| format!("length:{u}"))
        .into_iter()
        .chain(["inherit".into()])
    {
        add(CLIPS,format!("concentricCornerMinimum={form}"),"same picture as the proven SwiftUI concentric tile visibility (light) with 40 and 88 dp".into());
    }
    for mode in measure::BLENDS {
        add(
            LAYERS,
            format!("blendMode={mode}"),
            format!("shown in isolated Core Graphics layer {mode} (light)"),
        );
    }
    set
}

fn owned(required: &Proofs, key: &str) -> bool {
    key.split_once(' ')
        .is_some_and(|(h, _)| required.hosts.contains_key(h))
}

pub(super) fn check(proofs: &Proofs, required: &Proofs) -> Result {
    for (key, host) in &required.hosts {
        if proofs.hosts.get(key) != Some(host)
            || proofs
                .hosts
                .iter()
                .any(|(k, h)| k != key && (h.host == host.host || h.source == host.source))
        {
            return Err(format!("missing or misattributed Apple host {key}").into());
        }
    }
    if proofs.cells.keys().filter(|k| owned(required, k)).count() != required.cells.len()
        || proofs.series.keys().filter(|k| owned(required, k)).count() != required.series.len()
    {
        return Err("unexpected Apple control count".into());
    }
    for (key, finding) in &required.cells {
        if proofs.cells.get(key) != Some(finding)
            || proofs.series.get(key) != required.series.get(key)
            || proofs
                .cells
                .iter()
                .any(|(k, v)| !owned(required, k) && v == finding)
        {
            return Err(format!("invalid or transferred control {key}").into());
        }
    }
    Ok(())
}

pub(super) fn verify(proofs: &Proofs) -> Result {
    archive()?;
    check(proofs, &expected())
}

pub(super) fn comparison<'a>(host: &str, cell: &'a str, detail: String) -> Row<'a> {
    let mapping = match host {
        APPKIT => {
            "Inherited AppKit alignment, position, size, priority or stacking in detached controls"
        }
        CLIPS => {
            "SwiftUI child tile visibility under a concentric clip, excluding continuous edge coverage"
        }
        LAYERS => "Core Graphics compositing of one completed rectangular source layer",
        _ => unreachable!("unknown Apple controls host"),
    };
    Row {
        cell,
        status: "supported",
        mapping: Some(mapping.into()),
        fixture: Some(if host == LAYERS { BLENDS } else { FIXTURE }.into()),
        check: Some("cargo run --locked --quiet -p dui-check -- apple-controls".into()),
        reason: None,
        detail: Some(detail),
    }
}

fn add(proofs: &mut Proofs) -> Result {
    register(proofs, &expected())
}

pub(super) fn register(proofs: &mut Proofs, required: &Proofs) -> Result {
    if !proofs.hosts.keys().any(|h| required.hosts.contains_key(h))
        && !proofs
            .cells
            .keys()
            .chain(proofs.series.keys())
            .any(|k| owned(required, k))
    {
        proofs.hosts.extend(required.hosts.clone());
        proofs.cells.extend(required.cells.clone());
        proofs.series.extend(required.series.clone());
    }
    check(proofs, required)
}

pub(crate) fn run(record: bool) -> Result {
    execute(record, DIR, |proofs| {
        history::preserved(proofs)?;
        add(proofs)
    })
}

pub(super) fn execute(
    record: bool,
    dir: &str,
    update: impl FnOnce(&mut Proofs) -> Result,
) -> Result {
    let mut proofs: Proofs = serde_json::from_slice(&fs::read(super::LEDGER)?)?;
    if record {
        update(&mut proofs)?;
    }
    super::validate_proofs(&proofs)?;
    if record {
        fs::write(
            super::LEDGER,
            format!("{}\n", serde_json::to_string_pretty(&proofs)?),
        )?;
    } else {
        let tool = env::var_os("DUI_DRAW_MODELS").unwrap_or_else(|| {
            "adapters/render-gpui/tools/draw-models/target/debug/draw-models".into()
        });
        if !Command::new("bash")
            .arg(format!("{dir}/replay.sh"))
            .arg(tool)
            .status()?
            .success()
        {
            return Err("offscreen Apple control replay failed".into());
        }
    }
    Ok(())
}
