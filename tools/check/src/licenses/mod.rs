mod assets;
mod cargo;
mod npm;
mod spdx;

use crate::{Result, output};
use std::{collections::BTreeSet, path::Path, process::Command};

struct Exception {
    name: &'static str,
    license: &'static str,
    scope: &'static str,
    why: &'static str,
}

const CARGO: &[Exception] = &[
    Exception {
        name: "option-ext",
        license: "MPL-2.0",
        scope: "runtime",
        why: "dirs-sys, used by GPUI font loading and gpui-kit asset embedding",
    },
    Exception {
        name: "cbindgen",
        license: "MPL-2.0",
        scope: "build",
        why: "GPUI macOS build script",
    },
];
const NPM: &[Exception] = &[
    Exception {
        name: "lightningcss",
        license: "MPL-2.0",
        scope: "build",
        why: "Vite and Tailwind CSS build processing (and official platform binaries); excluded from browser assets, Rust executable, and release archives",
    },
    Exception {
        name: "lru-cache",
        license: "BlueOak-1.0.0",
        scope: "build",
        why: "jsdom in the root lockfile and the Astro cache layer in site/ (switched from ISC at 11.2.3)",
    },
    Exception {
        name: "sax",
        license: "BlueOak-1.0.0",
        scope: "build",
        why: "SVG optimizer of the Astro build in site/",
    },
    Exception {
        name: "common-ancestor-path",
        license: "BlueOak-1.0.0",
        scope: "build",
        why: "path helper of the Astro build in site/",
    },
];

#[derive(Default)]
struct Review {
    checked: usize,
    used: BTreeSet<&'static str>,
    failures: Vec<String>,
}

impl Review {
    fn license(
        &mut self,
        location: &str,
        license: Option<&str>,
        exception: Option<&Exception>,
    ) -> bool {
        self.checked += 1;
        match spdx::needs_exception(license, exception.map(|e| e.license)) {
            Ok(needed) => needed,
            Err(msg) => {
                let space = if msg.starts_with(':') { "" } else { " " };
                self.failures.push(format!("{location}{space}{msg}"));
                false
            }
        }
    }
    fn verify_usage(&mut self, exceptions: &[Exception], prefix: &str) {
        for spec in exceptions {
            if spec.name != "lightningcss" && !self.used.contains(spec.name) {
                self.failures.push(format!("{prefix}exception '{}' is no longer used; remove it from tools/check/src/licenses/mod.rs",spec.name));
            }
        }
    }
    fn report(&self, exceptions: &[Exception], prefix: &str) {
        for name in &self.used {
            if let Some(e) = exceptions.iter().find(|e| e.name == *name) {
                println!(
                    "  {prefix}exception {name} ({}, {}): {}",
                    e.license, e.scope, e.why
                );
            }
        }
    }
}

fn skipped(path: &str) -> bool {
    // This fixture is our own Web API verifier, so review its dependencies.
    (path.starts_with("fixtures/") && !path.starts_with("fixtures/web-api/"))
        || path.starts_with("examples/")
}
fn tracked(pattern: &str) -> Result<Vec<String>> {
    let files = output(Command::new("git").args(["ls-files", "-z", "--", pattern]))?;
    Ok(files.split_terminator('\0').map(str::to_owned).collect())
}

fn review(
    pattern: &str,
    kind: &str,
    mut check: impl FnMut(&str, &mut Review) -> Result,
) -> Result<Review> {
    let mut total = Review::default();
    for lock in tracked(pattern)? {
        let dir = lock.rsplit_once('/').map_or(".", |(dir, _)| dir);
        if skipped(&lock) {
            let reason = if lock.starts_with("examples/") {
                "example target input"
            } else {
                "third-party fixture input"
            };
            println!("skip {dir}: {reason}, not shipped");
            continue;
        }
        let mut review = Review::default();
        check(dir, &mut review)?;
        let label = if dir == "." { "(root)" } else { dir };
        println!("ok {label}: {} {kind}", review.checked);
        total.checked += review.checked;
        total.failures.extend(review.failures);
        total.used.extend(review.used);
    }
    Ok(total)
}

pub fn check() -> Result {
    let mut crates = review("*Cargo.lock", "external crates", cargo::check)?;
    crates.verify_usage(CARGO, "");
    let mut packages = review("*package-lock.json", "npm packages", npm::check)?;
    packages.verify_usage(NPM, "npm ");
    let mut failures = vec![];
    failures.append(&mut crates.failures);
    failures.append(&mut packages.failures);
    assets::check(&mut failures)?;
    if !failures.is_empty() {
        return Err(format!("license: {}", failures.join("\nlicense: ")).into());
    }
    println!(
        "licenses ok: {} external crates, {} npm packages",
        crates.checked, packages.checked
    );
    crates.report(CARGO, "");
    packages.report(NPM, "npm ");
    Ok(())
}

fn path(dir: &str, name: &str) -> std::path::PathBuf {
    if dir == "." {
        name.into()
    } else {
        Path::new(dir).join(name)
    }
}
