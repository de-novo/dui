//! The Node versions that can run what dui starts with the `node` of the project.
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
};

/// The page worker reads `moduleRequests` of a `vm` module, which Node 22.20 and 24.4 added.
pub const REQUIRED: &str = "Node 22.20 or newer, or 24.4 or newer, is required";

/// Whether dui supports the version that `node --version` printed.
pub fn is_supported(version: &str) -> bool {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next().and_then(|part| part.parse::<u32>().ok());
    match (next(), next()) {
        (Some(22), Some(minor)) => minor >= 20,
        (Some(24), Some(minor)) => minor >= 4,
        (Some(major), Some(_)) => major > 24,
        _ => false,
    }
}

/// Fails with the needed version and what was found, unless dui supports `program`. A supported
/// program is asked once.
pub fn check(program: &Path) -> Result<(), String> {
    static SUPPORTED: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
    let mut supported = SUPPORTED.lock().map_err(|error| error.to_string())?;
    if supported.contains(program) {
        return Ok(());
    }
    let mut command = Command::new(program);
    let answer = command.arg("--version").stdin(Stdio::null()).output();
    let found = match answer {
        Ok(answer) => String::from_utf8_lossy(&answer.stdout).trim().to_owned(),
        Err(error) => {
            let program = program.display();
            return Err(format!("{REQUIRED}, and {program} did not start: {error}"));
        }
    };
    if is_supported(&found) {
        supported.insert(program.to_owned());
        return Ok(());
    }
    // A wrapper script can print anything.
    let found: String = found.chars().take(80).collect();
    Err(format!("{REQUIRED}, and `node --version` says {found:?}"))
}

#[cfg(test)]
mod tests {
    use super::is_supported;

    #[test]
    fn a_version_without_module_requests_is_not_supported() {
        for version in ["v22.20.0\n", "v22.24.0", "v24.4.0", "v25.0.0", "v26.13.1"] {
            assert!(is_supported(version), "{version}");
        }
        for version in [
            "v18.19.0", "v20.19.0", "v22.19.0", "v23.11.0", "v24.3.0", "v24", "",
        ] {
            assert!(!is_supported(version), "{version}");
        }
    }
}
