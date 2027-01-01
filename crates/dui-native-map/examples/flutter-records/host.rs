//! The Flutter reference host (scripts/platforms/flutter-host), run with `flutter test`: headless
//! and without a device. `DUI_FLUTTER` names the command of an installed SDK. The package is
//! copied below `target`, so that no build output lands in the repository.
use serde_json::Value as V;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

const HOST: &str = "scripts/platforms/flutter-host";

pub fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn checked(command: &mut Command) -> Result<Vec<u8>, String> {
    let out = command.output().map_err(said)?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    Ok(out.stdout)
}

pub fn copy_package(dest: &Path) -> io::Result<()> {
    copy(Path::new(HOST), dest)
}

fn copy(source: &Path, dest: &Path) -> io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub struct Sdk(PathBuf);

impl Sdk {
    pub fn named() -> Result<Self, String> {
        let command = env::var_os("DUI_FLUTTER").filter(|command| !command.is_empty());
        let missing = "DUI_FLUTTER must name the flutter command of an installed SDK";
        Ok(Self(command.ok_or(missing)?.into()))
    }

    /// The fonts of Material that the SDK brings.
    pub fn fonts(&self) -> PathBuf {
        let folder = self.0.parent().unwrap_or(Path::new(""));
        folder.join("cache/artifacts/material_fonts")
    }

    /// Copies the package below `target/<folder>` and gets what it needs. `DUI_FLUTTER_OFFLINE`
    /// takes the packages from the pub cache, on a machine without pub.dev.
    pub fn packaged(&self, folder: &str) -> Result<PathBuf, String> {
        let target = env::current_dir().map_err(said)?.join("target");
        let package = target.join(folder).join("package");
        copy_package(&package).map_err(said)?;
        let mut get = Command::new(&self.0);
        get.current_dir(&package).args(["pub", "get"]);
        if env::var_os("DUI_FLUTTER_OFFLINE").is_some_and(|v| !v.is_empty()) {
            get.arg("--offline");
        }
        checked(&mut get)?;
        Ok(package)
    }

    /// `flutter test` of one file of the package.
    pub fn test(&self, package: &Path, file: &str) -> Command {
        let mut test = Command::new(&self.0);
        test.current_dir(package)
            .args(["test", "--no-pub", &format!("test/{file}")]);
        test
    }

    /// What measured, for the record.
    pub fn source(&self) -> Result<String, String> {
        let told = checked(Command::new(&self.0).args(["--version", "--machine"]))?;
        let version: V = serde_json::from_slice(&told).map_err(said)?;
        let part = |name: &str, what: &str| {
            let text = version[name].as_str();
            text.map(str::to_owned)
                .ok_or(format!("missing {what} version"))
        };
        Ok(format!(
            "Measured by {HOST} with flutter test, Flutter {}, Dart {}",
            part("frameworkVersion", "Flutter")?,
            part("dartSdkVersion", "Dart")?
        ))
    }
}
