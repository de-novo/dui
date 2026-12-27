//! Match the CLI's archived project and app to the directory we staged.
//! Git identifies a linked checkout by its own toplevel, but the project
//! recorded by dui is the primary worktree shared by all its checkouts.
use super::{Result, Value, arg, json, read_evidence};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
};

fn roots(app: &Path) -> Result<(PathBuf, Option<PathBuf>)> {
    let git = |args: &[&str]| {
        Command::new("git")
            .arg("--no-optional-locks")
            .arg("-C")
            .arg(app)
            .args(args)
            .output()
    };
    let top = match git(&["rev-parse", "--show-toplevel"]) {
        Ok(output) if output.status.success() => String::from_utf8(output.stdout)?,
        Ok(_) => return Ok((app.to_owned(), None)),
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok((app.to_owned(), None)),
        Err(err) => return Err(err.into()),
    };
    let trees = git(&["worktree", "list", "--porcelain", "-z"])?;
    let primary = trees
        .status
        .success()
        .then(|| trees.stdout.split(|&b| b == 0).next())
        .flatten()
        .and_then(|entry| entry.strip_prefix(b"worktree "))
        .ok_or("cannot identify the primary WPT worktree")?;
    Ok((
        PathBuf::from(std::str::from_utf8(primary)?),
        Some(PathBuf::from(top.trim_end_matches('\n'))),
    ))
}

fn check_paths(app: &Path, snapshot: &Value, project: &Path, worktree: Option<&Path>) -> Result {
    // Compare the exact relative spelling. Joining an absolute path can
    // discard the base, and Path equality alone accepts aliases like a/./b.
    let relative = app.strip_prefix(worktree.unwrap_or(project))?;
    if snapshot["projectRoot"] != arg(project)?
        || snapshot.get("worktree") != Some(&json!(worktree))
        || snapshot["app"] != arg(relative)?
    {
        return Err("WPT project or app path differs from the staged application".into());
    }
    Ok(())
}

pub(super) fn validate(app: &Path, archive: &Path, snapshot: &Value) -> Result<PathBuf> {
    if app.canonicalize()?.as_os_str() != app.as_os_str()
        || archive.canonicalize()?.as_os_str() != archive.as_os_str()
        || read_evidence(&archive.join("snapshot.json"))? != *snapshot
    {
        return Err("WPT map and archived snapshot disagree".into());
    }
    let (project, worktree) = roots(app)?;
    check_paths(app, snapshot, &project, worktree.as_deref())?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_project_is_the_staged_app() {
        let app = std::env::temp_dir().join("wpt-app");
        let check = |snapshot: &Value| check_paths(&app, snapshot, &app, None);
        let snapshot = json!({"projectRoot":app,"worktree":null,"app":""});
        check(&snapshot).expect("standalone");
        for (key, value) in [
            ("projectRoot", json!(app.parent())),
            ("worktree", json!(app)),
            ("app", json!(".")),
            ("app", json!(app)),
        ] {
            let mut changed = snapshot.clone();
            changed[key] = value;
            assert!(check(&changed).is_err(), "{key}");
        }
    }

    #[test]
    fn git_app_is_relative_to_its_exact_checkout() {
        let primary = std::env::temp_dir().join("primary");
        let linked = std::env::temp_dir().join("linked");
        for checkout in [&primary, &linked] {
            let relative = Path::new("target").join("wpt-app");
            let app = checkout.join(&relative);
            let check = |snapshot: &Value| check_paths(&app, snapshot, &primary, Some(checkout));
            let snapshot = json!({"projectRoot":primary,"worktree":checkout,"app":relative});
            check(&snapshot).expect("Git checkout");
            for (key, value) in [
                ("projectRoot", json!(linked)),
                ("projectRoot", json!(app)),
                ("worktree", Value::Null),
                ("worktree", json!(checkout.join("target"))),
                ("app", json!(app)),
                ("app", json!("target/./wpt-app")),
                ("app", json!("target//wpt-app")),
                ("app", json!("target/discard/../wpt-app")),
                ("app", json!("target/wpt-app/")),
                ("app", json!("")),
            ] {
                let mut changed = snapshot.clone();
                changed[key] = value;
                assert!(check(&changed).is_err(), "{changed}");
            }
            let renamed = json!({"projectRoot":checkout.join("target"),"worktree":checkout.join("target"),"app":"wpt-app"});
            assert!(check(&renamed).is_err());
        }
    }
}
