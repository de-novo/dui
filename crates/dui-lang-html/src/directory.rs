//! File membership is explicit evidence only for a local document. Do not follow
//! links while selecting documents or infer a common stylesheet from a first file.
use super::{Dom, declared, parse_html_in_site, route_for_file};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Component, Path},
};

fn allowed(name: &str) -> bool {
    !name.starts_with('.')
        && !["node_modules", "vendor", "target", "bower_components"]
            .iter()
            .any(|excluded| name.eq_ignore_ascii_case(excluded))
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "-_.".contains(c))
}

fn select_folder(root: &Path, directory: &Path) -> Result<String, String> {
    let mut prefix = String::new();
    for component in directory.components() {
        match component {
            Component::CurDir => continue,
            Component::Normal(raw) if raw.to_str().is_some_and(allowed) => {
                prefix.push_str(raw.to_str().ok_or("invalid directory name")?);
                prefix.push('/');
                let metadata = root
                    .join(prefix.trim_end_matches('/'))
                    .symlink_metadata()
                    .map_err(|e| e.to_string())?;
                if !metadata.is_dir() {
                    return Err("expected a project directory without symlinks".into());
                }
            }
            _ => return Err("expected a safe project-relative HTML directory".into()),
        }
    }
    if directory.as_os_str().is_empty() {
        return Err("expected an HTML directory".into());
    }
    Ok(prefix)
}

fn standalone(dom: &Dom) -> bool {
    // The parser inserts missing html/body wrappers. Require a real document
    // root in the source, so a fragment cannot promote itself via that recovery.
    let Some(html) = dom
        .nodes
        .iter()
        .find(|node| node.tag.as_deref() == Some("html"))
    else {
        return false;
    };
    let Some(start) = dom.src.get(html.location.start as usize..) else {
        return false;
    };
    if !start
        .get(..5)
        .is_some_and(|s| s.eq_ignore_ascii_case("<html"))
        || !start
            .as_bytes()
            .get(5)
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>')
    {
        return false;
    }
    let Some(head) = dom
        .nodes_at(html)
        .find(|n| n.tag.as_deref() == Some("head"))
    else {
        return false;
    };
    let Some(title) = dom
        .nodes_at(head)
        .find(|n| n.tag.as_deref() == Some("title"))
    else {
        return false;
    };
    if !dom
        .nodes_at(title)
        .any(|n| n.text.as_deref().is_some_and(|s| !s.trim().is_empty()))
    {
        return false;
    }
    if dom.nodes.iter().any(|n| {
        n.tag.as_deref() == Some("meta")
            && n.attrs
                .get("http-equiv")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("refresh"))
    }) {
        return false;
    }
    dom.nodes_at(html).any(|n| {
        n.tag.as_deref() == Some("body")
            && dom.nodes_at(n).any(|x| {
                x.tag.as_deref().is_some_and(|t| {
                    !matches!(t, "script" | "style" | "template" | "link" | "meta")
                }) || x.text.as_deref().is_some_and(|s| !s.trim().is_empty())
            })
    })
}

