//! File membership is explicit evidence only for a local document. Do not follow
//! links while selecting documents or infer a common stylesheet from a first file.
use super::{
    declared,
    dom::{Dom, DomNode, parse_html_in_site},
    paths::route_for_file,
    scripts::script_type,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Component, Path},
};

/// Which directories contribute documents. Linked assets remain project-relative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryScope {
    Recursive,
    Direct,
}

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

/// Why a file of the folder is not a page of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum LeftOut {
    Fragment,
    Untitled,
    Redirect,
    Empty,
    TooLarge,
}

impl LeftOut {
    fn reason(self) -> String {
        match self {
            Self::Fragment => "it has neither a doctype nor an html tag".into(),
            Self::Untitled => "it has no title".into(),
            Self::Redirect => "it leads to another page at once".into(),
            Self::Empty => "it has neither content nor a script".into(),
            Self::TooLarge => format!(
                "it is over the limit of {} bytes for one file",
                declared::DOCUMENT_LIMIT
            ),
        }
    }
}

/// The pages of a folder, and the files that are none.
pub(super) struct Selection {
    pub(super) documents: BTreeMap<String, Dom>,
    pub(super) left_out: BTreeMap<LeftOut, Vec<String>>,
}

const NAMED_FILES: usize = 5;

/// One sentence for each reason. It names the first files.
pub(super) fn describe(left_out: &BTreeMap<LeftOut, Vec<String>>) -> Vec<String> {
    let sentences = left_out.iter().map(|(why, paths)| {
        let named = &paths[..paths.len().min(NAMED_FILES)];
        let more = match paths.len() - named.len() {
            0 => String::new(),
            count => format!(" and {count} more"),
        };
        let names = named.join(", ");
        format!("left out of the map: {names}{more} ({})", why.reason())
    });
    sentences.collect()
}

fn left_out(dom: &Dom) -> Option<LeftOut> {
    // The parser inserts missing html/body wrappers. Require a real document
    // in the source, so a fragment cannot promote itself via that recovery.
    let html = dom
        .nodes
        .iter()
        .find(|node| node.tag.as_deref() == Some("html"));
    let Some(html) = html else {
        return Some(LeftOut::Fragment);
    };
    let start = dom.src.get(html.location.start as usize..);
    let start = start.unwrap_or_default().as_bytes();
    let has_html_tag = start
        .get(..5)
        .is_some_and(|tag| tag.eq_ignore_ascii_case(b"<html"))
        && start
            .get(5)
            .is_some_and(|b| b.is_ascii_whitespace() || *b == b'>');
    if !has_html_tag && !dom.has_doctype {
        return Some(LeftOut::Fragment);
    }
    let child = |parent, tag| dom.nodes_at(parent).find(|n| n.tag.as_deref() == Some(tag));
    let is_text = |node: &DomNode| {
        node.text
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty())
    };
    let title = child(html, "head").and_then(|head| child(head, "title"));
    if !title.is_some_and(|title| dom.nodes_at(title).any(is_text)) {
        return Some(LeftOut::Untitled);
    }
    if dom.nodes.iter().any(|n| {
        n.tag.as_deref() == Some("meta")
            && n.attrs
                .get("http-equiv")
                .and_then(|v| v.as_str())
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("refresh"))
    }) {
        return Some(LeftOut::Redirect);
    }
    let has_content = child(html, "body").is_some_and(|body| {
        dom.nodes_at(body).any(|x| {
            x.tag
                .as_deref()
                .is_some_and(|t| !matches!(t, "script" | "style" | "template" | "link" | "meta"))
                || is_text(x)
        })
    });
    (!has_content && !has_script(dom, html)).then_some(LeftOut::Empty)
}

/// Whether the page has a script that a browser runs. It can write the whole page.
fn has_script(dom: &Dom, html: &DomNode) -> bool {
    let mut open = vec![html];
    while let Some(node) = open.pop() {
        match node.tag.as_deref() {
            Some("script") if script_type(&node.attrs) => {
                let code = node.raw_text_range.map(|(start, end)| &dom.src[start..end]);
                if node.attrs.contains_key("src") || code.is_some_and(|c| !c.trim().is_empty()) {
                    return true;
                }
            }
            // The content of these does not run.
            Some("template" | "noscript") => {}
            _ => open.extend(dom.nodes_at(node)),
        }
    }
    false
}

enum Document {
    Bytes(Vec<u8>),
    TooLarge(u64),
}

