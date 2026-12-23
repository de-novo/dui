//! GPUI (`gpui-kit` / `gpui-pre`) native renderer adapter implementing the shared `Renderer` port.

mod capture_run;
mod toolchain;

use crate::ports::Renderer;
pub(crate) use capture_run::run;
use serde_json::{Value, json};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::AtomicU64,
};
pub(crate) use toolchain::{build_fixture, lockfile_versions, rustc_version, select_toolchain};

pub(crate) static NATIVE_LAUNCHES: AtomicU64 = AtomicU64::new(0);

pub(crate) struct GpuiRenderer {
    binary: PathBuf,
}

impl GpuiRenderer {
    pub(crate) fn new(binary: PathBuf) -> Self {
        Self { binary }
    }
}

impl Renderer for GpuiRenderer {
    fn capture(
        &mut self,
        spec: &Value,
        input: &Value,
        width: u32,
        image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        let height = spec["height"].as_u64().unwrap_or(320) as u32;
        let payload = json!({
            "width": width,
            "height": height,
            "input": input,
            "imagePath": image.display().to_string(),
            "expect": spec["expect"].as_array().cloned().unwrap_or_default(),
        });

        let mut child = Command::new(&self.binary)
            .arg("--capture")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;

        if let Some(mut stdin) = child.stdin.take() {
            writeln!(stdin, "{payload}")?;
        }
        let output = child.wait_with_output()?;
        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            return Err(format!("gpui fixture failed ({}): {}", output.status, err.trim()).into());
        }
        let stdout = String::from_utf8(output.stdout)?;
        let obs: Value = serde_json::from_str(stdout.trim())?;
        Ok(obs)
    }
}

pub(crate) fn is_gpui_manifest(spec: &Value) -> bool {
    dui_core::surface::resolve_surface_id(spec) == dui_core::surface::SURFACE_GPUI_DESKTOP
}

#[cfg(test)]
mod tests {
    use super::is_gpui_manifest;
    use serde_json::json;

    #[test]
    fn recognizes_gpui_manifests() {
        assert!(is_gpui_manifest(&json!({"runtime": "gpui-kit"})));
        assert!(is_gpui_manifest(&json!({"runtime": "gpui"})));
        assert!(!is_gpui_manifest(&json!({"tsconfig": "tsconfig.json"})));
    }
}