pub(super) fn documents(root: &Path, directory: &Path) -> Result<BTreeMap<String, Dom>, String> {
    let mut folders = vec![select_folder(root, directory)?];
    let mut remaining = declared::TOTAL_LIMIT;
    let mut entries = declared::ENTRY_LIMIT;
    let mut paths = BTreeSet::new();
    while let Some(prefix) = folders.pop() {
        for item in fs::read_dir(root.join(&prefix)).map_err(|e| e.to_string())? {
            entries = entries
                .checked_sub(1)
                .ok_or("static site directory entry limit exceeded")?;
            let item = item.map_err(|e| e.to_string())?;
            let kind = item.file_type().map_err(|e| e.to_string())?;
            let Ok(name) = item.file_name().into_string() else {
                continue;
            };
            if !allowed(&name) {
                continue;
            }
            if kind.is_dir() {
                folders.push(format!("{prefix}{name}/"));
            } else if kind.is_file() && (name.ends_with(".html") || name.ends_with(".htm")) {
                paths.insert(format!("{prefix}{name}"));
            }
        }
    }
    let mut docs = BTreeMap::new();
    let mut routes = BTreeSet::new();
    for path in paths {
        let mut bytes = Vec::new();
        fs::File::open(root.join(&path))
            .map_err(|e| e.to_string())?
            .take(declared::DOCUMENT_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > declared::DOCUMENT_LIMIT {
            return Err(format!("HTML document byte limit exceeded for {path}"));
        }
        remaining = remaining
            .checked_sub(bytes.len() as u64)
            .ok_or("static site document byte limit exceeded")?;
        let src = String::from_utf8(bytes).map_err(|_| format!("expected UTF-8 HTML in {path}"))?;
        let dom = parse_html_in_site(&path, &path, src)?;
        if !standalone(&dom) {
            continue;
        }
        if !routes.insert(route_for_file(&path)) {
            return Err("ambiguous local HTML routes".into());
        }
        docs.insert(path, dom);
    }
    if docs.is_empty() {
        return Err("no standalone HTML documents in the selected directory".into());
    }
    Ok(docs)
}

// The model has one shared table. Comparing only the union of linked sheets
// would let a rule from an unrelated local page style another page.
pub(super) fn same_sheet_sequence(docs: &BTreeMap<String, Dom>) -> bool {
    fn sheets(dom: &Dom) -> Vec<(String, &BTreeMap<String, serde_json::Value>)> {
        dom.nodes
            .iter()
            .filter_map(|node| {
                let owner =
                    match node.tag.as_deref() {
                        Some("style") => dom.path.clone(),
                        Some("link")
                            if node.attrs.get("rel").and_then(|v| v.as_str()).is_some_and(
                                |v| {
                                    v.split_ascii_whitespace()
                                        .any(|s| s.eq_ignore_ascii_case("stylesheet"))
                                },
                            ) =>
                        {
                            let href = node.attrs.get("href")?.as_str()?;
                            super::normalize_relative(&dom.site_path, href)
                                .unwrap_or_else(|| href.to_owned())
                        }
                        _ => return None,
                    };
                Some((owner, &node.attrs))
            })
            .collect()
    }
    let mut iter = docs.values();
    let Some(first) = iter.next() else {
        return true;
    };
    let baseline = sheets(first);
    iter.all(|dom| dom.document_mode == first.document_mode && sheets(dom) == baseline)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract_directory;

    fn page(root: &Path, path: &str, head: &str, body: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("directory");
        fs::write(file,format!("<!doctype html><html lang=en><head><title>Test</title>{head}</head><body>{body}</body></html>")).expect("page");
    }

    #[test]
    fn explicit_inventory_preserves_local_paths_without_following_links() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        page(root, "pages/한글/index.html", "", "<p>한글</p>");
        page(
            root,
            "pages/a.htm",
            "",
            "<a href='한글/'>Go</a><a href='../other.html'>Outside</a>",
        );
        page(root, "pages/unlinked.html", "", "<h1>Other</h1>");
        for path in [
            "other.html",
            "pages/.cache/private.html",
            "pages/vendor/lib.html",
            "pages/node_modules/app/index.html",
            "pages/a#b.html",
        ] {
            page(root, path, "", "<p>Ignore</p>");
        }
        page(
            root,
            "pages/old.html",
            "<meta http-equiv='Refresh' content='0;url=a.htm'>",
            "Redirect",
        );
        fs::write(
            root.join("pages/partial.html"),
            "<title>Fragment</title><main>Part</main>",
        )
        .expect("partial");
        let collect = || {
            extract_directory(root, Path::new("pages"))
                .expect("pages")
                .model
        };
        let model = collect();
        assert_eq!(model, collect());
        assert_eq!(
            model
                .screens
                .iter()
                .map(|s| s.location.file.as_str())
                .collect::<Vec<_>>(),
            [
                "pages/a.htm",
                "pages/unlinked.html",
                "pages/한글/index.html"
            ]
        );
        assert_eq!(model.screen_edges().len(), 2);
        assert_eq!(
            model
                .edges
                .iter()
                .filter(|edge| matches!(edge.to, crate::m::EdgeTarget::Screen { .. }))
                .count(),
            1
        );
        assert!(model.edges.iter().any(
            |edge| matches!(&edge.to,crate::m::EdgeTarget::Route{route} if route=="/other.html")
        ));
    }

    #[test]
    fn stylesheet_ownership_cannot_leak_between_pages() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        fs::write(root.join("shared.css"), "p { color: red; }").expect("css");
        let link = "<link rel=stylesheet href='../shared.css'>";
        page(root, "pages/a.html", link, "<p>A</p>");
        page(root, "pages/b.html", link, "<p>B</p>");
        let collect = || {
            extract_directory(root, Path::new("pages"))
                .expect("pages")
                .model
        };
        let common = collect();
        assert!(common.built_css_cascade.is_some());
        assert!(common.files.iter().any(|file| file.path == "shared.css"));
        for other in [
            "",
            "<style>p {color:blue}</style>",
            "<link rel=stylesheet media=print href='../shared.css'>",
        ] {
            page(root, "pages/b.html", other, "<p>B</p>");
            let model = collect();
            assert!(model.built_css_cascade.is_none());
            assert!(
                model
                    .diagnostics
                    .iter()
                    .any(|d| d.code == "html-directory-distinct-styles")
            );
        }
    }

    #[test]
    fn rejects_unbounded_or_invalid_selections_without_partial_maps() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        page(root, "a.html", "", "<p>A</p>");
        for path in ["", "..", "../sibling", "a.html", ".git", "vendor"] {
            assert!(extract_directory(root, Path::new(path)).is_err());
        }
        assert!(extract_directory(root, root).is_err());
        fs::write(
            root.join("b.html"),
            vec![b'x'; declared::DOCUMENT_LIMIT as usize + 1],
        )
        .expect("large");
        assert!(extract_directory(root, Path::new(".")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn does_not_enter_linked_directories_or_files() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        page(root, "pages/real.html", "", "<p>A</p>");
        page(root, "extra/more.html", "", "<p>B</p>");
        symlink("../extra", root.join("pages/link")).expect("directory link");
        symlink("../extra/more.html", root.join("pages/more.html")).expect("file link");
        assert!(extract_directory(root, Path::new("pages/link")).is_err());
        assert_eq!(
            extract_directory(root, Path::new("pages"))
                .expect("directory")
                .model
                .screens
                .len(),
            1
        );
    }
}
