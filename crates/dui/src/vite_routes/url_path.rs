//! Route paths as URL paths.
use serde_json::Value;
use std::fmt::Write;
use url::Url;

pub(super) fn join(parent: &str, child: &str) -> String {
    // JavaScript trims U+FEFF and keeps U+0085.
    let child =
        child.trim_matches(|ch: char| ch == '\u{feff}' || (ch.is_whitespace() && ch != '\u{85}'));
    if child.is_empty() {
        return or_root(parent).to_owned();
    }
    if child.starts_with('/') {
        return child.to_owned();
    }
    format!("{}/{child}", parent.trim_end_matches('/'))
}

pub(super) fn or_root(path: &str) -> &str {
    if path.is_empty() { "/" } else { path }
}

/// A same-origin absolute path that a URL parser leaves unchanged.
pub(super) fn is_local(path: &str) -> bool {
    path.starts_with('/')
        && !path.contains("//")
        && !path.contains(['?', '#', '\\'])
        && !path.split('/').any(|part| part == "." || part == "..")
        && Url::parse("http://localhost")
            .and_then(|base| base.join(path))
            .is_ok_and(|url| pathname(&url) == path)
}

/// The path as browsers and Node print it. The `url` crate leaves `^` unencoded.
fn pathname(url: &Url) -> String {
    url.path().replace('^', "%5E")
}

/// A static redirect target, resolved against the route's own path.
pub(super) fn redirect(to: &str, route: &str) -> Option<String> {
    if to.contains(['{', '}', ':', '*']) {
        return None;
    }
    let slash = if route.ends_with('/') { "" } else { "/" };
    let url = Url::parse(&format!("http://route{route}{slash}"))
        .and_then(|base| base.join(to))
        .ok()?;
    let path = pathname(&url);
    let trimmed = path.strip_suffix('/').filter(|rest| !rest.is_empty());
    Some(trimmed.unwrap_or(&path).to_owned())
}

/// The configured value of a route parameter, encoded as one path segment.
pub(super) fn parameter(profile: &Value, name: &str) -> Option<String> {
    let value = profile["routeParams"][name].as_str()?;
    if ["", ".", ".."].contains(&value) {
        return None;
    }
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    Some(out)
}
