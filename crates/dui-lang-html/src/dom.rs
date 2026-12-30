//! The parsed document: its nodes, their source places and simple lookups.

use dui_core::{html_parser, source_model as m};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub(super) struct DomNode {
    pub(crate) children: Vec<usize>,
    pub(crate) tag: Option<String>,
    pub(crate) attrs: BTreeMap<String, Value>,
    pub(crate) text: Option<String>,
    pub(crate) raw_text_range: Option<(usize, usize)>,
    pub(crate) location: m::Location,
    occurrence: usize,
}

impl DomNode {
    pub(crate) fn offset_key(&self) -> String {
        match self.occurrence {
            0 => self.location.start.to_string(),
            n => format!("{}~{n}", self.location.start),
        }
    }

    /// Whether a `<link>` names `stylesheet` among its relations.
    pub(crate) fn links_stylesheet(&self) -> bool {
        self.attrs
            .get("rel")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .split_ascii_whitespace()
            .any(|part| part.eq_ignore_ascii_case("stylesheet"))
    }
}

pub(super) struct Dom {
    pub(crate) recovery: html_parser::HtmlRecovery,
    pub(crate) document_mode: dui_core::html_parser::HtmlDocumentMode,
    pub(crate) has_doctype: bool,
    pub(crate) path: String,
    pub(crate) site_path: String,
    pub(crate) src: String,
    pub(crate) nodes: Vec<DomNode>,
}

const COLUMN_STRIDE: usize = 1024;

struct LineIndex {
    starts: Vec<usize>,
    // Byte offset and one-based Unicode column, only on long lines.
    checkpoints: Vec<(usize, u32)>,
}

impl LineIndex {
    fn new(src: &str) -> Self {
        let mut starts = vec![0];
        let mut checkpoints = Vec::new();
        let (mut offset, mut column) = (0, 1);
        for (index, byte) in src.bytes().enumerate() {
            if byte == b'\n' {
                offset = index + 1;
                column = 1;
                starts.push(offset);
            } else if index - offset >= COLUMN_STRIDE && src.is_char_boundary(index) {
                column += src[offset..index].chars().count() as u32;
                offset = index;
                checkpoints.push((offset, column));
            }
        }
        Self {
            starts,
            checkpoints,
        }
    }

    fn location(&self, path: &str, src: &str, start: usize, end: usize) -> m::Location {
        let start = start.min(src.len());
        let end = end.min(src.len());
        let line_idx = self
            .starts
            .partition_point(|&offset| offset <= start)
            .saturating_sub(1);
        let line_start = self.starts[line_idx];
        let (offset, base) = if start - line_start >= COLUMN_STRIDE {
            let next = self.checkpoints.partition_point(|&(byte, _)| byte <= start);
            self.checkpoints[..next]
                .last()
                .copied()
                .filter(|&(byte, _)| byte >= line_start)
                .unwrap_or((line_start, 1))
        } else {
            (line_start, 1)
        };
        let column = base + src[offset..start].chars().count() as u32;
        m::Location {
            file: path.into(),
            line: line_idx as u32 + 1,
            column,
            start: start as u32,
            end: end as u32,
        }
    }
}

#[cfg(test)]
pub(super) fn parse_html(path: &str, src: String) -> Result<Dom, String> {
    parse_html_in_site(path, path, src)
}

pub(super) fn parse_html_in_site(path: &str, site_path: &str, src: String) -> Result<Dom, String> {
    let (parsed, recovery) = html_parser::parse_with_recovery(&src);
    let document_mode = parsed.document_mode;
    let has_doctype = parsed.doctype.is_some();
    let lines = LineIndex::new(&src);
    let mut nodes = Vec::with_capacity(parsed.nodes.len());
    for node in parsed.nodes {
        match node.kind {
            html_parser::HtmlNodeKind::Document => {
                nodes.push(DomNode {
                    occurrence: 0,
                    children: node.children,
                    tag: Some("#document".into()),
                    attrs: BTreeMap::new(),
                    text: None,
                    raw_text_range: None,
                    location: m::Location {
                        file: path.into(),
                        line: 1,
                        column: 1,
                        start: 0,
                        end: 1,
                    },
                });
            }
            html_parser::HtmlNodeKind::Element {
                tag,
                attrs,
                raw_text_range,
                ..
            } => {
                let mut attr_map = BTreeMap::new();
                for attr in attrs {
                    let qualified_name = attr.qualified_name();
                    let value = match attr.value {
                        Some(decoded) => Value::String(decoded),
                        None => Value::Bool(true),
                    };
                    attr_map.insert(qualified_name, value);
                }
                nodes.push(DomNode {
                    occurrence: 0,
                    children: node.children,
                    tag: Some(tag),
                    attrs: attr_map,
                    text: None,
                    raw_text_range,
                    location: lines.location(path, &src, node.start, node.end),
                });
            }
            html_parser::HtmlNodeKind::Text { text } => {
                nodes.push(DomNode {
                    occurrence: 0,
                    children: Vec::new(),
                    tag: None,
                    attrs: BTreeMap::new(),
                    text: Some(text),
                    raw_text_range: None,
                    location: lines.location(path, &src, node.start, node.end),
                });
            }
        }
    }
    // Implied tags and recovered elements can share a source offset. Give
    // repeated IDs a deterministic suffix without changing source spans.
    let mut occurrences = BTreeMap::<(bool, u32), usize>::new();
    for node in &mut nodes {
        if matches!(
            node.tag.as_deref(),
            Some("#document" | "head" | "script" | "style" | "template")
        ) {
            continue;
        }
        let count = occurrences
            .entry((node.tag.is_some(), node.location.start))
            .or_default();
        node.occurrence = *count;
        *count += 1;
    }
    Ok(Dom {
        recovery,
        document_mode,
        has_doctype,
        path: path.into(),
        site_path: site_path.into(),
        src,
        nodes,
    })
}

