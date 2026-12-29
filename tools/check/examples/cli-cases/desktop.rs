//! Render a captured run in the native desktop viewer and search its screens (#40).
use super::{Case, Command, PathBuf, Result, Value, array, env, fs, json, path, show, string};

const MANIFEST: &str = "apps/desktop/Cargo.toml";

/// The newest installed Rust 1.96 or later, unless the environment names one.
fn toolchain() -> Result<Option<String>> {
    if let Some(name) = env::var("DUI_RUST_TOOLCHAIN")
        .ok()
        .filter(|name| !name.is_empty())
    {
        return Ok(Some(name));
    }
    let Ok(out) = Command::new("rustup").args(["toolchain", "list"]).output() else {
        return Ok(None);
    };
    Ok(out
        .status
        .success()
        .then(|| newest(&String::from_utf8_lossy(&out.stdout)))
        .flatten())
}
fn newest(list: &str) -> Option<String> {
    let mut best = None;
    for line in list.lines() {
        let name = line.split_whitespace().next().unwrap_or_default();
        let minor = name
            .strip_prefix("1.")
            .and_then(|rest| rest.split_once('.'))
            .and_then(|(minor, _)| minor.parse::<u32>().ok())
            .filter(|minor| *minor >= 96);
        if let Some(minor) = minor
            && best.as_ref().is_none_or(|(found, _)| minor > *found)
        {
            best = Some((minor, name.to_owned()));
        }
    }
    best.map(|(_, name)| name)
}
/// A toolchain directory of the real home, which the case's own home hides.
fn tools(variable: &str, name: &str) -> Result<PathBuf> {
    if let Some(directory) = env::var_os(variable) {
        return Ok(directory.into());
    }
    Ok(env::home_dir().ok_or("missing home directory")?.join(name))
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let toolchain = toolchain()?;
    let mut tests = Command::new("cargo");
    tests.args(toolchain.iter().map(|name| format!("+{name}")));
    show(tests.args(["test", "--manifest-path", MANIFEST]))?;

    let [rustup, cargo] = [
        tools("RUSTUP_HOME", ".rustup")?,
        tools("CARGO_HOME", ".cargo")?,
    ];
    let mut env = vec![("RUSTUP_HOME", path(&rustup)), ("CARGO_HOME", path(&cargo))];
    if let Some(name) = &toolchain {
        env.push(("DUI_RUST_TOOLCHAIN", name));
    }
    let app = c.app("toggle", "desktop-fixture")?;
    // A partly verified capture still has an archive, so its exit code does not matter here.
    let capture = c
        .execute(&env, &["run", path(&app), path(&app.join("dui.json"))])?
        .json()?;
    let run = capture["output"].as_str().filter(|run| !run.is_empty());
    let run = run.ok_or_else(|| format!("no archive: {capture}"))?;
    let comment = json!({
        "run": run,
        "target": {"kind":"screen","path":"/"},
        "author": "reviewer",
        "body": "Desktop viewer comment check",
    })
    .to_string();
    c.expect(&env, &["comment", "add", &comment], 0)?;

    let home = c.home("home/.dui");
    let snapshot = |name: &str, view: &[&str]| -> Result<(Value, u64)> {
        let image = c.dir.path().join(name);
        let mut args = vec!["desktop", "--home", &home];
        args.extend(view);
        args.extend(["--snapshot-out", path(&image)]);
        let reply = c.expect(&env, &args, 0)?.json()?;
        assert_eq!(reply["ok"], true, "{reply}");
        let bytes = fs::metadata(&image)?.len();
        assert!(bytes > 4096, "{name} has only {bytes} bytes");
        Ok((reply, bytes))
    };
    let (overview, overview_bytes) = snapshot("desktop-overview.png", &[])?;
    let summary = &overview["summary"];
    assert_eq!(summary["runs"], 1);
    assert_eq!(summary["comments"], 1);
    assert!(summary["cells"].as_u64() >= Some(2), "{summary}");
    let (detail, detail_bytes) = snapshot("desktop-detail.png", &["--view", "detail"])?;
    let labels: Vec<_> = array(&detail["elements"])
        .iter()
        .filter_map(|element| element["label"].as_str())
        .collect();
    assert!(
        labels.iter().any(|label| label.contains("Resolve")),
        "no comment controls: {labels:?}"
    );
    Ok(json!({
        "ok": true,
        "renderer": overview["renderer"],
        "pixelWidth": overview["pixelWidth"],
        "pixelHeight": overview["pixelHeight"],
        "overviewPngBytes": overview_bytes,
        "detailPngBytes": detail_bytes,
        "summary": summary,
    }))
}

/// Give the native search control the routes of a real browser capture.
pub(super) fn search(c: &Case) -> Result<Value> {
    let report = c.run(&["map", "examples/dispatch", "--capture"])?;
    show(
        Command::new("cargo")
            .args(["test", "--locked", "--manifest-path", MANIFEST])
            .args(["view::screen_search::tests::search_captured_screens", "--"])
            .args(["--exact", "--ignored"])
            .env("DUI_DESKTOP_SEARCH_HOME", c.home("home/.dui")),
    )?;
    assert!(!string(&report["output"]).is_empty());
    Ok(json!({"status":"ok"}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_supported_toolchain_is_selected() {
        let list = "stable-x (default)\n1.95.0-x\n1.100.1-x\n1.97.0-x\nnightly-x\n";
        assert_eq!(newest(list).as_deref(), Some("1.100.1-x"));
        assert_eq!(newest("stable-x\n1.95.0-x\n"), None);
    }
}
