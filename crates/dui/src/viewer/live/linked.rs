//! Parameter values witnessed in documents already loaded by this run.
use super::Inner;
use dui_core::{
    html_parser::{HtmlNodeKind, parse},
    source_model::Screen,
};
use dui_expand::document_route::{normalize_route_path, screen_matches_route};
use url::Url;

pub(super) struct Linked {
    pub address: String,
    pub from: String,
}

pub(super) fn find(inner: &Inner, screen: &Screen, screens: &[Screen]) -> Option<Linked> {
    let pattern = screen.route_template.as_ref()?;
    // When several rest patterns share a directory, only the first one
    // takes the directory itself. The others need a link with a value.
    let prefix = pattern
        .rsplit_once("/*")
        .filter(|(_, rest)| rest.ends_with('?'))
        .map(|(prefix, _)| prefix);
    let shared = prefix.filter(|prefix| {
        screens
            .iter()
            .take_while(|other| other.id != screen.id)
            .any(|other| {
                other
                    .route_template
                    .as_deref()
                    .and_then(|p| p.rsplit_once("/*"))
                    .is_some_and(|(base, rest)| base == *prefix && rest.ends_with('?'))
            })
    });
    let documents = {
        let state = inner.lock()?;
        screens
            .iter()
            .filter(|other| other.id != screen.id)
            .filter_map(|other| state.screens.document(&other.id))
            .collect::<Vec<_>>()
    };
    documents.into_iter().find_map(|(url, digest)| {
        let page = Url::parse(&url).ok()?;
        if page.origin() != inner.common.origin.origin() {
            return None;
        }
        let text = inner.texts.document(&digest)?;
        first(&page, &text, |path| {
            let route = normalize_route_path(path);
            !shared.is_some_and(|base| base.split('/').count() == route.split('/').count())
                && screen_matches_route(screen, &route)
                && !screens
                    .iter()
                    .any(|other| other.route.is_some() && screen_matches_route(other, &route))
        })
        .map(|address| Linked {
            address,
            from: page.path().to_owned(),
        })
    })
}

fn first(page: &Url, text: &str, accept: impl Fn(&str) -> bool) -> Option<String> {
    let doc = parse(text);
    let mut links = Vec::new();
    let mut base = None;
    for node in &doc.nodes {
        let HtmlNodeKind::Element {
            tag,
            start_tag_start,
            ..
        } = &node.kind
        else {
            continue;
        };
        let Some(Some(href)) = node.attr("href") else {
            continue;
        };
        match tag.as_str() {
            "base" if base.is_none() => base = Some(page.join(href).ok()?),
            "a" | "area" => links.push((*start_tag_start, href)),
            _ => {}
        }
    }
    links.sort_by_key(|(start, _)| *start);
    let base = base.as_ref().unwrap_or(page);
    links.into_iter().find_map(|(_, href)| {
        let href = href.trim();
        if href.is_empty() || href.starts_with(['#', '?']) {
            return None;
        }
        let url = base.join(href).ok()?;
        let path = url.path();
        (url.origin() == page.origin()
            && url.username().is_empty()
            && url.password().is_none()
            && !path.starts_with("//")
            && accept(path))
        .then(|| path.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_first_matching_link_is_resolved_against_the_base_and_reviewed_as_a_path() {
        let page = Url::parse("http://localhost:1234/").expect("url");
        let html = r#"<base href="/posts/"><a href="//other/posts/1"></a>
            <a href="http://user@localhost:1234/posts/2"></a><a href="z?q=x#more"></a><a href="a"></a>"#;
        assert_eq!(
            first(&page, html, |path| path.starts_with("/posts/")).as_deref(),
            Some("/posts/z")
        );
    }
}
