//! Supplemental directory indexes for a self-identifying static site.
//! An index is evidence for a document, never a navigation edge.
use super::{Dom, DomNode, parse_html_in_site, route_for_file};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};
use url::{Origin, Url};

const ENTRY_LIMIT: usize = 16_384;
const DOCUMENT_LIMIT: u64 = 1024 * 1024;
const TOTAL_LIMIT: u64 = 16 * DOCUMENT_LIMIT;

fn child<'a>(dom: &'a Dom, parent: &'a DomNode, tag: &str) -> Option<&'a DomNode> {
    dom.nodes_at(parent)
        .find(|node| node.tag.as_deref() == Some(tag))
}

impl Dom {
    fn nodes_at<'a>(&'a self, node: &'a DomNode) -> impl Iterator<Item = &'a DomNode> {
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
            || !(url.path() == route
                || (route != "/" && route.strip_suffix('/') == Some(url.path())))
            || origin.as_ref().is_some_and(|o| *o != url.origin())
        {
            return None;
        }
        origin = Some(url.origin());
    }
    origin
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

pub(super) fn additional(
    root: &Path,
    entry: &Dom,
    known: &BTreeSet<String>,
) -> Result<BTreeMap<String, Dom>, &'static str> {
    let Some(origin) = self_origin(entry) else {
        return Ok(BTreeMap::new());
    };
    discover(root, origin, known, ENTRY_LIMIT, TOTAL_LIMIT)
}

fn discover(
    root: &Path,
    origin: Origin,
    known: &BTreeSet<String>,
    mut entries: usize,
    mut remaining: u64,
) -> Result<BTreeMap<String, Dom>, &'static str> {
    let mut folders = vec![String::new()];
    let mut documents = BTreeMap::new();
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
            if !kind.is_file() || name != "index.html" || known.contains(&path) {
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
            if self_origin(&dom).as_ref() == Some(&origin) {
                documents.insert(path, dom);
            }
        }
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{extract, extract_with_assets_in_root_entries};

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
                .len(),
            2
        );
        assert!(discover(d.path(), origin.clone(), &known, 3, 2 * size).is_err());
        assert!(discover(d.path(), origin, &known, 4, 2 * size - 1).is_err());
    }
}
