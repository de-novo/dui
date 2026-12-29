//! A committed application with a finished build, in its own temporary directory.
use crate::{
    catalog::{self, Project},
    files,
};
use serde_json::json;
use std::{fs, path::PathBuf, process::Command};
use tempfile::TempDir;

pub(crate) const LICENSE: &str = "MIT License\n";

pub(crate) struct Checkout {
    pub(crate) cache: TempDir,
    pub(crate) root: PathBuf,
    pub(crate) spec: Project,
}

impl Checkout {
    pub(crate) fn new() -> Self {
        let cache = tempfile::tempdir().expect("directory");
        // macOS links its temporary directory. The checkout root must be its real path.
        let root = cache.path().canonicalize().expect("path").join("sample");
        let mut app = Self {
            cache,
            root,
            spec: spec(),
        };
        app.put("LICENSE", LICENSE);
        app.put(".gitignore", "dist/\n.next/\npublic/\nnode_modules/\n");
        app.put("apps/main/source.txt", "sample");
        app.put("apps/main/dist/index.html", "<!doctype html>");
        app.git(&["init", "--quiet"]);
        app.git(&["remote", "add", "origin", &app.spec.repo]);
        app.git(&["add", "."]);
        app.git(&[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=sample@example.invalid",
            "commit",
            "--quiet",
            "-m",
            "fixture",
        ]);
        app.spec.commit = app.git(&["rev-parse", "HEAD"]);
        app
    }

    pub(crate) fn put(&self, name: &str, text: &str) {
        let file = self.root.join(name);
        fs::create_dir_all(file.parent().expect("parent")).expect("directory");
        fs::write(file, text).expect("file");
    }

    pub(crate) fn remove(&self, name: &str) {
        fs::remove_file(self.root.join(name)).expect("file");
    }

    pub(crate) fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(["-c", "core.hooksPath=/dev/null"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&self.root)
            .output()
            .expect("git");
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8(output.stdout)
            .expect("text")
            .trim()
            .to_owned()
    }
}

/// A pin of an application that no test downloads.
pub(crate) fn spec() -> Project {
    let write = "require('node:fs').writeFileSync('apps/main/dist/index.html','new')";
    catalog::parse(json!([{
        "key": "sample",
        "name": "Sample",
        "stack": "Test",
        "project": "example/sample",
        "repo": "https://github.com/example/sample.git",
        "commit": "a".repeat(40),
        "license": "MIT",
        "licenseFile": "LICENSE",
        "licenseSha256": files::hex(LICENSE),
        "subdir": "apps/main",
        "kind": "static",
        "staticSubdir": "dist",
        "port": 8882,
        "route": "/",
        "install": ["node", "-e", "process.exit(1)"],
        "build": [["node", "-e", write]],
    }]))
    .expect("valid pin")
    .remove(0)
}
