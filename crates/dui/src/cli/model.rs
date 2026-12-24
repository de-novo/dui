//! Owns the `model` command: the source model of one entry file.

use super::options::Failure;
use crate::{
    ports::{Reply, failure},
    tsx_map,
};
use serde_json::json;
use std::{ffi::OsString, path::Path};

#[derive(Default)]
struct ModelOptions<'a> {
    built_css: Option<&'a Path>,
    viewport_width: Option<u32>,
    root_attribute: Option<(&'a str, &'a str)>,
}

fn usage() -> Failure {
    failure(
        2,
        "expected model PROJECT ENTRY.tsx [--built-css FILE [--viewport-width PX] [--root-attribute NAME=VALUE]]",
    )
}

impl<'a> ModelOptions<'a> {
    fn parse(options: &'a [OsString]) -> Result<Self, Failure> {
        let mut parsed = Self::default();
        for pair in options.chunks(2) {
            match pair {
                [flag, path] if flag == "--built-css" && parsed.built_css.is_none() => {
                    parsed.built_css = Some(Path::new(path));
                }
                [flag, raw] if flag == "--root-attribute" && parsed.root_attribute.is_none() => {
                    parsed.root_attribute = Some(
                        raw.to_str()
                            .and_then(|s| s.split_once('='))
                            .ok_or_else(|| failure(2, "expected root attribute NAME=VALUE"))?,
                    );
                }
                [flag, raw] if flag == "--viewport-width" && parsed.viewport_width.is_none() => {
                    parsed.viewport_width = Some(
                        raw.to_str()
                            .and_then(|s| s.parse::<u32>().ok())
                            .filter(|w| *w > 0)
                            .ok_or_else(|| {
                                failure(2, "expected a positive viewport width in CSS pixels")
                            })?,
                    );
                }
                _ => return Err(usage()),
            }
        }
        Ok(parsed)
    }
}

pub(super) fn model_command(tail: &[OsString]) -> Reply {
    let [project, entry, options @ ..] = tail else {
        return Err(usage());
    };
    let options = ModelOptions::parse(options)?;
    let mut semantic_service = tsx_map::start_semantic_service(Path::new(project));
    let model = dui_lang_typescript::extract_in_context_with_oracle(
        Path::new(project),
        Path::new(entry),
        options.built_css,
        options.viewport_width,
        options.root_attribute,
        semantic_service.as_deref_mut(),
    )
    .map_err(|reason| failure(2, &reason))?;
    let raw = model
        .to_json()
        .map_err(|error| failure(3, &error.to_string()))?;
    Ok(json!({ "__rawStdout": raw }))
}
