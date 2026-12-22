//! Supplemental directory indexes and local sitemap documents for a self-identifying site.
//! An index is evidence for a document, never a navigation edge.
use super::{
    dom::{Dom, DomNode, parse_html_in_site},
    paths::route_for_file,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};
use url::{Origin, Url};

pub(super) const ENTRY_LIMIT: usize = 16_384;
pub(super) const DOCUMENT_LIMIT: u64 = 1024 * 1024;
pub(super) const TOTAL_LIMIT: u64 = 16 * DOCUMENT_LIMIT;

fn child<'a>(dom: &'a Dom, parent: &'a DomNode, tag: &str) -> Option<&'a DomNode> {
    dom.nodes_at(parent)
        .find(|node| node.tag.as_deref() == Some(tag))
}

impl Dom {
    pub(super) fn nodes_at<'a>(&'a self, node: &'a DomNode) -> impl Iterator<Item = &'a DomNode> {
        node.children.iter().map(|&i| &self.nodes[i])
    }
}

// Require every identity declaration in the actual document head to agree.
// No inferred host, relative URLs, redirects, alternate pages or URL parameters.
fn self_origin(dom: &Dom) -> Option<Origin> {
    let html = child(dom, dom.nodes.first()?, "html")?;
    let head = child(dom, html, "head")?;
    let route = route_for_file(&dom.site_path);
    let mut origin = None;
    for node in dom.nodes_at(head) {
        let attr = |key: &str| node.attrs.get(key).and_then(Value::as_str);
        let raw = match node.tag.as_deref() {
            Some("meta") if attr("property").is_some_and(|v| v.eq_ignore_ascii_case("og:url")) => {
                attr("content")?
            }
            Some("link")
                if attr("rel").is_some_and(|v| {
                    v.split_ascii_whitespace()
                        .any(|name| name.eq_ignore_ascii_case("canonical"))
                }) =>
            {
                attr("href")?
            }
            _ => continue,
        };
        let url = identity_url(raw)?;
        if !(url.path() == route || (route != "/" && route.strip_suffix('/') == Some(url.path())))
            || origin.as_ref().is_some_and(|o| *o != url.origin())
        {
            return None;
        }
        origin = Some(url.origin());
    }
    origin
}

fn identity_url(raw: &str) -> Option<Url> {
    let (scheme, authority) = raw.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    if authority.starts_with('/') || authority.split('/').next()?.contains('@') {
        return None;
    }
    let url = Url::parse(raw).ok()?;
    if url.query().is_some()
        || url.fragment().is_some()
        || raw.contains(['\\', '%'])
        || raw
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
        || raw.split('/').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    Some(url)
}

