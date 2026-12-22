//! File membership is explicit evidence only for a local document. Do not follow
//! links while selecting documents or infer a common stylesheet from a first file.
use super::{
    declared,
    dom::{Dom, parse_html_in_site},
    paths::route_for_file,
};
use dui_core::source_model as m;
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

pub(super) fn documents(
    root: &Path,
    directory: &Path,
    scope: DirectoryScope,
) -> Result<BTreeMap<String, Dom>, String> {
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

fn sheets(dom: &Dom) -> Vec<(String, &BTreeMap<String, serde_json::Value>)> {
    dom.nodes
        .iter()
        .filter(|node| is_sheet(node))
        .map(|node| {
            let owner = if node.tag.as_deref() == Some("style") {
                dom.path.clone()
            } else {
                let href = node
                    .attrs
                    .get("href")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                super::paths::normalize_relative(&dom.site_path, href)
                    .unwrap_or_else(|| href.to_owned())
            };
            (owner, &node.attrs)
        })
        .collect()
}

pub(super) fn same_sheet_sequence(docs: &BTreeMap<String, Dom>) -> bool {
    if docs.values().any(|dom| {
        dom.nodes
            .iter()
            .any(|node| is_sheet(node) && uncertain_owner(node).is_some())
    }) {
        return false;
    }
    let mut iter = docs.values();
    let Some(first) = iter.next() else {
        return true;
    };
    let baseline = sheets(first);
    let mut seen = BTreeSet::new();
    baseline.iter().all(|(file, _)| seen.insert(file))
        && iter.all(|dom| dom.document_mode == first.document_mode && sheets(dom) == baseline)
}

fn inline_offset(src: &str, start: usize) -> Option<m::PageStyleOffset> {
    let prefix = src.get(..start)?;
    let byte = u32::try_from(start).ok()?;
    let line = u32::try_from(prefix.bytes().filter(|&b| b == b'\n').count() + 1).ok()?;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let column = u32::try_from(prefix[line_start..].chars().count() + 1).ok()?;
    Some(m::PageStyleOffset { byte, line, column })
}

fn budget_reason(needed: u64, group_remaining: usize, pool_remaining: usize) -> &'static str {
    if needed > group_remaining as u64 && needed <= pool_remaining as u64 {
        "ordered page stylesheet byte budget exceeded"
    } else {
        "page stylesheet byte budget exceeded"
    }
}

fn remote_stylesheets(dom: &Dom) -> Vec<String> {
    let mut out = BTreeSet::new();
    for node in &dom.nodes {
        if node.tag.as_deref() == Some("link")
            && is_sheet(node)
            && let Some(href) = node.attrs.get("href").and_then(|v| v.as_str())
            && (href.starts_with("//") || href.contains("://"))
        {
            out.insert(href.to_owned());
        }
    }
    out.into_iter().collect()
}

