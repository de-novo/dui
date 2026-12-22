//! Owns mapping same-origin asset URLs to files of the built artifact.

use std::{
    fs,
    path::{Path, PathBuf},
};

fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] != b'%' {
            out.push(bytes[index]);
            index += 1;
            continue;
        }
        if index + 2 >= bytes.len() {
            return None;
        }
        let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).ok()?;
        let value = u8::from_str_radix(hex, 16).ok()?;
        out.push(value);
        index += 3;
    }
    String::from_utf8(out).ok()
}

pub(crate) fn valid_asset_prefix(value: &str) -> bool {
    value.len() <= 1024
        && value
            .strip_prefix('/')
            .and_then(|path| path.strip_suffix('/'))
            .is_some_and(|path| {
                path.split('/').all(|part| {
                    !matches!(part, "" | "." | "..")
                        && part
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
                })
            })
}

#[derive(Clone, Copy)]
pub(super) struct ArtifactAssets<'a> {
    pub(super) root: &'a Path,
    pub(super) prefix: Option<&'a str>,
}

pub(super) fn same_origin_script_file(
    assets: ArtifactAssets<'_>,
    base_url: &str,
    href: Option<&str>,
    src: &str,
) -> Result<Option<PathBuf>, String> {
    if src.trim().is_empty() {
        return Err("empty script src".to_owned());
    }
    let base = url::Url::parse(base_url).map_err(|error| error.to_string())?;
    let resolution_base = match href {
        Some(href) => base
            .join(href.trim())
            .map_err(|_| "invalid document base URL")?,
        None => base.clone(),
    };
    let url = resolution_base
        .join(&crate::remote_resources::decode_attribute(src))
        .map_err(|error| format!("invalid script src: {error}"))?;
    if url.origin() != base.origin() {
        return Ok(None);
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("credentialed script URL".to_owned());
    }
    let path =
        percent_decode(url.path()).ok_or_else(|| "unsupported script URL encoding".to_owned())?;
    if path.contains('\0') || path.contains('\\') {
        return Err("unsupported script URL path".to_owned());
    }
    if path
        .split('/')
        .any(|segment| segment == ".." || segment == "." && !segment.is_empty())
    {
        return Err("script URL path escapes the artifact root".to_owned());
    }
    let relative = if let Some(prefix) = assets.prefix {
        url.path()
            .strip_prefix(prefix)
            .filter(|tail| {
                !tail.is_empty()
                    && !tail.contains('%')
                    && !tail.contains("//")
                    && !tail.starts_with('/')
            })
            .ok_or_else(|| "script URL is outside the declared asset prefix".to_owned())?
    } else {
        path.trim_start_matches('/')
    };
    let candidate = assets.root.join(relative);
    let artifact = fs::canonicalize(assets.root).map_err(|error| error.to_string())?;
    let candidate = fs::canonicalize(&candidate)
        .map_err(|_| "same-origin script file is absent from the artifact root".to_owned())?;
    if candidate != artifact && candidate.starts_with(&artifact) && candidate.is_file() {
        Ok(Some(candidate))
    } else {
        Err("script URL path escapes the artifact root".to_owned())
    }
}