pub(super) fn element_children(dom: &Dom, index: usize) -> Vec<usize> {
    dom.nodes[index].children.clone()
}

pub(super) fn find_first(dom: &Dom, tag: &str) -> Option<usize> {
    dom.nodes
        .iter()
        .position(|node| node.tag.as_deref() == Some(tag))
}

pub(super) fn element_text_attr(dom: &Dom, index: usize, name: &str) -> Option<String> {
    dom.nodes[index]
        .attrs
        .get(name)?
        .as_str()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use crate::{
        extraction::{extract, extract_with_assets},
        tests::{find_class, find_tag},
    };
    use dui_core::source_model as m;
    use std::{collections::BTreeSet, fs, path::Path};

    #[test]
    fn long_line_columns_match_unicode_prefixes_in_any_lookup_order() {
        let src = format!(
            "{}🙂{}\r\n{}\n끝",
            "a".repeat(1023),
            "한é".repeat(500),
            "x".repeat(1024)
        );
        let lines = super::LineIndex::new(&src);
        for (start, _) in src.char_indices().rev() {
            let location = lines.location("page.html", &src, start, start);
            let prefix = &src[..start];
            assert_eq!(location.line, prefix.matches('\n').count() as u32 + 1);
            let tail = prefix.rsplit('\n').next().expect("line");
            assert_eq!(location.column, tail.chars().count() as u32 + 1);
        }
    }

    #[test]
    fn implied_parents_and_first_anchor_have_distinct_ids_at_the_same_offset() {
        let d = tempfile::tempdir().expect("site");
        let root = d.path();
        fs::write(root.join("index.html"), "<a href='other.html'>Go</a>").expect("entry");
        fs::write(root.join("other.html"), "<main>Other</main>").expect("page");
        let read = || extract(root, Path::new("index.html")).expect("model");
        let model = read();
        assert_eq!(
            serde_json::to_vec(&model).expect("json"),
            serde_json::to_vec(&read()).expect("json")
        );
        let document = &model
            .components
            .iter()
            .find(|c| c.id == "index.html#document")
            .expect("entry")
            .root;
        let html = find_tag(document, "html").expect("html");
        let body = find_tag(document, "body").expect("body");
        let anchor = find_tag(document, "a").expect("anchor");
        assert_eq!(html.id, "index.html#e0");
        assert_eq!(BTreeSet::from([&html.id, &body.id, &anchor.id]).len(), 3);
        assert_eq!(anchor.location.start, 0);
        assert_eq!(model.edges.len(), 1);
        assert_eq!(model.edges[0].from, anchor.id);
    }

    #[test]
    fn implicit_table_group_and_first_row_share_an_offset_but_not_an_id() {
        let dir = tempfile::tempdir().expect("temp");
        let src = "<table class=totals><tr class=amount><td>10</td></tr></table>";
        fs::write(dir.path().join("index.html"), src).expect("write");
        let extraction = extract_with_assets(dir.path(), Path::new("index.html")).expect("map");
        m::validate(&extraction.model).expect("valid IDs");
        let document = extraction
            .model
            .components
            .iter()
            .find(|c| c.id.ends_with("#document"))
            .expect("document");
        let table = find_class(&document.root, "totals").expect("table");
        let m::Node::Element(group) = &table.children[0] else {
            panic!("tbody")
        };
        let m::Node::Element(row) = &group.children[0] else {
            panic!("row")
        };
        assert_eq!(group.tag, "tbody");
        assert_eq!(row.tag, "tr");
        assert_ne!(row.id, group.id);
        assert_eq!(row.location.start, group.location.start);
        assert_eq!(
            &src[row.location.start as usize..row.location.end as usize],
            "<tr class=amount><td>10</td></tr>"
        );
    }
}
