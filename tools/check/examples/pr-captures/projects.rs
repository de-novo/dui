use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    const LIMIT: u64 = 64 * 1024 * 1024;
    let mut child = Command::new("git")
        .current_dir(root)
        .args(args)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run git {args:?}: {e}"))?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .ok_or_else(|| "Missing git stdout".to_owned())
        .and_then(|out| {
            out.take(LIMIT + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| format!("Cannot read git {args:?}: {e}"))
        });
    if read.is_err() || bytes.len() as u64 > LIMIT {
        let _ = child.kill();
        let _ = child.wait();
        read?;
        return Err(format!("git {args:?} exceeded 64 MiB"));
    }
    let status = child
        .wait()
        .map_err(|e| format!("Cannot wait for git {args:?}: {e}"))?;
    if !status.success() {
        return Err(format!("git {args:?} failed with {status}"));
    }
    String::from_utf8(bytes).map_err(|_| format!("Unsupported non-UTF-8 path in git {args:?}"))
}

pub(super) fn projects(root: &Path, sha: &str) -> Result<BTreeSet<String>, String> {
    if sha.len() != 40
        || !sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        || git(root, &["rev-parse", "HEAD"])?.trim() != sha
    {
        return Err(format!(
            "Checkout does not match the requested commit {sha}"
        ));
    }
    if !git(root, &["status", "--porcelain", "--untracked-files=no"])?.is_empty() {
        return Err(format!("Tracked files differ from commit {sha}"));
    }
    let files = git(root, &["ls-tree", "-rz", "--name-only", "HEAD"])?;
    Ok(discover(&files))
}

#[derive(Default)]
struct Markers {
    index: bool,
    profile: bool,
    package: bool,
}

fn discover(files: &str) -> BTreeSet<String> {
    let mut roots = BTreeMap::<_, Markers>::new();
    for file in files.split_terminator('\0') {
        let (dir, name) = file.rsplit_once('/').unwrap_or((".", file));
        match name {
            "index.html" => roots.entry(dir).or_default().index = true,
            "dui.json" => roots.entry(dir).or_default().profile = true,
            "package.json" => roots.entry(dir).or_default().package = true,
            _ => {}
        }
    }
    // A profile alone can describe an external app.
    roots.retain(|_, m| m.index || (m.profile && m.package));
    let mut projects = BTreeSet::new();
    'project: for (&dir, markers) in &roots {
        if !markers.package && !markers.profile {
            let mut ancestor = dir;
            while ancestor != "." {
                ancestor = ancestor.rsplit_once('/').map_or(".", |(parent, _)| parent);
                if roots.contains_key(ancestor) {
                    continue 'project;
                }
            }
        }
        projects.insert(dir.to_owned());
    }
    projects
}

#[cfg(test)]
mod tests {
    use super::{discover, git, projects};
    use std::fs;

    #[test]
    fn nested_pages_need_an_independent_marker() {
        let files = [
            "index.html",
            "docs/page/index.html",
            "docs/package.json",
            "docs/index.html",
            "docs/a/b/index.html",
            "profile/dui.json",
            "app/dui.json",
            "app/package.json",
            "a b/dui.json",
            "a b/index.html",
        ]
        .join("\0");
        assert_eq!(
            discover(&files),
            [".", "a b", "app", "docs"].map(String::from).into()
        );
    }

    #[test]
    fn only_clean_pinned_tracked_projects() -> Result<(), String> {
        let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
        let root = temp.path();
        git(root, &["init", "-q"])?;
        let write = |name: &str, contents: &str| {
            fs::write(root.join(name), contents).map_err(|e| e.to_string())
        };
        fs::create_dir_all(root.join("apps/site")).map_err(|e| e.to_string())?;
        write("apps/site/index.html", "original")?;
        git(root, &["add", "-f", "apps/site/index.html"])?;
        git(
            root,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.org",
                "commit",
                "--no-gpg-sign",
                "-qm",
                "fixture",
            ],
        )?;
        let head = git(root, &["rev-parse", "HEAD"])?;
        let sha = head.trim();
        write("index.html", "untracked")?;
        assert_eq!(projects(root, sha)?, ["apps/site".to_owned()].into());
        assert!(projects(root, &"0".repeat(40)).is_err());
        write("apps/site/index.html", "changed")?;
        assert!(projects(root, sha).is_err());
        git(root, &["add", "-u"])?;
        assert!(projects(root, sha).is_err());
        Ok(())
    }
}