fn read_document(file: &fs::File, remaining: &mut u64) -> Result<Document, String> {
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    if size > declared::DOCUMENT_LIMIT {
        return Ok(Document::TooLarge(size));
    }
    // The file can grow after the size check. Read at most one byte beyond
    // the tighter limit and charge every byte we actually read.
    let mut bytes = Vec::new();
    file.take(declared::DOCUMENT_LIMIT.min(*remaining) + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let read = bytes.len() as u64;
    *remaining = remaining
        .checked_sub(read)
        .ok_or("static site document byte limit exceeded")?;
    if read > declared::DOCUMENT_LIMIT {
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        return Ok(Document::TooLarge(size.max(read)));
    }
    Ok(Document::Bytes(bytes))
}

pub(super) fn documents(
    root: &Path,
    directory: &Path,
    scope: DirectoryScope,
) -> Result<Selection, String> {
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
            if kind.is_dir() && scope == DirectoryScope::Recursive {
                folders.push(format!("{prefix}{name}/"));
            } else if kind.is_file() && (name.ends_with(".html") || name.ends_with(".htm")) {
                paths.insert(format!("{prefix}{name}"));
            }
        }
    }
    let mut docs = BTreeMap::new();
    let mut skipped = BTreeMap::<LeftOut, Vec<String>>::new();
    let mut routes = BTreeSet::new();
    for path in paths {
        let file = fs::File::open(root.join(&path)).map_err(|e| e.to_string())?;
        let bytes = match read_document(&file, &mut remaining)? {
            Document::Bytes(bytes) => bytes,
            Document::TooLarge(size) => {
                let named = format!("{path} with {size} bytes");
                skipped.entry(LeftOut::TooLarge).or_default().push(named);
                continue;
            }
        };
        let src = String::from_utf8(bytes).map_err(|_| format!("expected UTF-8 HTML in {path}"))?;
        let dom = parse_html_in_site(&path, &path, src)?;
        if let Some(reason) = left_out(&dom) {
            skipped.entry(reason).or_default().push(path);
            continue;
        }
        if !routes.insert(route_for_file(&path)) {
            return Err("ambiguous local HTML routes".into());
        }
        docs.insert(path, dom);
    }
    if docs.is_empty() {
        let mut reasons = vec!["no standalone HTML documents in the selected directory".to_owned()];
        reasons.extend(describe(&skipped));
        return Err(reasons.join("; "));
    }
    Ok(Selection {
        documents: docs,
        left_out: skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extraction::{extract_directory, extract_directory_with_scope};
    use crate::tests::page;
    use dui_core::source_model as m;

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
                .filter(|edge| matches!(edge.to, m::EdgeTarget::Screen { .. }))
                .count(),
            1
        );
        assert!(
            model
                .edges
                .iter()
                .any(|edge| matches!(&edge.to,m::EdgeTarget::Route{route} if route=="/other.html"))
        );
    }

    #[test]
    fn direct_selection_skips_subtrees_and_keeps_project_routes_and_sheets() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        page(root, "index.html", "", "Root");
        page(
            root,
            "pages/index.html",
            "<link rel=stylesheet href='../a.css'>",
            "<a href='nested/page.html'>nested</a>",
        );
        page(
            root,
            "pages/b.htm",
            "<link rel=stylesheet href='../b.css'>",
            "B",
        );
        fs::write(root.join("a.css"), "p { width: 20px }").expect("css");
        fs::write(root.join("b.css"), "p { width: 30px }").expect("css");
        page(root, "pages/nested/page.html", "", "Nested");
        page(root, "pages/.hidden.html", "", "hidden");
        page(
            root,
            "pages/moved.html",
            "<meta http-equiv=refresh content='0;url=b.htm'>",
            "Moved",
        );
        fs::write(
            root.join("pages/partial.html"),
            "<title>X</title><p>partial",
        )
        .expect("fragment");
        let select = || {
            extract_directory_with_scope(root, Path::new("pages"), DirectoryScope::Direct)
                .expect("direct")
                .model
        };
        let original = select();
        assert_eq!(original.screens.len(), 2);
        assert_eq!(
            original
                .screens
                .iter()
                .map(|s| s.location.file.as_str())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["pages/b.htm", "pages/index.html"])
        );
        assert!(original.edges.iter().any(|edge| matches!(&edge.to, m::EdgeTarget::Route{route} if route == "/pages/nested/page.html")));
        let styles = original
            .document_style
            .as_ref()
            .and_then(|s| s.page_styles.as_ref())
            .expect("separate styles");
        assert_eq!(styles.groups.len(), 2);
        assert_eq!(
            styles
                .sources
                .iter()
                .map(|s| s.file.as_str())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["a.css", "b.css"])
        );
        fs::write(
            root.join("pages/nested/oversize.html"),
            vec![b'x'; declared::DOCUMENT_LIMIT as usize + 1],
        )
        .expect("large");
        assert_eq!(select(), original);
        fs::rename(
            root.join("pages/nested/oversize.html"),
            root.join("pages/oversize.html"),
        )
        .expect("move");
        assert_eq!(select().screens, original.screens);
    }

    #[test]
    fn a_page_that_is_too_large_is_left_out_with_its_size_and_the_limit() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        let large = |name: &str| {
            let bytes = vec![b'x'; declared::DOCUMENT_LIMIT as usize + 1];
            fs::write(root.join(name), bytes).expect("a large file");
        };
        page(root, "index.html", "", "Home");
        large("stats.html");
        let reason = "left out of the map: stats.html with 1048577 bytes \
                      (it is over the limit of 1048576 bytes for one file)";
        for scope in [DirectoryScope::Direct, DirectoryScope::Recursive] {
            let map = extract_directory_with_scope(root, Path::new("."), scope).expect("a map");
            let screens = map.model.screens.iter();
            let files: Vec<_> = screens
                .map(|screen| screen.location.file.as_str())
                .collect();
            assert_eq!(files, ["index.html"]);
            let notes = map.model.diagnostics.iter();
            let mut notes = notes.filter(|note| note.code == "static-html-left-out");
            assert_eq!(notes.next().map(|note| note.message.as_str()), Some(reason));
            assert_eq!(notes.next(), None);
        }

        fs::remove_file(root.join("stats.html")).expect("removed");
        large("index.html");
        let nothing = extract_directory(root, Path::new(".")).expect_err("no page is left");
        assert!(
            nothing.contains("no standalone HTML documents"),
            "{nothing}"
        );
        assert!(
            nothing.contains(&reason.replace("stats", "index")),
            "{nothing}"
        );
    }

    #[test]
    fn oversized_reports_do_not_read_past_the_folder_budget() {
        use std::io::Seek;

        let mut file = tempfile::tempfile().expect("report");
        let size = declared::DOCUMENT_LIMIT + 1;
        file.set_len(size).expect("large report");
        let mut remaining = 0;
        assert!(matches!(
            read_document(&file, &mut remaining),
            Ok(Document::TooLarge(n)) if n == size
        ));
        assert_eq!(file.stream_position().expect("report offset"), 0);
        assert_eq!(remaining, 0);

        file.set_len(declared::DOCUMENT_LIMIT).expect("exact limit");
        remaining = 3;
        assert_eq!(
            read_document(&file, &mut remaining).err().as_deref(),
            Some("static site document byte limit exceeded")
        );
        assert!(file.stream_position().expect("page offset") <= 4);
    }

    #[test]
    fn skipped_reports_leave_the_full_budget_for_pages_in_both_scopes() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        let mut html = b"<!doctype html><title>Page</title><p>Body</p>".to_vec();
        html.resize(declared::DOCUMENT_LIMIT as usize, b' ');
        let count = declared::TOTAL_LIMIT / declared::DOCUMENT_LIMIT;
        for index in 0..count {
            fs::write(root.join(format!("page{index}.html")), &html).expect("page at limit");
        }
        for name in ["a.html", "z.htm"] {
            fs::File::create(root.join(name))
                .expect("report")
                .set_len(declared::DOCUMENT_LIMIT + 1)
                .expect("report size");
        }
        for scope in [DirectoryScope::Direct, DirectoryScope::Recursive] {
            let selected = documents(root, Path::new("."), scope).expect("exact total");
            assert_eq!(selected.documents.len() as u64, count);
            assert_eq!(selected.left_out[&LeftOut::TooLarge].len(), 2);
        }
        fs::write(root.join("extra.html"), b"x").expect("one extra byte");
        for scope in [DirectoryScope::Direct, DirectoryScope::Recursive] {
            assert_eq!(
                documents(root, Path::new("."), scope).err().as_deref(),
                Some("static site document byte limit exceeded")
            );
        }
    }

    #[test]
    fn direct_selection_enforces_the_total_limit_and_does_not_fall_back() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        page(root, "nested/only.html", "", "Nested");
        let direct = || extract_directory_with_scope(root, Path::new("."), DirectoryScope::Direct);
        assert!(direct().expect_err("empty level").contains("no standalone"));
        page(root, "ok.html", "", "Root");
        let bytes = vec![b' '; declared::DOCUMENT_LIMIT as usize];
        for i in 0..declared::TOTAL_LIMIT / declared::DOCUMENT_LIMIT {
            fs::write(root.join(format!("z{i}.html")), &bytes).expect("large total");
        }
        assert!(
            direct()
                .expect_err("no partial map")
                .contains("static site document byte limit exceeded")
        );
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
        assert!(
            extract_directory_with_scope(root, Path::new("pages/link"), DirectoryScope::Direct)
                .is_err()
        );
        assert_eq!(
            extract_directory_with_scope(root, Path::new("pages"), DirectoryScope::Direct)
                .expect("direct")
                .model
                .screens
                .len(),
            1
        );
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
