//! Stylesheets a document loads from outside the project, answered from the cache.

#[derive(Clone, Debug, Default)]
pub(super) struct RemoteCssState {
    pub(crate) readable: bool,
    pub(crate) cascade_path: Option<String>,
    pub(crate) sha256: Option<String>,
    pub(crate) unknown_reason: Option<String>,
    /// A successful response the browser certainly refuses as CSS. Such a sheet has no rules;
    /// it is a failed load, not unknown cascade evidence.
    pub(crate) failed_reason: Option<String>,
}

pub(super) fn external_stylesheet_url(href: &str) -> Option<String> {
    let absolute = if let Some(rest) = href.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        href.to_owned()
    };
    let mut url = url::Url::parse(&absolute).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    url.set_fragment(None);
    Some(url.to_string())
}

/// The external stylesheet a document names, as the model lists it: an HTTP URL. A sheet with
/// another scheme is never fetched and only stays an unread sheet of its document.
pub(super) fn listed_external_url(href: &str) -> Option<String> {
    let http = ["https://", "http://", "//"]
        .into_iter()
        .any(|start| href.starts_with(start));
    if http {
        Some(href.to_owned())
    } else {
        external_stylesheet_url(href)
    }
}

/// Why the rules of an external stylesheet that was not fetched are unknown.
pub(super) fn unfetched_reason(href: &str) -> &'static str {
    if href.contains("://") && listed_external_url(href).is_none() {
        "stylesheets are fetched over HTTP and HTTPS only"
    } else {
        "external stylesheet rules are unavailable without fetching"
    }
}