fn eligible(name: &str) -> bool {
    !name.starts_with('.')
        && !matches!(
            name,
            "node_modules" | "vendor" | "target" | "bower_components"
        )
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

const SITEMAP_NS: &str = "http://www.sitemaps.org/schemas/sitemap/0.9";

// A sitemap lists public URLs, not arbitrary local paths. Only a root URL
// independently identified by the entry document can anchor this list.
fn sitemap_paths(root: &Path, origin: &Origin) -> Option<BTreeMap<String, String>> {
    let file = root.join("sitemap.xml");
    if !file.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(file)
        .ok()?
        .take(DOCUMENT_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > DOCUMENT_LIMIT {
        return None;
    }
    let xml = std::str::from_utf8(&bytes).ok()?;
    let tree = roxmltree::Document::parse_with_options(
        xml,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 65_536,
        },
    )
    .ok()?;
    let set = tree.root_element();
    if !set.has_tag_name((SITEMAP_NS, "urlset")) {
        return None;
    }
    let mut listed_root = false;
    let mut candidates = BTreeMap::new();
    let mut rejected = BTreeSet::new();
    for row in set
        .children()
        .filter(|n| n.has_tag_name((SITEMAP_NS, "url")))
    {
        let mut locations = row
            .children()
            .filter(|n| n.has_tag_name((SITEMAP_NS, "loc")));
        let loc = locations.next()?;
        if locations.next().is_some()
            || loc.children().count() != 1
            || !loc.first_child()?.is_text()
        {
            return None;
        }
        let raw = loc.text()?.trim();
        let url = identity_url(raw)?;
        if url.origin() != *origin {
            return None;
        }
        if url.path() == "/" {
            listed_root = true;
            continue;
        }
        let path = url.path().strip_prefix('/')?;
        let clean = path.strip_suffix('/').unwrap_or(path);
        if !clean.split('/').all(|s| !s.is_empty() && eligible(s)) {
            continue;
        }
        let name = if path.ends_with('/') {
            format!("{path}index.html")
        } else if path.ends_with(".html") {
            path.to_owned()
        } else {
            format!("{path}.html")
        };
        if let Some(previous) = candidates.insert(name.clone(), url.path().to_owned())
            && previous != url.path()
        {
            rejected.insert(name);
        }
    }
    candidates.retain(|path, _| !rejected.contains(path));
    listed_root.then_some(candidates)
}

fn sitemap_document(dom: &Dom, origin: &Origin, listed: &str) -> bool {
    let Some(head) = dom
        .nodes
        .first()
        .and_then(|r| child(dom, r, "html"))
        .and_then(|h| child(dom, h, "head"))
    else {
        return false;
    };
    for node in dom.nodes_at(head) {
        let attr = |key: &str| node.attrs.get(key).and_then(Value::as_str);
        let (value, sharing) = match node.tag.as_deref() {
            Some("meta")
                if attr("http-equiv").is_some_and(|v| v.trim().eq_ignore_ascii_case("refresh")) =>
            {
                return false;
            }
            Some("link")
                if attr("rel").is_some_and(|v| {
                    v.split_ascii_whitespace()
                        .any(|k| k.eq_ignore_ascii_case("canonical"))
                }) =>
            {
                (attr("href"), false)
            }
            Some("meta") if attr("property").is_some_and(|v| v.eq_ignore_ascii_case("og:url")) => {
                (attr("content"), true)
            }
            _ => continue,
        };
        let Some(url) = value.and_then(identity_url) else {
            return false;
        };
        // A site-wide sharing URL provides no page identity. Require a
        // local file and sitemap record independently of that metadata.
        if url.origin() != *origin || !(url.path() == listed || (sharing && url.path() == "/")) {
            return false;
        }
    }
    true
}

#[derive(Default)]
pub(super) struct Additional {
    pub documents: BTreeMap<String, Dom>,
    pub from_sitemap: usize,
}

pub(super) fn additional(
    root: &Path,
    entry: &Dom,
    known: &BTreeSet<String>,
) -> Result<Additional, &'static str> {
    let Some(origin) = self_origin(entry) else {
        return Ok(Additional::default());
    };
    discover(root, origin, known, ENTRY_LIMIT, TOTAL_LIMIT)
}

