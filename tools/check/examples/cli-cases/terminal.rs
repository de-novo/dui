//! Capture a terminal program at two widths and compare an edit to its screen.
use super::{Case, Result, Value, array, fs, hosts, json, mobile, path, read, string};
use std::io::{Read, Write};

const JOBS: &str = "jobs.txt";

/// Switches between two screens on Tab, as an application with its own terminal modes does.
#[cfg(unix)]
pub(super) fn application() -> Result {
    use rustix::termios::{OptionalActions, isatty, tcgetattr, tcgetwinsize, tcsetattr};
    let mut input = std::io::stdin();
    let cols = tcgetwinsize(std::io::stdout()).map_or(80, |size| size.ws_col);
    if isatty(&input) {
        let mut mode = tcgetattr(&input)?;
        mode.make_raw();
        tcsetattr(&input, OptionalActions::Now, &mode)?;
    }
    let jobs = fs::read_to_string(JOBS)?;
    let mut settings = false;
    draw(cols, settings, &jobs)?;
    let mut key = [0];
    while input.read(&mut key)? == 1 {
        match key[0] {
            b'\t' => {
                settings = !settings;
                draw(cols, settings, &jobs)?;
            }
            b'q' | 3 => break,
            _ => {}
        }
    }
    Ok(())
}
#[cfg(not(unix))]
pub(super) fn application() -> Result {
    Err("terminal capture needs a Unix pseudoterminal".into())
}

#[cfg_attr(not(unix), allow(dead_code))]
fn draw(cols: u16, settings: bool, jobs: &str) -> Result {
    let border = "─".repeat(usize::from(cols.saturating_sub(2).max(10)));
    let (color, title, line) = if settings {
        (
            33,
            "Settings   [Tab: Dashboard] cols=",
            "Theme: Dark Monochrome",
        )
    } else {
        (32, "Dashboard  [Tab: Settings]  cols=", jobs)
    };
    let mut out = std::io::stdout().lock();
    write!(
        out,
        "\x1b[2J\x1b[1;1H\x1b[1;36m┌{border}┐\x1b[0m\r\n\x1b[1;{color}m│ {title}{cols}\x1b[0m\r\n│ {line}\r\n\x1b[1;36m└{border}┘\x1b[0m\r\n"
    )?;
    Ok(out.flush()?)
}

pub(super) fn check(c: &Case) -> Result<Value> {
    let jobs = c.site.join(JOBS);
    fs::write(&jobs, "Active Jobs: 3")?;
    let manifest = c.manifest(json!({
        "host": "pty",
        "command": hosts::command(&["terminal"])?,
        "path": "/dashboard",
        "widths": [80, 120],
        "rows": 12,
        "settleMs": 120,
        "scenarios": [{"path":"/settings","keys":["Tab"]}],
    }))?;
    let [first, second, missing] =
        ["out-1", "out-2", "out-missing"].map(|name| c.dir.path().join(name));
    c.run(&["run", path(&c.site), path(&manifest), path(&first)])?;
    let report = read(first.join("report.json"))?;
    assert_eq!(report["coverage"]["verified"], 4);
    let cell = |route: &str, width: u32| {
        array(&report["cells"])
            .iter()
            .find(|cell| cell["path"] == route && cell["width"] == width)
            .ok_or_else(|| format!("missing {route} at {width}"))
    };
    let dashboard = cell("/dashboard", 80)?;
    let settings = cell("/settings", 120)?;
    for (cell, text) in [
        (dashboard, "Active Jobs: 3"),
        (dashboard, "cols=80"),
        (settings, "Theme: Dark Monochrome"),
        (settings, "cols=120"),
    ] {
        let screen = string(&cell["observation"]["text"]);
        assert!(screen.contains(text), "missing {text}: {screen}");
    }
    let nodes = array(&dashboard["observation"]["renderTree"]).len();
    assert!(nodes >= 3, "{nodes} nodes");
    assert!(first.join(string(&dashboard["image"])).try_exists()?);

    // Editing the program's source must invalidate the cached capture.
    fs::write(&jobs, "Active Jobs: 9")?;
    c.run(&["run", path(&c.site), path(&manifest), path(&second)])?;
    let diff = c.run(&["diff", path(&first), path(&second)])?;
    let changed = &diff["summary"]["changed"];
    assert!(changed.as_u64() >= Some(2), "{diff}");
    let changes = mobile::changes(&diff, "/dashboard")?;
    let has = |change: &Value, key: &str, text: &str| {
        change[key].as_str().is_some_and(|line| line.contains(text))
    };
    assert!(
        changes.iter().any(|change| change["tag"] == "tui-row"
            && has(change, "beforeText", "Active Jobs: 3")
            && has(change, "afterText", "Active Jobs: 9")),
        "{changes:?}"
    );
    let reason = mobile::unrenderable(
        c,
        &[("DUI_PTY_PYTHON", "/nonexistent/python3")],
        &["run", path(&c.site), path(&manifest), path(&missing)],
        "universal-tui",
        "no-pty-env",
    )?;
    Ok(json!({
        "status": "ok",
        "verifiedCells": report["coverage"]["verified"],
        "renderNodesOn80": nodes,
        "diffChangedCells": changed,
        "missingEnvReason": reason,
    }))
}
