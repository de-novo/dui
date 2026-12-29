//! Compile the client, map its build and exercise the offline CLI.
use crate::expanded::report_json;
use serde_json::Value;
use std::{env, ffi::OsString, fs, path::PathBuf, process::Command};

pub(crate) struct App {
    pub(crate) root: tempfile::TempDir,
    pub(crate) model: PathBuf,
    pub(crate) inputs: Value,
    /// Where an exploration looks for programs.
    path: OsString,
}

impl App {
    pub(crate) fn build() -> Self {
        Self::entry("index.html", "client.ts")
    }

    pub(crate) fn entry(html: &str, client: &str) -> Self {
        Self::styled(html, client, "catalog.built.css")
    }

    pub(crate) fn styled(html: &str, client: &str, sheet: &str) -> Self {
        let root = tempfile::tempdir().expect("fixture");
        let project = root.path().join("dist");
        let workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fixture = workspace.join("fixtures/state-replay");
        fs::create_dir(&project).expect("build directory");
        fs::copy(fixture.join(html), project.join("index.html")).expect("entry");
        fs::copy(fixture.join(sheet), project.join(sheet)).expect("built styles");
        let compile = Command::new("node")
            .arg(workspace.join("node_modules/typescript/bin/tsc"))
            .args([
                "--ignoreConfig",
                "--target",
                "es2022",
                "--module",
                "esnext",
                "--skipLibCheck",
                "--outDir",
            ])
            .arg(&project)
            .arg(fixture.join(client))
            .output()
            .expect("compile");
        assert!(compile.status.success(), "{compile:?}");
        let mapped = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", root.path())
            .env(
                "DUI_REMOTE_CACHE",
                root.path().join(".dui/cache/remote-resources/v1"),
            )
            .args(["--offline", "map"])
            .arg(&project)
            .output()
            .expect("map");
        let summary: Value = serde_json::from_slice(&mapped.stdout).expect("map summary");
        assert!(mapped.status.success(), "{summary}");
        let model =
            PathBuf::from(summary["output"].as_str().expect("archive")).join("source-model.json");
        Self {
            root,
            model,
            inputs: report_json(&fixture.join("inputs.json")),
            path: env::var_os("PATH").expect("search path"),
        }
    }

    /// Notes each worker process that an exploration starts. Read the count with `workers`.
    #[cfg(unix)]
    pub(crate) fn count_workers(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let node = env::split_paths(&self.path)
            .map(|folder| folder.join("node"))
            .find(|file| file.is_file())
            .expect("node");
        let folder = self.root.path().join("counted");
        fs::create_dir(&folder).expect("program folder");
        let script = format!(
            "#!/bin/sh\necho started >> '{}'\nexec '{}' \"$@\"\n",
            self.root.path().join("workers").display(),
            node.display()
        );
        let shim = folder.join("node");
        fs::write(&shim, script).expect("counting program");
        fs::set_permissions(&shim, fs::Permissions::from_mode(0o755)).expect("executable");
        let folders = std::iter::once(folder).chain(env::split_paths(&self.path));
        self.path = env::join_paths(folders).expect("search path");
    }

    /// The number of worker processes since the last call.
    #[cfg(unix)]
    pub(crate) fn workers(&self) -> usize {
        let file = self.root.path().join("workers");
        let count = fs::read_to_string(&file).map_or(0, |text| text.lines().count());
        fs::write(&file, "").expect("reset");
        count
    }
}

impl App {
    pub(crate) fn explore(&self, inputs: &Value, runs: usize, depth: usize) -> Value {
        self.explore_at(inputs, runs, depth, (390, 844))
    }
    pub(crate) fn explore_at(
        &self,
        inputs: &Value,
        runs: usize,
        depth: usize,
        size: (u32, u32),
    ) -> Value {
        let given = self.root.path().join("inputs.json");
        let graph = self.root.path().join("observed.json");
        fs::write(&given, inputs.to_string()).expect("inputs");
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", self.root.path())
            .env("PATH", &self.path)
            .env(
                "DUI_REMOTE_CACHE",
                self.root.path().join(".dui/cache/remote-resources/v1"),
            )
            .args(["--offline", "expand"])
            .arg(&self.model)
            .args([
                "--component",
                "index.html#document",
                "--execute",
                "--width",
                &size.0.to_string(),
                "--height",
                &size.1.to_string(),
                "--explore",
                "--explore-runs",
            ])
            .arg(runs.to_string())
            .arg("--explore-depth")
            .arg(depth.to_string())
            .arg("--inputs")
            .arg(given)
            .arg("--out")
            .arg(&graph)
            .output()
            .expect("explore");
        let summary: Value = serde_json::from_slice(&output.stdout).expect("summary");
        assert!(output.status.success(), "{summary}");
        let measured = &summary["exploration"];
        if measured["failed"] != 0 {
            eprintln!("failed branches: {}", report_json(&graph)["failed"]);
        }
        assert_eq!(measured["failed"], 0, "{summary}");
        assert!(measured["attempts"].as_u64().expect("attempts") <= runs as u64);
        report_json(&graph)
    }

    pub(crate) fn replay(&self, id: &str, width: &str, flags: &[&str]) -> Value {
        self.restore_at(id, width, "844", flags)
    }

    pub(crate) fn restore_at(&self, id: &str, width: &str, height: &str, flags: &[&str]) -> Value {
        self.restore_to(id, width, height, flags, "screen.json")
    }

    pub(crate) fn restore_to(
        &self,
        id: &str,
        width: &str,
        height: &str,
        flags: &[&str],
        output: &str,
    ) -> Value {
        let root = self.root.path();
        let output = Command::new(env!("CARGO_BIN_EXE_dui"))
            .env("HOME", root)
            .env(
                "DUI_REMOTE_CACHE",
                root.join(".dui/cache/remote-resources/v1"),
            )
            .args(["--offline", "expand"])
            .arg(&self.model)
            .args([
                "--component",
                "index.html#document",
                "--execute",
                "--width",
                width,
                "--height",
                height,
                "--inputs",
            ])
            .arg(root.join("inputs.json"))
            .arg("--replay")
            .arg(root.join("observed.json"))
            .args(["--replay-id", id, "--out"])
            .arg(root.join(output))
            .args(flags)
            .output()
            .expect("replay");
        let result = serde_json::from_slice::<Value>(&output.stdout).expect("summary");
        assert_eq!(
            output.status.success(),
            result["status"] == "ok",
            "{result}"
        );
        result
    }
}
