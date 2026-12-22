//! Checks the resources that were fetched for an execution or a document.

use super::check::Check;
use super::text::is_sha256;
use crate::source_model::execution::RemoteResource;

/// An HTTP(S) origin is `scheme://host[:port]` and nothing more: no userinfo,
/// path, query or fragment. Checked by hand because the core carries no URL
/// parser and an origin's shape is fixed.
fn valid_origin(value: &str) -> bool {
    let Some(authority) = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
    else {
        return false;
    };
    if authority.is_empty()
        || authority
            .bytes()
            .any(|byte| matches!(byte, b'/' | b'?' | b'#' | b'@') || byte.is_ascii_whitespace())
    {
        return false;
    }
    let port = if authority.starts_with('[') {
        match authority.split_once(']') {
            Some((inside, tail)) if inside.len() > 1 => match tail.strip_prefix(':') {
                Some(port) => Some(port),
                None if tail.is_empty() => None,
                None => return false,
            },
            _ => return false,
        }
    } else {
        match authority.split_once(':') {
            Some((host, port)) if !host.is_empty() => Some(port),
            Some(_) => return false,
            None => None,
        }
    };
    port.is_none_or(|port| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
}

impl Check<'_> {
    pub(super) fn remote_resources(&mut self, resources: &[RemoteResource], pointer_prefix: &str) {
        for (index, pair) in resources.windows(2).enumerate() {
            if let [left, right] = pair {
                let ordering = left
                    .url
                    .cmp(&right.url)
                    .then_with(|| left.kind.cmp(&right.kind));
                if ordering != std::cmp::Ordering::Less {
                    let message = if left.url == right.url && left.kind == right.kind {
                        format!(
                            "duplicate remote resource {:?} kind {:?}",
                            left.url, left.kind
                        )
                    } else {
                        "must be sorted by url and kind".to_owned()
                    };
                    self.error(format!("{pointer_prefix}/{index}"), message);
                }
            }
        }
        for (index, resource) in resources.iter().enumerate() {
            let pointer = format!("{pointer_prefix}/{index}");
            if !(resource.url.starts_with("https://") || resource.url.starts_with("http://")) {
                self.error(format!("{pointer}/url"), "must be an HTTP(S) URL");
            }
            self.non_empty(format!("{pointer}/finalUrl"), &resource.final_url);
            self.non_empty(format!("{pointer}/fetchedAt"), &resource.fetched_at);
            if let Some(origin) = resource.request_origin.as_ref()
                && !valid_origin(origin)
            {
                self.error(
                    format!("{pointer}/requestOrigin"),
                    "must be an HTTP(S) origin: scheme, host and optional port only",
                );
            }
            if !is_sha256(&resource.sha256) {
                self.error(format!("{pointer}/sha256"), "must be lowercase hex SHA-256");
            }
            if resource.asset != format!("remote-{}", resource.sha256) {
                self.error(format!("{pointer}/asset"), "must be remote-<sha256>");
            }
        }
    }
}
