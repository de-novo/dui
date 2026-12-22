//! Owns the arguments of the viewer commands.

use crate::{ports::failure, viewer};
use serde_json::Value;

pub(super) struct ViewInvocation {
    pub(super) viewer: viewer::Preference,
    pub(super) run_dirs: Vec<std::path::PathBuf>,
    pub(super) port: u16,
    pub(super) open_browser: bool,
    pub(super) execution_enabled: bool,
}

pub(super) enum ViewParse {
    Help,
    Run(ViewInvocation),
}

pub(super) fn parse_view_args(
    cmd: &std::ffi::OsString,
    tail: &[std::ffi::OsString],
) -> Result<ViewParse, (u8, Value)> {
    let mut port: u16 = 0;
    let mut open_browser = cmd == "open";
    let mut requested = std::env::var_os("DUI_VIEWER");
    let mut execution_enabled = true;
    let mut run_dirs = Vec::new();
    let mut iter = tail.iter();
    while let Some(arg) = iter.next() {
        if arg == "--viewer" {
            requested = Some(
                iter.next()
                    .ok_or_else(|| failure(2, "missing value for --viewer"))?
                    .clone(),
            );
        } else if arg == "--no-open" || arg == "--no-browser" {
            open_browser = false;
        } else if arg == "--no-execute" {
            execution_enabled = false;
        } else if arg == "--port" {
            let Some(val) = iter.next() else {
                return Err(failure(2, "missing value for --port"));
            };
            port = val
                .to_str()
                .and_then(|s| s.parse::<u16>().ok())
                .ok_or_else(|| failure(2, "invalid --port"))?;
        } else if arg == "--help" || arg == "-h" {
            return Ok(ViewParse::Help);
        } else if arg.to_str().is_some_and(|a| a.starts_with('-')) {
            return Err(failure(
                2,
                &format!(
                    "unknown option {} for dui {}; run dui {} --help",
                    arg.to_string_lossy(),
                    cmd.to_string_lossy(),
                    cmd.to_string_lossy()
                ),
            ));
        } else {
            // A run directory holds graph.json; anything else would show an empty viewer.
            let dir = std::path::PathBuf::from(arg);
            if !dir.join("graph.json").is_file() {
                return Err(failure(
                    2,
                    &format!(
                        "{} is not a dui run directory (no graph.json)",
                        dir.display()
                    ),
                ));
            }
            run_dirs.push(dir);
        }
    }
    let viewer = match requested.as_deref().map(std::ffi::OsStr::to_str) {
        None | Some(Some("gpui")) => viewer::Preference::Gpui,
        Some(Some("canvas")) => viewer::Preference::Canvas,
        _ => {
            return Err(failure(
                2,
                "expected gpui or canvas for --viewer or DUI_VIEWER",
            ));
        }
    };
    Ok(ViewParse::Run(ViewInvocation {
        viewer,
        run_dirs,
        port,
        open_browser,
        execution_enabled,
    }))
}

#[cfg(test)]
mod tests {
    use crate::cli::run_with;

    #[test]
    fn open_help_and_bad_arguments_never_start_a_viewer() {
        let args = |a: &[&str]| a.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        for help in [["open", "--help"], ["serve", "-h"]] {
            let body = run_with(args(&help)).expect("help");
            assert!(
                body["__rawStdout"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("Usage: dui open"))
            );
        }
        let (code, body) = run_with(args(&["open", "--bogus"])).expect_err("unknown option");
        assert_eq!(code, 2);
        assert!(
            body["reason"]
                .as_str()
                .is_some_and(|r| r.contains("--bogus"))
        );
        let empty = tempfile::tempdir().expect("dir");
        let path = empty.path().to_string_lossy().into_owned();
        let (code, body) = run_with(args(&["serve", &path])).expect_err("not a run");
        assert_eq!(code, 2);
        assert!(body["reason"].as_str().is_some_and(|r| r.contains(&path)));
    }

    #[test]
    fn viewer_selection_and_no_browser_alias() {
        for (name, expected) in [
            ("canvas", crate::viewer::Preference::Canvas),
            ("gpui", crate::viewer::Preference::Gpui),
        ] {
            let parsed = super::parse_view_args(
                &"open".into(),
                &["--viewer".into(), name.into(), "--no-browser".into()],
            )
            .expect("viewer");
            let super::ViewParse::Run(invocation) = parsed else {
                panic!("expected viewer")
            };
            assert_eq!(invocation.viewer, expected);
            assert!(!invocation.open_browser);
        }
        assert!(
            super::parse_view_args(&"open".into(), &["--viewer".into(), "unknown".into()]).is_err()
        );
        assert!(super::parse_view_args(&"open".into(), &["--viewer".into()]).is_err());
    }

    #[test]
    fn open_no_execute_parses_as_static_only() {
        let run = tempfile::tempdir().expect("dir");
        std::fs::write(run.path().join("graph.json"), "{}").expect("graph");
        let path = run.path().as_os_str().to_owned();
        let parsed = super::parse_view_args(
            &std::ffi::OsString::from("open"),
            &[path, "--no-execute".into()],
        )
        .expect("valid viewer arguments");
        let super::ViewParse::Run(invocation) = parsed else {
            panic!("expected viewer invocation");
        };
        assert!(!invocation.execution_enabled);
        let parsed = super::parse_view_args(&std::ffi::OsString::from("open"), &[])
            .expect("default viewer arguments");
        let super::ViewParse::Run(invocation) = parsed else {
            panic!("expected viewer invocation");
        };
        assert!(invocation.execution_enabled);
    }
}