// Keep a single copy of each local file. Repeated links must still occur at
// their own positions in the document's cascade.
pub(super) fn page_styles(
    root: &Path,
    docs: &BTreeMap<String, Dom>,
    files: &mut BTreeMap<String, String>,
    fonts: &mut super::fonts::FontIntake,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> Result<m::PageStyles, String> {
    page_styles_with_limits(
        root,
        docs,
        files,
        fonts,
        diagnostics,
        m::PageStyles::MAX_BYTES,
        m::PageStyles::MAX_SHEETS,
    )
}

fn page_styles_with_limits(
    root: &Path,
    docs: &BTreeMap<String, Dom>,
    files: &mut BTreeMap<String, String>,
    fonts: &mut super::fonts::FontIntake,
    diagnostics: &mut Vec<m::Diagnostic>,
    max_bytes: usize,
    max_sheets: usize,
) -> Result<m::PageStyles, String> {
    use super::{
        media_assets::sha256,
        paths::{normalize_relative, safe_project_path},
    };
    use dui_core::served_content::{StylesheetResponseDecision, stylesheet_response_decision};
    let mut pages = m::PageStyles::default();
    let mut groups = BTreeMap::<String, usize>::new();
    let mut linked = BTreeMap::<String, usize>::new();
    let mut remaining = max_bytes;
    for (path, dom) in docs {
        let sequence = sheets(dom);
        let key = format!(
            "{:?}:{}",
            dom.document_mode,
            serde_json::to_string(&sequence).map_err(|err| err.to_string())?
        );
        if let Some(index) = groups.get(&key) {
            pages.groups[*index].documents.push(path.clone());
            continue;
        }
        groups.insert(key, pages.groups.len());
        let mut group = m::PageStyleGroup {
            documents: vec![path.clone()],
            ..Default::default()
        };
        let mut group_remaining = max_bytes;
        let mut position = 0u32;
        let mut conditional = false;
        let mut budget_exceeded = false;
        for node in &dom.nodes {
            let inline = node.tag.as_deref() == Some("style");
            if !is_sheet(node) {
                continue;
            }
            let at = position;
            position = position.saturating_add(1);
            let href = node.attrs.get("href").and_then(|v| v.as_str());
            if at as usize >= max_sheets {
                budget_exceeded = true;
                group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                    position: at,
                    href: href.map(str::to_owned),
                    reason: format!("page stylesheet count budget exceeded (limit {max_sheets})"),
                    when: vec![],
                });
                break;
            }
            if let Some(reason) = uncertain_owner(node) {
                conditional = true;
                group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                    position: at,
                    href: href.map(str::to_owned),
                    reason,
                    when: vec![],
                });
                continue;
            }
            let (file, css, offset) = if inline {
                let Some((start, end)) = node.raw_text_range.filter(|(start, end)| end > start)
                else {
                    continue;
                };
                let (Some(slice), Some(offset)) =
                    (dom.src.get(start..end), inline_offset(&dom.src, start))
                else {
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: None,
                        reason: "inline stylesheet source range is unavailable".into(),
                        when: vec![],
                    });
                    continue;
                };
                let budget = remaining.min(group_remaining);
                if slice.len() > budget {
                    budget_exceeded = true;
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: None,
                        reason: budget_reason(slice.len() as u64, group_remaining, remaining)
                            .into(),
                        when: vec![],
                    });
                    continue;
                }
                if dui_css::StylesheetFile::parse(path.clone(), slice.to_owned()).is_err() {
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: None,
                        reason: "inline stylesheet rules could not be extracted".into(),
                        when: vec![],
                    });
                    continue;
                }
                (path.clone(), slice.to_owned(), Some(offset))
            } else {
                let Some(href) = href else { continue };
                let Some(file) = normalize_relative(&dom.site_path, href) else {
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: Some(href.to_owned()),
                        reason: "external stylesheet rules are unavailable without fetching".into(),
                        when: vec![],
                    });
                    continue;
                };
                match stylesheet_response_decision(&file, href, Some(dom.document_mode)) {
                    StylesheetResponseDecision::Accepted { .. } => {}
                    StylesheetResponseDecision::Refused { .. } => continue,
                    StylesheetResponseDecision::Unknown { reason, .. } => {
                        group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                            position: at,
                            href: Some(href.to_owned()),
                            reason,
                            when: vec![],
                        });
                        continue;
                    }
                }
                if let Some(id) = linked.get(&file) {
                    let len = pages.sources[*id].css.len();
                    if len > group_remaining {
                        budget_exceeded = true;
                        group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                            position: at,
                            href: Some(href.to_owned()),
                            reason: "ordered page stylesheet byte budget exceeded".into(),
                            when: vec![],
                        });
                        continue;
                    }
                    group_remaining -= len;
                    group.order.push(*id);
                    continue;
                }
                let Some(full) = safe_project_path(root, &file) else {
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: Some(href.to_owned()),
                        reason: "stylesheet could not be read as UTF-8".into(),
                        when: vec![],
                    });
                    continue;
                };
                let budget = remaining.min(group_remaining);
                if let Ok(meta) = full.metadata()
                    && meta.len() > budget as u64
                {
                    budget_exceeded = true;
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: Some(href.to_owned()),
                        reason: budget_reason(meta.len(), group_remaining, remaining).into(),
                        when: vec![],
                    });
                    continue;
                }
                let Ok(reader) = fs::File::open(full) else {
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: Some(href.to_owned()),
                        reason: "stylesheet could not be read as UTF-8".into(),
                        when: vec![],
                    });
                    continue;
                };
                let mut bytes = Vec::new();
                reader
                    .take(budget as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|err| err.to_string())?;
                if bytes.len() > budget {
                    budget_exceeded = true;
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: Some(href.to_owned()),
                        reason: budget_reason(bytes.len() as u64, group_remaining, remaining)
                            .into(),
                        when: vec![],
                    });
                    continue;
                }
                let Ok(css) = String::from_utf8(bytes) else {
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: Some(href.to_owned()),
                        reason: "stylesheet could not be read as UTF-8".into(),
                        when: vec![],
                    });
                    continue;
                };
                if dui_css::StylesheetFile::parse(file.clone(), css.clone()).is_err() {
                    group.unknown_sheets.push(m::BuiltCssUnknownSheet {
                        position: at,
                        href: Some(href.to_owned()),
                        reason: "stylesheet rules could not be extracted".into(),
                        when: vec![],
                    });
                    continue;
                }
                let digest = sha256(css.as_bytes());
                if let Some(expected) = files.get(&file) {
                    if expected != &digest {
                        return Err(format!(
                            "{file}: compiled stylesheet changed during extraction"
                        ));
                    }
                } else {
                    files.insert(file.clone(), digest);
                }
                linked.insert(file.clone(), pages.sources.len());
                (file, css, None)
            };
            remaining -= css.len();
            group_remaining -= css.len();
            group.order.push(pages.sources.len());
            pages.sources.push(m::PageStyleSource { file, css, offset });
        }
        group.unknown_sheets.sort_by_key(|s| s.position);
        if !group.unknown_sheets.is_empty() {
            diagnostics.push(m::Diagnostic {
                code: "html-page-style-unverified".into(),
                message: format!(
                    "{path}: {} stylesheet owners have incomplete evidence",
                    group.unknown_sheets.len()
                ),
                location: None,
            });
        }
        if budget_exceeded {
            group.external_stylesheets = remote_stylesheets(dom);
        } else {
            let mut intake = super::fonts::intake(root, "", dom);
            diagnostics.append(&mut intake.diagnostics);
            fonts.files.extend(intake.files);
            fonts.imports.extend(intake.imports);
            fonts.remote_resources.extend(intake.remote_resources);
            group.external_stylesheets = intake.external_stylesheets;
            group.font_faces = intake.faces;
            group.font_palette_values = intake.palettes;
            if conditional {
                // A sheet whose owner cannot be proven may replace or remove any face of the
                // page, so none of them is applicable yet. Each stays a named fact.
                for face in &mut group.font_faces {
                    face.screen_evidence = Some(unproven_page(face.screen_evidence.take()));
                }
            }
        }
        pages.groups.push(group);
    }
    Ok(pages)
}

