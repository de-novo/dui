//! Which Astro page file stands behind each built route.

use super::text::order;

/// The sources whose text a built page shows.
pub(super) const PAGE_EXTENSIONS: [&str; 3] = ["astro", "md", "mdx"];

/// The route of a built file, given relative to `dist/`.
pub(super) fn built_route(file: &str) -> Option<String> {
    if file.starts_with("_/") || file.starts_with("_astro/") {
        return None;
    }
    let route = file.strip_suffix(".html")?;
    if route == "index" {
        return Some("/".to_owned());
    }
    let route = route.strip_suffix("/index").unwrap_or(route);
    Some(format!("/{}", route.trim_matches('/')))
}

/// The same-site path a link names, without query, fragment and trailing slashes.
pub(super) fn linked_route(href: &str) -> Option<String> {
    if !href.starts_with('/') || href.starts_with("//") {
        return None;
    }
    let path = href.split(['?', '#']).next().unwrap_or_default();
    if path.contains("..") || path.contains('\\') {
        return None;
    }
    let path = path.trim_end_matches('/');
    Some(if path.is_empty() { "/" } else { path }.to_owned())
}

/// Whether the name ends in one of the extensions, in any case.
pub(super) fn has_extension(file: &str, extensions: &[&str]) -> bool {
    without_extension(file, extensions).is_some()
}

pub(super) fn without_extension<'a>(file: &'a str, extensions: &[&str]) -> Option<&'a str> {
    let (stem, found) = file.rsplit_once('.')?;
    extensions
        .iter()
        .any(|extension| found.eq_ignore_ascii_case(extension))
        .then_some(stem)
}

/// The route pattern of a page file below `src/pages`. Parameters keep their brackets.
fn pattern(file: &str) -> String {
    pattern_from_stem(without_extension(file, &PAGE_EXTENSIONS).unwrap_or(file))
}

pub(super) fn pattern_from_stem(stem: &str) -> String {
    let stem = stem.strip_prefix("src/pages/").unwrap_or(stem);
    let mut parts: Vec<&str> = stem.split('/').filter(|part| !part.is_empty()).collect();
    if parts.last() == Some(&"index") {
        parts.pop();
    }
    format!("/{}", parts.join("/"))
}

/// How exactly a pattern names a route. A fixed segment counts four times a parameter.
fn score(pattern: &str, route: &str) -> Option<usize> {
    let mut segments = route.split('/').filter(|part| !part.is_empty());
    let mut score = 0;
    for part in pattern.split('/').filter(|part| !part.is_empty()) {
        if part.starts_with("[...") {
            return Some(score + segments.count());
        }
        let segment = segments.next()?;
        if part.starts_with('[') && part.ends_with(']') {
            score += 1;
        } else if part == segment {
            score += 4;
        } else {
            return None;
        }
    }
    segments.next().is_none().then_some(score)
}

/// The page files of a project with their patterns.
pub(super) struct Pages {
    /// File and pattern, in path order.
    files: Vec<(String, String)>,
}

impl Pages {
    pub(super) fn new(files: Vec<String>) -> Self {
        let files = files
            .into_iter()
            .map(|file| {
                let pattern = pattern(&file);
                (file, pattern)
            })
            .collect();
        Self { files }
    }

    /// The page that declares a route: the first with exactly this path, else the parameter
    /// page that matches best.
    pub(super) fn source(&self, route: &str) -> Option<&str> {
        let exact = self
            .files
            .iter()
            .find(|(_, pattern)| !pattern.contains('[') && pattern == route);
        if let Some((file, _)) = exact {
            return Some(file);
        }
        let mut best: Option<(&str, usize)> = None;
        for (file, pattern) in &self.files {
            if pattern.contains('[')
                && let Some(score) = score(pattern, route)
                && best.is_none_or(|(_, highest)| score > highest)
            {
                best = Some((file, score));
            }
        }
        best.map(|(file, _)| file)
    }
}

/// The routes an edit of a source file can change. `None` is every route: a layout or a
/// component can stand on any page.
pub(super) fn affected_routes(file: &str, routes: &[String]) -> Option<Vec<String>> {
    if !file.starts_with("src/pages/") {
        return None;
    }
    let pattern = pattern(file);
    if !pattern.contains('[') {
        return Some(vec![pattern]);
    }
    let matched: Vec<String> = routes
        .iter()
        .filter(|route| score(&pattern, route).is_some())
        .cloned()
        .collect();
    Some(if matched.is_empty() {
        routes.to_vec()
    } else {
        matched
    })
}

pub(super) fn sorted_unique(mut values: Vec<String>) -> Vec<String> {
    values.sort_by(|a, b| order(a, b));
    values.dedup();
    values
}
