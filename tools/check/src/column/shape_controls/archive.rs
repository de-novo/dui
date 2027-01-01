//! Bind the reviewed host programs, raw images, controls and measurements.
//! A replacement table or a different SDK source requires a new audit.
use super::{Path, Result, fs};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> Result {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect(&path, files)?;
        } else if entry.file_type()?.is_file()
            && !entry.file_name().to_string_lossy().starts_with('.')
        {
            files.push(path);
        }
    }
    Ok(())
}

pub(super) fn check(root: &Path) -> Result {
    let mut files = Vec::new();
    for dir in [
        ".github/pr-evidence/apple-lines",
        ".github/pr-evidence/apple-treatments",
        ".github/pr-evidence/android-shapes",
        "tools/check/examples/android-controls/shapes",
    ] {
        collect(&root.join(dir), &mut files)?;
    }
    files.extend(
        [
            ".github/pr-evidence/apple-arrows/render.mts",
            ".github/pr-evidence/apple-metrics/inputs.mts",
            ".github/pr-evidence/apple-proof/Surfaces.swift",
            ".github/pr-evidence/apple-proof/panels.mts",
            ".github/pr-evidence/appkit-ticks/typography.swift",
            "scripts/platforms/android-host/src/dui/host/LengthWindows.java",
            "scripts/platforms/android-host/src/dui/host/ShapeCases.java",
            "adapters/render-gpui/fonts/DroidSansFallback.ttf",
            "adapters/render-gpui/scripts/metric-lengths/proof.mts",
            "tools/check/examples/android-controls/main.rs",
            "tools/check/examples/android-controls/shapes.rs",
            "tools/check/examples/android-controls/model.rs",
            "tools/check/examples/android-controls/render.rs",
            "tools/check/examples/android-controls/resources.rs",
            "tools/check/examples/android-controls/sizing/steps.rs",
            "tools/check/examples/android-controls/variants.rs",
            "tools/check/examples/android-controls/wire.rs",
            "adapters/render-gpui/scripts/flutter-focus/measure.mts",
            "adapters/render-gpui/scripts/platform-proofs.mjs",
            "adapters/render-gpui/scripts/picture-diff.mjs",
            "adapters/render-gpui/scripts/png.mjs",
        ]
        .map(|file| root.join(file)),
    );
    files.sort_by_key(|file| file.to_string_lossy().replace('\\', "/"));
    let mut hash = Sha256::new();
    for file in files {
        hash.update(
            file.strip_prefix(root)?
                .to_string_lossy()
                .replace('\\', "/"),
        );
        hash.update(Sha256::digest(fs::read(&file)?));
    }
    let actual = format!("{:x}", hash.finalize());
    if actual != "6b3d69fe05d6c37962bf93f4c3dc070b4577df9bbf6910f53ef84cbdfa480135" {
        return Err(format!("shape archive changed: {actual}").into());
    }
    Ok(())
}