fn unproven_page(evidence: Option<m::FontFaceScreenEvidence>) -> m::FontFaceScreenEvidence {
    let reason = "another stylesheet owner of the page has incomplete evidence".to_owned();
    match evidence {
        Some(evidence) if evidence.status == m::FontFaceScreenApplicability::DoesNotApply => {
            evidence
        }
        Some(evidence) => m::FontFaceScreenEvidence {
            status: m::FontFaceScreenApplicability::Unknown,
            reason: Some(reason),
            ..evidence
        },
        None => m::FontFaceScreenEvidence {
            status: m::FontFaceScreenApplicability::Unknown,
            media: None,
            owner_has_event_handler: None,
            reason: Some(reason),
        },
    }
}

fn is_sheet(node: &super::dom::DomNode) -> bool {
    node.tag.as_deref() == Some("style")
        || node.tag.as_deref() == Some("link")
            && node
                .attrs
                .get("rel")
                .and_then(|v| v.as_str())
                .is_some_and(|s| {
                    s.split_ascii_whitespace()
                        .any(|v| v.eq_ignore_ascii_case("stylesheet"))
                })
}

fn uncertain_owner(node: &super::dom::DomNode) -> Option<String> {
    let attr = |name| {
        node.attrs
            .get(name)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
    };
    let media = attr("media");
    let kind = attr("type");
    (node.attrs.contains_key("disabled")
        || attr("rel")
            .split_ascii_whitespace()
            .any(|s| s.eq_ignore_ascii_case("alternate"))
        || !kind.is_empty() && !kind.eq_ignore_ascii_case("text/css")
        || !media.is_empty() && !media.eq_ignore_ascii_case("all")
        || node.attrs.keys().any(|name| name.starts_with("on")))
    .then(|| format!("stylesheet owner applicability is unproven (media={media}, type={kind})"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extraction::{extract_directory, extract_directory_with_scope};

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
        assert!(extract_directory(root, Path::new("pages")).is_err());
        assert_eq!(select(), original);
        fs::rename(
            root.join("pages/nested/oversize.html"),
            root.join("pages/oversize.html"),
        )
        .expect("move");
        assert!(
            extract_directory_with_scope(root, Path::new("pages"), DirectoryScope::Direct).is_err()
        );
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
    fn a_page_with_an_unproven_sheet_keeps_its_font_faces_as_unknown() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        let mut font = b"wOF2".to_vec();
        font.extend([7; 32]);
        fs::write(root.join("brand.woff2"), font).expect("font");
        let face = "<style>@font-face { font-family: Brand; src: url(../brand.woff2); }</style>";
        page(root, "pages/a.html", face, "<p>A</p>");
        let print = format!("{face}<link rel=stylesheet media=print href='../p.css'>");
        page(root, "pages/b.html", &print, "<p>B</p>");
        fs::write(root.join("p.css"), "p { color: red; }").expect("css");
        let model = extract_directory(root, Path::new("pages"))
            .expect("pages")
            .model;
        let groups = model
            .document_style
            .and_then(|style| style.page_styles)
            .expect("page styles")
            .groups;
        let status: Vec<_> = groups
            .iter()
            .map(|group| {
                assert_eq!(group.font_faces.len(), 1, "{group:#?}");
                group.font_faces[0]
                    .screen_evidence
                    .as_ref()
                    .map(|e| e.status)
            })
            .collect();
        assert_eq!(
            status,
            [
                Some(m::FontFaceScreenApplicability::Applies),
                Some(m::FontFaceScreenApplicability::Unknown)
            ]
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

    #[test]
    fn inline_page_styles_store_slices_with_offsets_instead_of_document_padding() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        fs::write(root.join("shared.css"), "body { margin: 0; }").expect("css");
        let padding = "x".repeat(4096);
        for index in 0..4 {
            let head = format!(
                "<link rel=stylesheet href='../shared.css'>\n<style>.a{index} {{ width: 10px; }}\n.b{index} {{ height: 20px; }}</style><style>.c{index} {{ width: 30px; }}</style>"
            );
            let body = format!("<p>{padding}</p><style>.d{index} {{ width: 40px; }}</style>");
            page(root, &format!("pages/p{index}.html"), &head, &body);
        }
        let model = extract_directory(root, Path::new("pages"))
            .expect("directory")
            .model;
        let styles = model
            .document_style
            .as_ref()
            .and_then(|s| s.page_styles.as_ref())
            .expect("page styles");
        assert_eq!(styles.groups.len(), 4);
        assert_eq!(
            styles
                .sources
                .iter()
                .filter(|s| s.file == "shared.css")
                .count(),
            1
        );
        let inline_sources: Vec<_> = styles
            .sources
            .iter()
            .filter(|s| s.file.ends_with(".html"))
            .collect();
        assert_eq!(inline_sources.len(), 12);
        let total_inline_bytes: usize = inline_sources.iter().map(|s| s.css.len()).sum();
        assert!(
            total_inline_bytes < 1024,
            "inline slices should not include HTML padding: {total_inline_bytes}"
        );
        for source in &inline_sources {
            let offset = source.offset.expect("inline offset");
            let html = fs::read_to_string(root.join(&source.file)).expect("html");
            let start = offset.byte as usize;
            let end = start + source.css.len();
            assert_eq!(&html[start..end], source.css);
            assert!(offset.line >= 1 && offset.column >= 1);
        }
        assert!(
            styles
                .sources
                .iter()
                .filter(|s| s.file == "shared.css")
                .all(|s| s.offset.is_none())
        );
    }

    #[test]
    fn over_budget_page_styles_degrade_to_unknown_sheets_without_failing_directory() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        fs::write(root.join("a.css"), "p { width: 10px; } /* 30B */  ").expect("a.css");
        fs::write(
            root.join("b.css"),
            "p { width: 20px; } /* exceeds remaining pool */",
        )
        .expect("b.css");
        fs::write(root.join("c.css"), "p{width:30px}").expect("c.css");
        fs::write(root.join("rep.css"), "p { width: 40px; } /* 30B */  ").expect("rep.css");

        page(
            root,
            "pages/a.html",
            "<link rel=stylesheet href='../a.css'>",
            "<p>A</p>",
        );
        page(
            root,
            "pages/b.html",
            "<link rel=stylesheet href='../b.css'><link rel=stylesheet href='https://cdn.example/f.css'>",
            "<p>B</p>",
        );
        page(
            root,
            "pages/c.html",
            "<link rel=stylesheet href='../c.css'>",
            "<p>C</p>",
        );
        page(
            root,
            "pages/d.html",
            "<link rel=stylesheet href='../rep.css'><link rel=stylesheet href='../rep.css'>",
            "<p>D</p>",
        );
        page(
            root,
            "pages/e.html",
            "<style>.s0{width:1px}</style><style>.s1{width:2px}</style><style>.s2{width:3px}</style><style>.s3{width:4px}</style><style>.s4{width:5px}</style>",
            "<p>E</p>",
        );

        let mut docs =
            documents(root, Path::new("pages"), DirectoryScope::Recursive).expect("docs");

        // Pool byte budget: 50 bytes. a.css (30B) fits, b.css (47B) degrades to unknown_sheets,
        // c.css (13B) still fits in the remaining 20B pool.
        let subset: BTreeMap<String, Dom> = ["pages/a.html", "pages/b.html", "pages/c.html"]
            .into_iter()
            .map(|k| (k.to_owned(), docs.remove(k).expect("doc")))
            .collect();
        let mut files = BTreeMap::new();
        let mut fonts = crate::fonts::FontIntake::default();
        let mut diagnostics = Vec::new();
        let pages = page_styles_with_limits(
            root,
            &subset,
            &mut files,
            &mut fonts,
            &mut diagnostics,
            50,
            8,
        )
        .expect("bounded degradation");
        let group_for = |doc: &str| {
            pages
                .groups
                .iter()
                .find(|g| g.documents.iter().any(|d| d == doc))
                .expect("group")
        };
        assert_eq!(group_for("pages/a.html").order.len(), 1);
        assert!(group_for("pages/a.html").unknown_sheets.is_empty());
        assert!(group_for("pages/b.html").order.is_empty());
        assert!(
            group_for("pages/b.html")
                .unknown_sheets
                .iter()
                .any(|u| u.href.as_deref() == Some("../b.css")
                    && u.reason == "page stylesheet byte budget exceeded")
        );
        assert_eq!(
            group_for("pages/b.html").external_stylesheets,
            vec!["https://cdn.example/f.css".to_owned()]
        );
        assert_eq!(group_for("pages/c.html").order.len(), 1);
        assert!(group_for("pages/c.html").unknown_sheets.is_empty());
        assert!(
            diagnostics
                .iter()
                .any(|d| d.code == "html-page-style-unverified")
        );

        // Per-group ordered byte budget: 50 bytes. rep.css (30B) fits once in pool and once in
        // group.order; the repeated reference degrades to unknown_sheets.
        let rep_only: BTreeMap<String, Dom> = [(
            "pages/d.html".to_owned(),
            docs.remove("pages/d.html").expect("doc"),
        )]
        .into_iter()
        .collect();
        let mut files = BTreeMap::new();
        let mut fonts = crate::fonts::FontIntake::default();
        let mut diagnostics = Vec::new();
        let pages = page_styles_with_limits(
            root,
            &rep_only,
            &mut files,
            &mut fonts,
            &mut diagnostics,
            50,
            8,
        )
        .expect("bounded repeated degradation");
        assert_eq!(pages.sources.len(), 1);
        assert_eq!(pages.groups[0].order.len(), 1);
        assert!(
            pages.groups[0]
                .unknown_sheets
                .iter()
                .any(|u| u.href.as_deref() == Some("../rep.css")
                    && u.reason == "ordered page stylesheet byte budget exceeded")
        );

        // Sheet count budget: max_sheets = 3 on a 5-sheet document keeps 3 and records 1 overflow.
        let many_only: BTreeMap<String, Dom> = [(
            "pages/e.html".to_owned(),
            docs.remove("pages/e.html").expect("doc"),
        )]
        .into_iter()
        .collect();
        let mut files = BTreeMap::new();
        let mut fonts = crate::fonts::FontIntake::default();
        let mut diagnostics = Vec::new();
        let pages = page_styles_with_limits(
            root,
            &many_only,
            &mut files,
            &mut fonts,
            &mut diagnostics,
            1024,
            3,
        )
        .expect("bounded sheet count degradation");
        assert_eq!(pages.groups[0].order.len(), 3);
        assert_eq!(pages.groups[0].unknown_sheets.len(), 1);
        assert_eq!(pages.groups[0].unknown_sheets[0].position, 3);
        assert!(
            pages.groups[0].unknown_sheets[0]
                .reason
                .contains("page stylesheet count budget exceeded (limit 3)")
        );
    }

    #[test]
    fn directory_with_excess_sheet_count_maps_without_whole_map_loss() {
        let dir = tempfile::tempdir().expect("fixture");
        let root = dir.path();
        fs::write(root.join("ok.css"), "p { width: 12px; }").expect("css");
        page(
            root,
            "pages/ok.html",
            "<link rel=stylesheet href='../ok.css'>",
            "<p>OK</p>",
        );
        let mut many_styles = String::new();
        for i in 0..=m::PageStyles::MAX_SHEETS + 4 {
            many_styles.push_str(&format!("<style>.s{i}{{width:1px}}</style>"));
        }
        page(root, "pages/many.html", &many_styles, "<p>Many</p>");

        let model = extract_directory(root, Path::new("pages"))
            .expect("directory succeeds")
            .model;
        assert_eq!(model.screens.len(), 2);
        let styles = model
            .document_style
            .as_ref()
            .and_then(|s| s.page_styles.as_ref())
            .expect("page styles");
        let ok_group = styles
            .groups
            .iter()
            .find(|g| g.documents.iter().any(|d| d == "pages/ok.html"))
            .expect("ok group");
        assert_eq!(ok_group.order.len(), 1);
        assert!(ok_group.unknown_sheets.is_empty());

        let many_group = styles
            .groups
            .iter()
            .find(|g| g.documents.iter().any(|d| d == "pages/many.html"))
            .expect("many group");
        assert_eq!(many_group.order.len(), m::PageStyles::MAX_SHEETS);
        assert_eq!(many_group.unknown_sheets.len(), 1);
        assert!(
            many_group.unknown_sheets[0]
                .reason
                .contains("page stylesheet count budget exceeded")
        );
    }
}
