//! Joins, normalizes and classifies route paths.

pub(super) fn join_route(parent: &str, child: &str) -> String {
    let joined = if child.starts_with('/') {
        child.to_owned()
    } else if child.is_empty() {
        parent.to_owned()
    } else if parent.is_empty() || parent == "/" {
        format!("/{child}")
    } else {
        format!("{parent}/{child}")
    };
    normalize_route(&joined)
}

pub(super) fn normalize_route(path: &str) -> String {
    let mut normalized = if path.is_empty() {
        "/".to_owned()
    } else if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("/{path}")
    };
    while normalized.contains("//") {
        normalized = normalized.replace("//", "/");
    }
    while normalized.len() > 1 && normalized.ends_with('/') {
        normalized.pop();
    }
    normalized
}

pub(super) fn wildcard_route(path: &str) -> bool {
    path.split('/').any(|part| part.starts_with('*'))
}

pub(super) fn parameterized_route(path: &str) -> bool {
    path.split('/')
        .any(|part| part.len() > 1 && (part.starts_with(':') || part.starts_with('$')))
}

pub(super) fn resolve_redirect_target(base: &str, target: &str) -> String {
    if target.is_empty() || target.chars().any(|ch| matches!(ch, '{' | '}' | '*')) {
        return String::new();
    }
    if target.starts_with('/') {
        return normalize_route(target);
    }
    let base_path = if base.ends_with('/') {
        base.to_owned()
    } else {
        format!("{base}/")
    };
    let Ok(base_url) = url::Url::parse(&format!("https://dui.local{base_path}")) else {
        return String::new();
    };
    base_url
        .join(target)
        .ok()
        .map(|url| normalize_route(url.path()))
        .unwrap_or_default()
}
