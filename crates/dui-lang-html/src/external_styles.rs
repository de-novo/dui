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
