//! Owns the `--version` and `update` commands.

use super::options::Arguments;
use crate::{
    ports::{Reply, failure},
    update,
};
use serde_json::{Value, json};
use std::{ffi::OsString, path::Path};

pub(super) fn version() -> Value {
    let mut info = json!({
        "name": "dui",
        "version": update::VERSION,
        "tag": update::release_tag(),
    });
    if !cfg!(feature = "source-edit") {
        info["sourceEdit"] = json!(false);
    }
    info
}

pub(super) fn update_command(tail: &[OsString]) -> Reply {
    let mut check_only = false;
    let mut repo: Option<&str> = None;
    let mut tag: Option<&str> = None;
    let mut install_dir: Option<&Path> = None;
    let mut arguments = Arguments::new(tail);
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--check") => check_only = true,
            Some(option @ "--repo") => repo = Some(arguments.text(option)?),
            Some(option @ "--tag") => tag = Some(arguments.text(option)?),
            Some(option @ "--install-dir") => install_dir = Some(arguments.path(option)?),
            _ => {
                return Err(failure(
                    2,
                    "expected update [--check] [--tag TAG] [--repo URL] [--install-dir DIR]",
                ));
            }
        }
    }
    let repo = update::repo_url(repo);
    if check_only {
        update::check(&repo)
    } else if !cfg!(feature = "source-edit") {
        Err(failure(
            2,
            "viewer-only builds require reinstalling with DUI_VIEWER_ONLY=1",
        ))
    } else {
        update::apply(&repo, tag, install_dir)
    }
}
