//! Search the screens of a captured run in the native desktop viewer.
use super::{Case, Command, Result, Value, json, show, string};

/// Give the native search control the routes of a real browser capture.
pub(super) fn search(c: &Case) -> Result<Value> {
    let report = c.run(&["map", "examples/dispatch", "--capture"])?;
    show(
        Command::new("cargo")
            .args([
                "test",
                "--locked",
                "--manifest-path",
                "apps/desktop/Cargo.toml",
            ])
            .args(["view::screen_search::tests::search_captured_screens", "--"])
            .args(["--exact", "--ignored"])
            .env("DUI_DESKTOP_SEARCH_HOME", c.home("home/.dui")),
    )?;
    assert!(!string(&report["output"]).is_empty());
    Ok(json!({"status":"ok"}))
}
