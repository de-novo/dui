use super::{npm, skipped, tracked};
use crate::Result;
use regex::Regex;
use std::{fs, path::Path};

struct Assets {
    path: Regex,
    css: Regex,
    code: Regex,
}

impl Assets {
    fn new() -> Result<Self> {
        Ok(Self {
            path: Regex::new(r"(?i)(?:^|/)lightningcss(?:-[a-z0-9-]+)?(?:\.|/|$)|\.node$")?,
            css: Regex::new(r"--lightningcss-(?:light|dark)\b")?,
            code: Regex::new(
                r#"(?i)(?:^|["'`/\\])node_modules/lightningcss(?:-[^/"'`]+)?\b|\blightningcss-(?:android|darwin|freebsd|linux|win32)-[a-z0-9-]+\b"#,
            )?,
        })
    }

    fn inspect(&self, file: &Path, errors: &mut Vec<String>) -> Result {
        let path = file.to_string_lossy().replace('\\', "/");
        if self.path.is_match(&path) {
            errors.push(format!(
                "{path}: build-only artifact must not appear in browser assets"
            ));
        } else if matches!(
            file.extension()
                .and_then(|x| x.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase()
                .as_str(),
            "js" | "mjs" | "cjs" | "html" | "css" | "json" | "map"
        ) {
            let bytes = fs::read(file)?;
            let text = String::from_utf8_lossy(&bytes);
            if self.code.is_match(&self.css.replace_all(&text, "")) {
                errors.push(format!(
                    "{path}: browser asset must not reference lightningcss runtime code or binaries"
                ));
            }
        }
        Ok(())
    }

    fn scan(&self, dir: &Path, errors: &mut Vec<String>) -> Result {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                self.scan(&entry.path(), errors)?
            }
            if kind.is_file() {
                self.inspect(&entry.path(), errors)?
            }
        }
        Ok(())
    }
}

fn release(source: &str, errors: &mut Vec<String>) {
    if !source.contains("assert_no_build_only_artifacts(&dir)?") || !source.contains("lightningcss")
    {
        errors.push("tools/check/examples/release/archive.rs: missing assert_no_build_only_artifacts guard for lightningcss/.node release archive exclusion".into());
    }
    if source.contains("node_modules/lightningcss") {
        errors.push("tools/check/examples/release/archive.rs: must not copy or package node_modules/lightningcss into release archives".into());
    }
}

pub(super) fn check(errors: &mut Vec<String>) -> Result {
    for path in tracked("*package.json")?.iter().filter(|p| !skipped(p)) {
        let manifest = serde_json::from_slice(&fs::read(path)?)?;
        for name in npm::dependencies(&manifest).filter(|s| npm::lightning(s)) {
            errors.push(format!(
                "{path}: build-only package '{name}' must not be a runtime dependency"
            ));
        }
        for name in npm::keys(&manifest, "devDependencies").filter(|s| npm::lightning(s)) {
            errors.push(format!("{path}: build-only package '{name}' must be transitive-only, not a direct devDependency"));
        }
    }
    let mut sources = String::new();
    for path in tracked("tools/check/examples/release/*.rs")? {
        sources.push_str(&fs::read_to_string(path)?);
        sources.push('\n');
    }
    release(&sources, errors);
    let excluded = Regex::new(r"^crates/dui/(?:src|tests|examples|benches)/")?;
    let forbidden = Regex::new(r"(?i)\blightningcss\b")?;
    for file in tracked("crates/dui/*.rs")? {
        if !excluded.is_match(&file) && forbidden.is_match(&fs::read_to_string(file)?) {
            errors.push("crates/dui/build.rs: must not bundle or embed lightningcss".into());
            break;
        }
    }
    let assets = Assets::new()?;
    for dir in [
        "site/public",
        "site/dist",
        "site/demo",
        "apps/canvas/dist",
        "adapters/render-gpui/target/web",
    ] {
        if Path::new(dir).exists() {
            assets.scan(Path::new(dir), errors)?
        }
    }
    Ok(())
}

#[test]
fn release_guard_covers_the_packaging_modules() {
    for (source, count) in [
        ("", 1),
        ("assert_no_build_only_artifacts(&dir)? lightningcss", 0),
        (
            "assert_no_build_only_artifacts(&dir)? node_modules/lightningcss",
            1,
        ),
    ] {
        let mut failures = vec![];
        release(source, &mut failures);
        assert_eq!(failures.len(), count);
    }
}

#[test]
fn exclusions_and_browser_assets() -> Result {
    for dir in ["fixtures", "examples"] {
        assert!(skipped(&format!("{dir}/package-lock.json")))
    }
    for dir in ["apps/canvas", "packages/db", "adapters/render-web"] {
        assert!(!skipped(&format!("{dir}/package-lock.json")))
    }
    let assets = Assets::new()?;
    assert!(assets.path.is_match("dist/lightningcss.darwin-arm64.node"));
    assert!(
        assets
            .code
            .is_match("import 'node_modules/lightningcss/node/index.js'")
    );
    assert!(
        !assets.code.is_match(
            &assets
                .css
                .replace_all("--lightningcss-light: initial; --lightningcss-dark: ;", "")
        )
    );
    Ok(())
}
