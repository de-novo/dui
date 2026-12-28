//! Rebuild the six icon tables from pinned SDK declarations. Only cache misses
//! require the network. The source digest always describes the bytes actually read.
mod animated;
mod fonts;

use crate::Result;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, time::Duration};

const FLUTTER: &str = "https://raw.githubusercontent.com/flutter/flutter/31362466d292b7be3d21fdc77555391dcde00c32/packages/flutter/lib/src";
const MATERIAL: &str = "https://raw.githubusercontent.com/google/material-design-icons/10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7";

#[derive(Serialize)]
struct Source {
    url: String,
    sha256: String,
    license: &'static str,
}

struct Cache<'a> {
    dir: &'a Path,
    agent: ureq::Agent,
}

impl Cache<'_> {
    fn read(&self, name: &str, url: String, license: &'static str) -> Result<(Source, String)> {
        let path = self.dir.join(name);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let bytes = self
                    .agent
                    .get(&url)
                    .call()
                    .and_then(|mut response| response.body_mut().read_to_vec())
                    .map_err(|e| format!("{url}: {e}"))?;
                fs::write(&path, &bytes)?;
                bytes
            }
            Err(e) => return Err(format!("{}: {e}", path.display()).into()),
        };
        let sha256 = format!("{:x}", Sha256::digest(&bytes));
        Ok((
            Source {
                url,
                sha256,
                license,
            },
            String::from_utf8_lossy(&bytes).into_owned(),
        ))
    }

    fn flutter(&self, name: &str, path: &str) -> Result<(Source, String)> {
        self.read(name, format!("{FLUTTER}/{path}"), "BSD-3-Clause")
    }
}

fn encode(table: impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let format = serde_json::ser::PrettyFormatter::with_indent(b" ");
    table.serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes, format,
    ))?;
    bytes.push(b'\n');
    Ok(bytes)
}

fn generate(cache: &Cache, output: &Path, check: bool) -> Result {
    let mut stale = Vec::new();
    let tables = [
        ("flutter-animated-icons", encode(animated::build(cache)?)?),
        (
            "flutter-material-icons",
            encode(fonts::flutter(cache, false)?)?,
        ),
        ("cupertino-icons", encode(fonts::flutter(cache, true)?)?),
        ("material-icons", encode(fonts::material(cache, false)?)?),
        ("material-symbols", encode(fonts::material(cache, true)?)?),
        ("segoe-icons", encode(fonts::segoe(cache)?)?),
    ];
    for (name, bytes) in tables {
        let path = output.join(format!("{name}.v1.json"));
        if !check {
            fs::write(path, bytes)?;
        } else if !path.try_exists()? || fs::read(&path)? != bytes {
            stale.push(format!("{} is out of date", path.display()));
        }
    }
    if stale.is_empty() {
        Ok(())
    } else {
        Err(stale.join("\n").into())
    }
}

pub(super) fn run(args: &[String]) -> Result {
    let check = args.first().is_some_and(|s| s == "--check");
    let dir = match &args[usize::from(check)..] {
        [] => Path::new("target/icon-sources"),
        [path] if !path.starts_with("--") => Path::new(path),
        _ => return Err("usage: dui-check icon-tables [--check] [DIR]".into()),
    };
    fs::create_dir_all(dir)?;
    let agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into();
    generate(
        &Cache { dir, agent },
        &std::env::current_dir()?.join("rules/icons"),
        check,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_generation_checks_every_table_without_repairing_it() -> Result {
        let dir = std::env::temp_dir().join(format!("dui-icon-tables-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let result = exercise(&dir);
        fs::remove_dir_all(&dir)?;
        result
    }

    fn exercise(dir: &Path) -> Result {
        for name in animated::NAMES {
            fs::write(
                dir.join(format!("{name}.g.dart")),
                "_AnimatedIconData(Size(12, 12), [])",
            )?;
        }
        for name in ["flutter-material.dart", "flutter-cupertino.dart"] {
            fs::write(
                dir.join(name),
                "static const IconData home = IconData(15, fontFamily: f);",
            )?;
        }
        for font in [
            "MaterialIcons",
            "MaterialIconsOutlined",
            "MaterialIconsRound",
            "MaterialIconsSharp",
            "MaterialIconsTwoTone",
            "MaterialSymbolsOutlined",
        ] {
            fs::write(dir.join(format!("{font}.codepoints")), "home F")?;
        }
        fs::write(
            dir.join("winui-icons.json"),
            r#"[{"Name":"Home","Code":"EF"}]"#,
        )?;
        fs::write(dir.join("uno-Symbol.cs"), "Home = 239,")?;
        let cache = Cache {
            dir,
            agent: ureq::Agent::new_with_defaults(),
        };
        generate(&cache, dir, false)?;
        generate(&cache, dir, true)?;
        let stale = dir.join("segoe-icons.v1.json");
        let missing = dir.join("material-icons.v1.json");
        let table: serde_json::Value = serde_json::from_slice(&fs::read(&stale)?)?;
        assert_eq!(table["icons"]["Home"], "ef");
        assert_eq!(table["symbols"]["Home"], "ef");
        assert_eq!(
            table["sources"][1]["sha256"],
            format!("{:x}", Sha256::digest(b"Home = 239,"))
        );
        fs::write(&stale, "old")?;
        fs::remove_file(&missing)?;
        let error = generate(&cache, dir, true)
            .expect_err("stale and missing tables")
            .to_string();
        assert_eq!(
            error,
            format!(
                "{} is out of date\n{} is out of date",
                missing.display(),
                stale.display()
            )
        );
        assert_eq!(fs::read_to_string(stale)?, "old");
        assert!(!missing.exists());
        Ok(())
    }
}
