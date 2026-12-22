//! Owns the `map` command: which kind of source it maps and whether it captures the cells.

use super::options::Failure;
use crate::{
    html_map, native_capture,
    ports::{Reply, failure},
    screen_map::{self, WebTarget},
    tsx_map,
};
use dui_lang_html::DirectoryScope;
use std::{ffi::OsString, path::Path};

/// Maps plan screens, states and widths without starting a browser; `--capture` captures
/// every planned cell (docs/en/web-viewer.md#shared-screen-maps, AGENTS.md#never).
/// `--no-capture` states the default.
pub(super) fn map_command(tail: &[OsString]) -> Reply {
    let capture = tail.iter().any(|arg| arg == "--capture");
    let rest: Vec<_> = tail
        .iter()
        .filter(|arg| *arg != "--capture" && *arg != "--no-capture" && *arg != "--no-execute")
        .collect();
    let (rest, directory_scope) = take_directory_scope(&rest)?;
    let (project, option, value) = match rest {
        [command, source, recordings] if *command == "attach" => {
            return native_capture::attach(Path::new(source), Path::new(recordings));
        }
        [command, ..] if *command == "attach" => {
            return Err(failure(2, "expected map attach SOURCE_RUN RECORDINGS_JSON"));
        }
        [] => return screen_map::capture(Path::new("."), capture),
        [root] if !is_target_option(root) => {
            return screen_map::capture(Path::new(root), capture);
        }
        [option, value] => (Path::new("."), option, value),
        [project, option, value] => (Path::new(project), option, value),
        _ => return Err(usage()),
    };
    match option.to_str() {
        Some("--html-dir") if capture => Err(failure(
            2,
            "--html-dir selects local documents and cannot be used with --capture",
        )),
        Some("--html-dir") => {
            html_map::publish_directory(project, Path::new(value), directory_scope)
        }
        Some("--entry") if capture => Err(failure(
            2,
            "--entry maps TSX source; use --capture with a runnable project",
        )),
        Some("--entry") => tsx_map::publish(project, Path::new(value)),
        Some("--build-dir") => {
            let target = WebTarget::BuildDir(Path::new(value));
            screen_map::capture_target(project, Some(target), capture)
        }
        Some("--url") => {
            let url = value
                .to_str()
                .ok_or_else(|| failure(2, "expected a UTF-8 URL"))?;
            screen_map::capture_target(project, Some(WebTarget::Url(url)), capture)
        }
        _ => Err(usage()),
    }
}

fn is_target_option(argument: &OsString) -> bool {
    ["--url", "--entry", "--build-dir", "--html-dir"]
        .iter()
        .any(|option| argument == option)
}

/// `--direct-only` limits a directory of documents and is only valid as the last argument.
fn take_directory_scope<'r, 'a>(
    arguments: &'r [&'a OsString],
) -> Result<(&'r [&'a OsString], DirectoryScope), Failure> {
    match arguments {
        [target @ .., last]
            if *last == "--direct-only"
                && matches!(target, [option, _] | [_, option, _] if *option == "--html-dir") =>
        {
            Ok((target, DirectoryScope::Direct))
        }
        _ if arguments.iter().any(|arg| *arg == "--direct-only") => Err(failure(
            2,
            "expected map [PROJECT] --html-dir DIR --direct-only",
        )),
        _ => Ok((arguments, DirectoryScope::Recursive)),
    }
}

fn usage() -> Failure {
    failure(
        2,
        "expected map [PROJECT] [--entry ENTRY.tsx | --html-dir DIR [--direct-only] | --url URL | --build-dir DIR] [--capture]",
    )
}
