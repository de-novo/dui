//! The Vite that a project has installed, itself or through its framework. A strict package
//! manager hides the dependencies of a framework from the project, so they are looked up from the
//! framework's own package.
use crate::declared_shell::find_package_dir;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) struct Vite {
    /// The manifest from which Node resolves `vite`.
    pub manifest: PathBuf,
    package: Value,
}

fn read(directory: &Path) -> Value {
    let bytes = fs::read(directory.join("package.json")).ok();
    bytes
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// The declared packages in the order in which JavaScript sorts their names.
fn declared(app: &Path) -> Vec<String> {
    let package = read(app);
    let fields = ["dependencies", "devDependencies"];
    let mut names: Vec<_> = fields
        .iter()
        .filter_map(|field| package[field].as_object())
        .flat_map(|packages| packages.keys().cloned())
        .collect();
    names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    names.dedup();
    names
}

pub(crate) fn find(app: &Path) -> Result<Vite, String> {
    let from = |start: &Path| {
        let directory = find_package_dir(start, "vite")?;
        Some(Vite {
            manifest: start.join("package.json"),
            package: read(&directory),
        })
    };
    let framework = |name: &str| {
        // Node looks beside the real package and not beside a link to it.
        let directory = find_package_dir(app, name)?.canonicalize().ok()?;
        from(&directory)
    };
    from(app)
        .or_else(|| framework("astro"))
        .or_else(|| declared(app).iter().find_map(|name| framework(name)))
        .ok_or_else(|| {
            "Cannot find module 'vite' from the app package or its declared framework packages; install vite or the framework integration that provides it".into()
        })
}

impl Vite {
    /// A build needs a stable release of Vite 7 or later.
    pub(crate) fn supported(self) -> Result<Self, String> {
        let version = (self.package["name"] == "vite")
            .then(|| self.package["version"].as_str())
            .flatten()
            .ok_or("resolved Vite entry has no vite/package.json")?;
        let parts: Vec<_> = version.split('.').collect();
        let numeric = |part: &&str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let major = parts[0].parse::<u64>().unwrap_or_default();
        if parts.len() == 3 && parts.iter().all(numeric) && major >= 7 {
            Ok(self)
        } else {
            Err(format!("Vite 7.x+ required; found {version}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(directory: &Path, manifest: &str) {
        fs::create_dir_all(directory).expect("directory");
        fs::write(directory.join("package.json"), manifest).expect("manifest");
    }

    #[test]
    fn the_projects_own_vite_wins_over_the_one_of_a_framework() {
        let temp = tempfile::tempdir().expect("project");
        let app = temp.path().canonicalize().expect("app");
        install(
            &app,
            r#"{"dependencies":{"kit":"1","another":"1"},"devDependencies":{"astro":"6"}}"#,
        );
        let error = find(&app).err().expect("no Vite");
        assert!(error.starts_with("Cannot find module 'vite'"), "{error}");
        // The same places as in a strict tree: each package beside its own dependencies.
        let modules = app.join("node_modules");
        for (name, version) in [("kit", "7.0.0"), ("another", "6.4.0"), ("astro", "8.3.8")] {
            install(&modules.join(name), "{}");
            let vite = modules.join(name).join("node_modules/vite");
            install(
                &vite,
                &format!(r#"{{"name":"vite","version":"{version}"}}"#),
            );
        }
        let order = ["astro", "another", "kit"];
        for name in order {
            let vite = find(&app).expect("framework");
            assert_eq!(vite.manifest, modules.join(name).join("package.json"));
            assert_eq!(vite.supported().is_ok(), name != "another");
            fs::remove_dir_all(modules.join(name)).expect("remove");
        }
        install(
            &modules.join("vite"),
            r#"{"name":"vite","version":"8.0.0-beta.1"}"#,
        );
        let vite = find(&app).expect("own");
        assert_eq!(vite.manifest, app.join("package.json"));
        assert_eq!(
            vite.supported().err().as_deref(),
            Some("Vite 7.x+ required; found 8.0.0-beta.1")
        );
        install(
            &modules.join("vite"),
            r#"{"name":"other","version":"8.0.0"}"#,
        );
        assert_eq!(
            find(&app).expect("alias").supported().err().as_deref(),
            Some("resolved Vite entry has no vite/package.json")
        );
    }
}