fn discover(
    root: &Path,
    origin: Origin,
    known: &BTreeSet<String>,
    mut entries: usize,
    mut remaining: u64,
) -> Result<Additional, &'static str> {
    let listed = sitemap_paths(root, &origin).unwrap_or_default();
    let mut folders = vec![String::new()];
    let mut extra = Additional::default();
    while let Some(prefix) = folders.pop() {
        let Ok(children) = fs::read_dir(root.join(&prefix)) else {
            continue;
        };
        for item in children {
            entries = entries
                .checked_sub(1)
                .ok_or("static site directory entry limit exceeded")?;
            let Ok(item) = item else { continue };
            let Ok(kind) = item.file_type() else { continue };
            let Ok(name) = item.file_name().into_string() else {
                continue;
            };
            if !eligible(&name) {
                continue;
            }
            let path = format!("{prefix}{name}");
            if kind.is_dir() {
                folders.push(format!("{path}/"));
                continue;
            }
            if !kind.is_file()
                || (name != "index.html" && !listed.contains_key(&path))
                || known.contains(&path)
            {
                continue;
            }
            let Ok(file) = fs::File::open(item.path()) else {
                continue;
            };
            let mut bytes = Vec::new();
            if file
                .take(DOCUMENT_LIMIT + 1)
                .read_to_end(&mut bytes)
                .is_err()
            {
                continue;
            }
            remaining = remaining
                .checked_sub(bytes.len() as u64)
                .ok_or("static site document byte limit exceeded")?;
            if bytes.len() as u64 > DOCUMENT_LIMIT {
                continue;
            }
            let Ok(src) = String::from_utf8(bytes) else {
                continue;
            };
            let Ok(dom) = parse_html_in_site(&path, &path, src) else {
                continue;
            };
            if name == "index.html" && self_origin(&dom).as_ref() == Some(&origin) {
                extra.documents.insert(path, dom);
            } else if listed
                .get(&path)
                .is_some_and(|location| {
                // Only inspect siblings of a file reached by the bounded walk.
                // A bare file, directory or link would make a clean URL ambiguous.
                if !location.ends_with('/') && !location.ends_with(".html")
                    && !matches!(item.path().with_extension("").symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
                {
                    return false;
                }
                sitemap_document(&dom, &origin, location)
            })
            {
                extra.from_sitemap += 1;
                extra.documents.insert(path, dom);
            }
        }
    }
    Ok(extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extraction::{extract, extract_with_assets_in_root_entries};

    fn page(root: &Path, path: &str, head: &str, body: &str) {
        let dir = root.join(path);
        fs::create_dir_all(&dir).expect("directory");
        fs::write(
            dir.join("index.html"),
            format!("<!doctype html><html><head>{head}</head><body>{body}</body></html>"),
        )
        .expect("page");
    }
    fn og(path: &str) -> String {
        format!(r#"<meta property="og:url" content="https://example.org/{path}">"#)
    }

    #[test]
    fn self_identifying_pages_follow_the_existing_crawl_without_fabricating_edges() {
        let d = tempfile::tempdir().expect("site");
        let root = d.path();
        page(root, "", &og(""), "<a href='/z/'>Last</a>");
        page(root, "z", "", "Linked");
        page(root, "a", &og("a"), "Unlinked");
        page(
            root,
            "ko/b",
            r#"<link rel="canonical" href="https://example.org/ko/b/">"#,
            "Unlinked",
        );
        let model = extract(root, Path::new("index.html")).expect("model");
        let routes: Vec<_> = model
            .screens
            .iter()
            .filter_map(|s| s.route.as_deref())
            .collect();
        assert_eq!(routes, ["/", "/a/", "/ko/b/", "/z/"]);
        let explicit = extract_with_assets_in_root_entries(root, Path::new("."), &["index.html"])
            .expect("framework");
        assert_eq!(explicit.model.screens.len(), 2);
        assert_eq!(model.edges, explicit.model.edges);
        page(root, "", "", "<a href='/z/'>Last</a>");
        assert_eq!(
            extract(root, Path::new("index.html"))
                .expect("unidentified")
                .screens
                .len(),
            2
        );
    }

    #[test]
    fn excludes_conflicts_non_head_elements_and_unsafe_locations() {
        let d = tempfile::tempdir().expect("site");
        let root = d.path();
        page(root, "", &og(""), "");
        for name in [".private", "node_modules/dep", "vendor/docs", "target/doc"] {
            page(root, name, &og(name), "Ignore");
        }
        page(root, "bad", &og("elsewhere"), "");
        page(
            root,
            "large",
            &og("large"),
            &".".repeat(DOCUMENT_LIMIT as usize),
        );
        page(
            root,
            "two",
            &(og("two") + "<link rel='canonical' href='https://elsewhere.org/two'>"),
            "",
        );
        page(root, "body", "", &og("body"));
        page(
            root,
            "template",
            &format!("<template>{}</template>", og("template")),
            "",
        );
        page(root, "conflict", &(og("conflict") + &og("wrong")), "");
        for (i, value) in [
            "http://example.org/0",
            "https://other.org/1",
            "https://example.org/2?q=1",
            "https://example.org/3#part",
            "https://example.org/path/../4",
            "/5",
            "https://user@example.org/6",
            "https://example.org:9000/7",
            "https://example.org/%38",
            "https:example.org/9",
        ]
        .iter()
        .enumerate()
        {
            page(
                root,
                &i.to_string(),
                &format!("<link rel='canonical' href='{value}'>"),
                "",
            );
        }
        #[cfg(unix)]
        {
            let outside = tempfile::tempdir().expect("external");
            page(outside.path(), "", &og("symlink"), "");
            std::os::unix::fs::symlink(outside.path(), root.join("symlink")).expect("link");
            let other = tempfile::tempdir().expect("external file");
            page(other.path(), "", &og("file"), "");
            fs::create_dir(root.join("file")).expect("folder");
            std::os::unix::fs::symlink(
                other.path().join("index.html"),
                root.join("file/index.html"),
            )
            .expect("link");
            assert_eq!(
                extract(root, Path::new("index.html"))
                    .expect("site")
                    .screens
                    .len(),
                1
            );
        }
        let model = extract(root, Path::new("index.html")).expect("site");
        assert_eq!(model.screens.len(), 1, "{:?}", model.screens);
    }

    fn sitemap(root: &Path, urls: &[&str]) {
        let body = urls
            .iter()
            .map(|path| format!("<url><loc>https://example.org{path}</loc></url>"))
            .collect::<String>();
        fs::write(
            root.join("sitemap.xml"),
            format!(r#"<urlset xmlns="{SITEMAP_NS}">{body}</urlset>"#),
        )
        .expect("sitemap");
    }

    #[test]
    fn supplemental_documents_keep_distinct_recovery_diagnostics() {
        let d = tempfile::tempdir().expect("site");
        let root = d.path();
        page(root, "", &og(""), "Home");
        for (name, content) in [
            ("about", "<main data-a data-a>About</main>"),
            ("other", "<main data-a=1 data-a=2>Other</main>"),
        ] {
            fs::write(
                root.join(format!("{name}.html")),
                format!("<html><head>{}</head><body>{content}</body></html>", og("")),
            )
            .expect("document");
        }
        sitemap(root, &["/", "/about", "/other"]);
        let model = extract(root, Path::new("index.html")).expect("site");
        let recovered: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|d| d.code == "html-parse-recovered")
            .map(|d| d.message.as_str())
            .collect();
        assert_eq!(recovered.len(), 2);
        assert!(recovered[0].starts_with("about.html: repeated identical"));
        assert!(recovered[1].starts_with("other.html: HTML parse errors"));
    }

    #[test]
    fn sitemap_supplements_local_files_without_claiming_url_aliases_or_edges() {
        let d = tempfile::tempdir().expect("site");
        let root = d.path();
        page(root, "", &og(""), "<a href='known.html'>known</a>");
        page(root, "ko", &og(""), "Home");
        for f in ["known", "about", "other", "ko/about", "unlisted"] {
            fs::write(
                root.join(format!("{f}.html")),
                format!("<html><head>{}</head><body>{f}</body></html>", og("")),
            )
            .expect("document");
        }
        sitemap(
            root,
            &[
                "/",
                "/known",
                "/about",
                "/about",
                "/other.html",
                "/ko/",
                "/ko/about",
            ],
        );
        let m = extract(root, Path::new("index.html")).expect("model");
        assert_eq!(
            m.screens
                .iter()
                .filter_map(|s| s.route.as_deref())
                .collect::<Vec<_>>(),
            [
                "/",
                "/about.html",
                "/known.html",
                "/ko/",
                "/ko/about.html",
                "/other.html"
            ]
        );
        assert_eq!(m.edges.len(), 1);
        assert!(
            m.diagnostics
                .iter()
                .any(|d| d.code == "static-sitemap-documents" && d.message.starts_with("4 "))
        );
        let explicit = extract_with_assets_in_root_entries(root, Path::new("."), &["index.html"])
            .expect("explicit");
        assert_eq!(explicit.model.screens.len(), 2);
    }

    #[test]
    fn sitemap_rejects_unbound_or_malformed_indexes_and_conflicting_owners() {
        let d = tempfile::tempdir().expect("site");
        let root = d.path();
        page(root, "", &og(""), "");
        fs::write(root.join("extra.html"), "<h1>Hello</h1>").expect("page");
        let count = || {
            extract(root, Path::new("index.html"))
                .expect("model")
                .screens
                .len()
        };
        for bad in [
            "<url><loc>https://other.test/a</loc></url>",
            "<url><loc>https://example.org/../a</loc></url>",
            "<url><loc>https://example.org/%2Fa</loc></url>",
            "<url><loc>https://example.org/x?y</loc></url>",
            "<url><loc>https://u@example.org/x</loc></url>",
            "<url><loc>https://example.org/a</loc><loc>https://example.org/b</loc></url>",
            "<url><loc><a>https://example.org/b</a></loc></url>",
        ] {
            let xml = format!(
                r#"<urlset xmlns="{SITEMAP_NS}"><url><loc>https://example.org/</loc></url><url><loc>https://example.org/extra</loc></url>{bad}</urlset>"#
            );
            fs::write(root.join("sitemap.xml"), xml).expect("map");
            assert_eq!(count(), 1, "{bad}");
        }
        sitemap(root, &["/extra"]);
        assert_eq!(count(), 1);
        sitemap(root, &["/", "/extra", "/extra.html"]);
        assert_eq!(count(), 1);
        sitemap(root, &["/", "/extra"]);
        let valid = fs::read_to_string(root.join("sitemap.xml")).expect("read");
        for xml in [
            format!("<!DOCTYPE urlset [<!ENTITY x 'no'>]>{valid}"),
            format!("{valid}{}", " ".repeat(DOCUMENT_LIMIT as usize)),
            valid.replace(SITEMAP_NS, "urn:not-a-sitemap"),
            valid.replace("urlset", "sitemapindex"),
        ] {
            fs::write(root.join("sitemap.xml"), xml).expect("map");
            assert_eq!(count(), 1);
        }
        sitemap(root, &["/", "/extra"]);
        for conflicting in [
            og("another"),
            "<meta http-equiv='refresh' content='0;url=/'>".into(),
            "<link rel='canonical' href='https://example.org/'>".into(),
        ] {
            fs::write(
                root.join("extra.html"),
                format!("<head>{conflicting}</head><h1>Hello</h1>"),
            )
            .expect("head");
            assert_eq!(count(), 1);
        }
        fs::write(root.join("extra.html"), "<h1>Hello</h1>").expect("html");
        page(root, "extra", "", "other");
        assert_eq!(count(), 1);
        fs::remove_dir_all(root.join("extra")).expect("fixture");
        assert_eq!(count(), 2);
        page(root, "", "", "");
        assert_eq!(count(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn sitemap_does_not_follow_links_or_include_private_directories() {
        use std::os::unix::fs::symlink;
        let d = tempfile::tempdir().expect("site");
        let root = d.path();
        page(root, "", &og(""), "");
        for folder in ["node_modules", ".hidden", "vendor"] {
            page(root, folder, "", "hidden");
        }
        fs::write(root.join("ordinary.html"), "<h1>Page</h1>").expect("html");
        symlink(root.join("ordinary.html"), root.join("linked.html")).expect("link");
        sitemap(
            root,
            &["/", "/linked", "/node_modules/", "/.hidden/", "/vendor/"],
        );
        assert_eq!(
            extract(root, Path::new("index.html"))
                .expect("model")
                .screens
                .len(),
            1
        );
        sitemap(root, &["/", "/ordinary"]);
        fs::rename(root.join("sitemap.xml"), root.join("untrusted")).expect("fixture");
        symlink(root.join("untrusted"), root.join("sitemap.xml")).expect("link");
        assert_eq!(
            extract(root, Path::new("index.html"))
                .expect("model")
                .screens
                .len(),
            1
        );
    }

    #[test]
    fn overflow_discards_all_supplemental_documents() {
        let d = tempfile::tempdir().expect("site");
        page(d.path(), "a", &og("a"), "");
        page(d.path(), "b", &og("b"), "");
        let origin = Url::parse("https://example.org/").expect("url").origin();
        let known = BTreeSet::new();
        let size = fs::metadata(d.path().join("a/index.html"))
            .expect("size")
            .len();
        assert_eq!(
            discover(d.path(), origin.clone(), &known, 4, 2 * size)
                .expect("exact")
                .documents
                .len(),
            2
        );
        assert!(discover(d.path(), origin.clone(), &known, 3, 2 * size).is_err());
        assert!(discover(d.path(), origin, &known, 4, 2 * size - 1).is_err());
    }
}
