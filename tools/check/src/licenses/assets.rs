use super::{npm, skipped, tracked};
use crate::Result;
use regex::Regex;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn with_imports(start: &str, read: impl Fn(&Path) -> Result<String>) -> Result<String> {
    let import = Regex::new(r#"\b(?:from|import)\s*\(?\s*["'](\.[^"']+)["']"#)?;
    let mut pending = vec![PathBuf::from(start)];
    let mut seen = BTreeSet::new();
    let mut all = String::new();
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        let contents = read(&path)?;
        for m in import.captures_iter(&contents) {
            let mut target = path.parent().ok_or("missing parent")?.to_owned();
            for part in Path::new(&m[1]).components() {
                match part {
                    std::path::Component::ParentDir => {
                        if !target.pop() {
                            return Err("import outside repository".into());
                        }
                    }
                    std::path::Component::CurDir => {}
                    std::path::Component::Normal(s) => target.push(s),
                    std::path::Component::RootDir | std::path::Component::Prefix(_) => {
                        return Err("expected relative path".into());
                    }
                }
            }
            pending.push(target);
        }
        all.push_str(&contents);
        all.push('\n');
    }
    Ok(all)
}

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
    if !source.contains("assertNoBuildOnlyArtifacts") || !source.contains("lightningcss") {
        errors.push("scripts/package-release.mts: missing assertNoBuildOnlyArtifacts guard for lightningcss/.node release archive exclusion".into());
    }
    if source.contains("node_modules/lightningcss") {
        errors.push("scripts/package-release.mts: must not copy or package node_modules/lightningcss into release archives".into());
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
    release(
        &with_imports("scripts/package-release.mts", |path| {
            Ok(fs::read_to_string(path)?)
        })?,
        errors,
    );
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
fn follows_dynamic_imports_and_cycles() -> Result {
    let text = with_imports("scripts/pack.mts", |p| {
        Ok(match p.to_str() {
            Some("scripts/pack.mts") => {
                "import { a } from './sub/archive.mts'; assertNoBuildOnlyArtifacts()"
            }
            Some("scripts/sub/archive.mts") => "import '../pack.mts'; import('./late.mts')",
            Some("scripts/sub/late.mts") => "copy('node_modules/lightningcss')",
            _ => panic!("unexpected path"),
        }
        .into())
    })?;
    let mut failures = vec![];
    release(&text, &mut failures);
    assert_eq!(failures.len(), 1);
    assert!(failures[0].contains("must not copy"));
    Ok(())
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
