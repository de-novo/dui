//! `/api/diff`: compares two runs and serves the overlay images of the comparison.

use crate::{
    diff::compare_with_options,
    viewer::{
        http::{NO_STORE, Request, Response},
        run_list::{review_root, sha256_hex},
        state::{SharedState, lock},
    },
};
use serde_json::json;
use std::fs;

/// The keys of the two runs a request compares.
struct RunPair<'r> {
    before: &'r str,
    after: &'r str,
}

impl<'r> RunPair<'r> {
    fn read(request: &'r Request) -> Result<Self, Response> {
        request.require_same_origin()?;
        request.require_get()?;
        match (request.given("before"), request.given("after")) {
            (Some(before), Some(after)) => Ok(Self { before, after }),
            _ => Err(Response::error(400, "missing-before-or-after")),
        }
    }

    fn key(&self) -> String {
        format!("{}:{}", self.before, self.after)
    }
}

pub(super) fn compare(request: &Request, state: &SharedState) -> Result<Response, Response> {
    let pair = RunPair::read(request)?;
    let (before, after, overlays) = {
        let mut guard = lock(state)?;
        let (Some(before), Some(after)) = (
            review_root(&guard, pair.before),
            review_root(&guard, pair.after),
        ) else {
            return Err(Response::error(404, "run-not-found"));
        };
        let overlays = guard
            .diff_overlay_dirs
            .entry(pair.key())
            .or_insert_with(|| {
                let id = sha256_hex(&format!("{}:{}", before.display(), after.display()));
                std::env::temp_dir().join(format!("dui-viewer-diff-{}", &id[..16]))
            })
            .clone();
        (before, after, overlays)
    };
    let include_pixels = !matches!(
        request.query.get("pixels").map(String::as_str),
        Some("0" | "false")
    );
    let overlay_target = include_pixels.then_some(overlays.as_path());
    let reply = compare_with_options(&before, &after, overlay_target, include_pixels);
    Ok(Response::from_reply(reply.map(|parsed| {
        json!({
            "beforeRunKey": pair.before,
            "afterRunKey": pair.after,
            "summary": parsed["summary"],
            "screens": parsed["screens"],
        })
    })))
}

pub(super) fn overlay(request: &Request, state: &SharedState) -> Result<Response, Response> {
    let pair = RunPair::read(request)?;
    overlay_image(request, state, &pair)
        .map(|png| Response::new(200, "image/png", NO_STORE, png))
        .ok_or_else(|| Response::empty(404))
}

fn overlay_image(request: &Request, state: &SharedState, pair: &RunPair<'_>) -> Option<Vec<u8>> {
    let file = request
        .query
        .get("file")
        .filter(|name| is_valid_overlay_name(name))?;
    let dir = state
        .lock()
        .ok()
        .and_then(|guard| guard.diff_overlay_dirs.get(&pair.key()).cloned())?;
    let target = dir.join(file).canonicalize().ok()?;
    (target.parent() == Some(dir.canonicalize().ok()?.as_path())).then(|| fs::read(&target).ok())?
}

fn is_valid_overlay_name(name: &str) -> bool {
    name.len() == 25
        && name.ends_with("-diff.png")
        && name[..16].bytes().all(|b| b.is_ascii_hexdigit())
}
