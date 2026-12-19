//! Discovery and ordering evidence for built CSS artifacts.
//!
//! This crate reads build output only. It never uses file names or hashes as cascade ordering
//! evidence; hashes only prove that a copied artifact is byte-identical to the file named by the
//! build's HTML or JavaScript. Framework adapters consume the resulting evidence but do not own it.
pub mod remote;
pub mod woff2;

use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Debug)]
pub struct OrderedBuiltCss {
    pub path: PathBuf,
    pub order_group: u32,
    pub order_tied: bool,
}

#[derive(Clone, Debug)]
pub struct BuiltCssInput {
    /// Empty when a build was found but no unconditional input can be established.
    /// Callers must preserve the diagnostic and suppress source-CSS fallback.
    pub files: Vec<OrderedBuiltCss>,
    /// Project-relative build output root that emitted these artifacts.
    pub output_root: PathBuf,
    /// Generated HTML documents inside the build output that link discovered stylesheets.
    /// These are ordering/applicability evidence only; their names do not participate.
    pub html_files: Vec<PathBuf>,
    /// Exact byte-concatenation evidence for retained constituent stylesheets. Each row names
    /// the combined build artifact whose bytes contain the constituent at a proven position.
    pub stylesheet_containers: Vec<BuiltCssStylesheetContainer>,
    pub diagnostics: Vec<m::Diagnostic>,
}

/// Exact byte-concatenation evidence between two build artifacts. `stylesheet` is the retained
/// constituent; `artifact` is the combined artifact. Hashes are of the exact artifact bytes on disk.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuiltCssStylesheetContainer {
    pub stylesheet: PathBuf,
    pub stylesheet_sha256: String,
    pub artifact: PathBuf,
    pub artifact_sha256: String,
}

impl BuiltCssInput {
    pub fn single(path: &Path) -> Self {
        Self {
            files: vec![OrderedBuiltCss {
                path: path.to_path_buf(),
                order_group: 0,
                order_tied: false,
            }],
            output_root: PathBuf::new(),
            html_files: vec![],
            stylesheet_containers: vec![],
            diagnostics: vec![],
        }
    }

    pub fn paths(&self) -> Vec<PathBuf> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }
}

fn normalize_relative(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn strip_url_tail(raw: &str) -> &str {
    raw.split(['?', '#']).next().unwrap_or(raw)
}

fn local_asset_candidates(
    project: &Path,
    build_root: &Path,
    html_path: &Path,
    raw: &str,
) -> Vec<PathBuf> {
    let raw = strip_url_tail(raw);
    if !is_local_asset(raw) {
        return vec![];
    }
    let mut roots = Vec::new();
    if let Some(stripped) = raw.strip_prefix('/') {
        roots.push(build_root.join(stripped));
        roots.push(project.join(stripped));
        if let Some((_, mounted)) = stripped.split_once('/') {
            // A generated document may expose its build output below a root mount segment.
            // Existence and an exact artifact match decide this fallback; the segment text does not.
            roots.push(build_root.join(mounted));
        }
    } else {
        if let Some(parent) = html_path.parent() {
            roots.push(parent.join(raw));
        }
        roots.push(build_root.join(raw));
        roots.push(project.join(raw));
    }
    let mut out = Vec::new();
    for path in roots {
        let Ok(relative) = path.strip_prefix(project) else {
            continue;
        };
        if let Some(normalized) = normalize_relative(relative)
            && project.join(&normalized).is_file()
            && !out.contains(&normalized)
        {
            out.push(normalized);
        }
    }
    out
}

fn is_local_asset(raw: &str) -> bool {
    !(raw.is_empty()
        || raw.starts_with("data:")
        || raw.starts_with("http:")
        || raw.starts_with("https:")
        || raw.starts_with("//"))
}

struct StylesheetLink {
    href: String,
    unconditional: bool,
}

fn scan_html(src: &str) -> (Vec<StylesheetLink>, Vec<String>) {
    let (doc, recovery) = dui_core::html_parser::parse_with_recovery(src);
    if recovery == dui_core::html_parser::HtmlRecovery::Incomplete {
        return (vec![], vec![]);
    }
    let mut stylesheets = Vec::new();
    let mut scripts = Vec::new();
    fn visit(
        doc: &dui_core::html_parser::HtmlDocument,
        index: usize,
        stylesheets: &mut Vec<StylesheetLink>,
        scripts: &mut Vec<String>,
    ) {
        let node = &doc.nodes[index];
        match node.tag() {
            Some("template") => return,
            Some("link") => {
                let rel = node.attr("rel").flatten().unwrap_or_default();
                if rel
                    .split_ascii_whitespace()
                    .any(|part| part.eq_ignore_ascii_case("stylesheet"))
                    && let Some(Some(href)) = node.attr("href")
                {
                    let evidence = m::static_font_sheet_screen_evidence(
                        node.attr("media").flatten(),
                        node.attrs()
                            .iter()
                            .any(|attr| attr.qualified_name().starts_with("on")),
                    );
                    stylesheets.push(StylesheetLink {
                        href: href.to_owned(),
                        unconditional: evidence.status == m::FontFaceScreenApplicability::Applies
                            && node.attr("disabled").is_none()
                            && !rel
                                .split_ascii_whitespace()
                                .any(|part| part.eq_ignore_ascii_case("alternate")),
                    });
                }
            }
            Some("script") => {
                if let Some(Some(script_src)) = node.attr("src") {
                    scripts.push(script_src.to_owned());
                }
            }
            _ => {}
        }
        for &child in &node.children {
            visit(doc, child, stylesheets, scripts);
        }
    }
    visit(&doc, 0, &mut stylesheets, &mut scripts);
    (stylesheets, scripts)
}

fn read_js_string(src: &str, mut index: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    let quote = *bytes.get(index)?;
    if !matches!(quote, b'"' | b'\'' | b'`') {
        return None;
    }
    index += 1;
    let mut out = String::new();
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                index += 1;
                if index >= bytes.len() {
                    return None;
                }
                let ch = src[index..].chars().next()?;
                out.push(ch);
                index += ch.len_utf8();
            }
            byte if byte == quote => return Some((out, index + 1)),
            _ => {
                let ch = src[index..].chars().next()?;
                out.push(ch);
                index += ch.len_utf8();
            }
        }
    }
    None
}

fn parse_string_array(src: &str, mut index: usize) -> Option<(Vec<String>, usize)> {
    let bytes = src.as_bytes();
    if bytes.get(index) != Some(&b'[') {
        return None;
    }
    index += 1;
    let mut values = Vec::new();
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        match bytes.get(index) {
            Some(b']') => return Some((values, index + 1)),
            Some(b'"' | b'\'' | b'`') => {
                let (value, next) = read_js_string(src, index)?;
                values.push(value);
                index = next;
            }
            Some(b',') => index += 1,
            _ => return None,
        }
    }
    None
}

fn parse_index_array(src: &str, mut index: usize) -> Option<(Vec<usize>, usize)> {
    let bytes = src.as_bytes();
    if bytes.get(index) != Some(&b'[') {
        return None;
    }
    index += 1;
    let mut values = Vec::new();
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        match bytes.get(index) {
            Some(b']') => return Some((values, index + 1)),
            Some(b'0'..=b'9') => {
                let start = index;
                while index < bytes.len() && bytes[index].is_ascii_digit() {
                    index += 1;
                }
                values.push(src[start..index].parse().ok()?);
            }
            Some(b',') => index += 1,
            _ => return None,
        }
    }
    None
}

/// Read Vite's generated dependency-table proof. Each preload call is one synchronous chunk-load
/// group. Order inside its dependency list is build-output evidence; independent calls are not.
fn vite_preload_css_groups(js: &str) -> Vec<Vec<String>> {
    let Some(table_at) = js.find("m.f||(m.f=") else {
        return vec![];
    };
    let Some(open_relative) = js[table_at..].find('[') else {
        return vec![];
    };
    let Some((table, _)) = parse_string_array(js, table_at + open_relative) else {
        return vec![];
    };
    let mut groups = Vec::new();
    let needle = "__vite__mapDeps([";
    let mut offset = 0usize;
    while let Some(relative) = js[offset..].find(needle) {
        let open = offset + relative + needle.len() - 1;
        let Some((indexes, _)) = parse_index_array(js, open) else {
            offset = open + 1;
            continue;
        };
        let group: Vec<String> = indexes
            .into_iter()
            .filter_map(|index| table.get(index).cloned())
            .filter(|path| path.ends_with(".css"))
            .collect();
        if !group.is_empty() {
            groups.push(group);
        }
        offset = open + 1;
    }
    groups
}

fn manifest_css_groups(manifest: &str) -> Vec<Vec<String>> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(manifest) else {
        return vec![];
    };
    let mut groups = Vec::new();
    if let Some(object) = value.as_object() {
        for entry in object.values() {
            if let Some(css) = entry.get("css").and_then(|css| css.as_array()) {
                let group: Vec<String> = css
                    .iter()
                    .filter_map(|path| path.as_str().map(str::to_owned))
                    .collect();
                if !group.is_empty() {
                    groups.push(group);
                }
            }
        }
    }
    groups
}

fn files_with_extension(root: &Path, extension: &str) -> Vec<PathBuf> {
    let mut pending = vec![root.to_path_buf()];
    let mut found = Vec::new();
    while let Some(dir) = pending.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == extension) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn css_files(root: &Path) -> Vec<PathBuf> {
    files_with_extension(root, "css")
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(size: usize) -> Self {
        Self {
            parent: (0..size).collect(),
        }
    }
    fn find(&mut self, index: usize) -> usize {
        if self.parent[index] != index {
            let root = self.find(self.parent[index]);
            self.parent[index] = root;
        }
        self.parent[index]
    }
    fn union(&mut self, a: usize, b: usize) {
        let a = self.find(a);
        let b = self.find(b);
        if a != b {
            self.parent[b] = a;
        }
    }
}

fn add_chain(edges: &mut BTreeSet<(usize, usize)>, chain: &[usize]) {
    for pair in chain.windows(2) {
        if pair[0] != pair[1] {
            edges.insert((pair[0], pair[1]));
        }
    }
}

/// Remove the trailing source-map comment emitted with a built stylesheet. Concatenated build
/// output omits the constituents' map comments and replaces them with one comment for the combined
/// artifact, so this normalization is required before byte containment can be used as evidence.
fn without_source_map_comment(bytes: &[u8]) -> &[u8] {
    let trimmed_len = bytes
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map(|index| index + 1)
        .unwrap_or(0);
    let trimmed = &bytes[..trimmed_len];
    const MARKER: &[u8] = b"/*# sourceMappingURL=";
    if trimmed.ends_with(b"*/")
        && trimmed.len() >= MARKER.len() + 2
        && trimmed
            .windows(MARKER.len())
            .rposition(|window| window == MARKER)
            .is_some_and(|start| start + MARKER.len() <= trimmed.len())
    {
        let start = trimmed
            .windows(MARKER.len())
            .rposition(|window| window == MARKER)
            .unwrap_or(trimmed.len());
        return &trimmed[..start];
    }
    bytes
}

/// Exact byte concatenation in build output is order evidence. When one artifact is tiled exactly
/// by two or more smaller artifacts, keep the smaller artifacts and use their positions inside the
/// combined artifact as the cascade order. The combined artifact itself is redundant output: using
/// both it and its constituents would count the same rules twice.
fn concatenation_proof(contents: &[Vec<u8>]) -> BTreeMap<usize, Vec<usize>> {
    let mut chains = BTreeMap::new();
    for (combined_index, combined) in contents.iter().enumerate() {
        if combined.is_empty() {
            continue;
        }
        let mut offset = 0usize;
        let mut chain = Vec::new();
        while offset < combined.len() {
            let mut found = None;
            for (index, part) in contents.iter().enumerate() {
                if index == combined_index
                    || part.is_empty()
                    || part.len() > combined.len() - offset
                {
                    continue;
                }
                if combined[offset..].starts_with(part)
                    && found.is_none_or(|(_, len)| part.len() > len)
                {
                    found = Some((index, part.len()));
                }
            }
            let Some((index, len)) = found else {
                break;
            };
            chain.push(index);
            offset += len;
        }
        let unique = chain.iter().copied().collect::<BTreeSet<_>>().len();
        if offset == combined.len() && chain.len() >= 2 && unique == chain.len() {
            chains.insert(combined_index, chain);
        }
    }
    chains
}

// A successful tiling strictly decreases artifact size at each step.
fn expand_artifact(index: usize, chains: &BTreeMap<usize, Vec<usize>>, out: &mut Vec<usize>) {
    let mut pending = vec![index];
    while let Some(current) = pending.pop() {
        if let Some(parts) = chains.get(&current) {
            pending.extend(parts.iter().rev());
        } else {
            out.push(current);
        }
    }
}

const AMBIGUOUS_DOCUMENTS: &str =
    "cannot establish one unconditional stylesheet set from the document links";

/// Discover every stylesheet in a build output directory and the ordering proof supplied by the
/// build. Hidden framework build directories are output locations only; file names are never used
/// as ordering evidence.
pub fn discover(project: &Path) -> Option<BuiltCssInput> {
    let (_, build_root, candidates) = ["dist", "build", ".next"].iter().find_map(|name| {
        let root = project.join(name);
        if !root.is_dir() {
            return None;
        }
        let files = css_files(&root);
        (!files.is_empty()).then_some((*name, root, files))
    })?;
    let relative: Vec<_> = candidates
        .iter()
        .map(|path| path.strip_prefix(project).map(Path::to_path_buf))
        .collect::<Result<_, _>>()
        .ok()?;
    if let [only] = relative.as_slice() {
        let mut input = BuiltCssInput::single(only);
        input.diagnostics.push(m::Diagnostic {
            code: "built-css-files".into(),
            message: only.display().to_string(),
            location: None,
        });
        return Some(input);
    }

    // Hash the original bytes, including source-map comments. Normalize only for tiling.
    let (contents, digests): (Vec<_>, Vec<_>) = candidates
        .iter()
        .map(|path| {
            let Ok(mut bytes) = fs::read(path) else {
                return (Vec::new(), None);
            };
            let digest = format!("{:x}", Sha256::digest(&bytes));
            bytes.truncate(without_source_map_comment(&bytes).len());
            (bytes, Some(digest))
        })
        .unzip();
    let chains = concatenation_proof(&contents);
    let has_containers = !chains.is_empty();
    let mut hashes = BTreeMap::new();
    for (index, digest) in digests.iter().enumerate() {
        if let Some(digest) = digest {
            hashes
                .entry(digest.as_str())
                .and_modify(|candidate| *candidate = None)
                .or_insert(Some(index));
        }
    }
    let exact: BTreeMap<PathBuf, usize> = relative
        .iter()
        .enumerate()
        .map(|(index, path)| (path.clone(), index))
        .collect();
    let match_css = |path: &PathBuf| -> Option<usize> {
        if let Some(index) = exact.get(path) {
            return Some(*index);
        }
        let bytes = fs::read(project.join(path)).ok()?;
        hashes
            .get(format!("{:x}", Sha256::digest(&bytes)).as_str())
            .copied()
            .flatten()
    };

    // Resolve links against the entire inventory, including combined artifacts. Only then
    // substitute constituents at the position where their container was actually linked.
    let entry = [build_root.join("index.html"), project.join("index.html")]
        .into_iter()
        .find(|path| path.is_file());
    let evidence_html = entry
        .clone()
        .unwrap_or_else(|| build_root.join("index.html"));
    let mut documents = files_with_extension(&build_root, "html");
    if let Some(path) = &entry
        && !documents.contains(path)
    {
        documents.push(path.clone());
    }
    let has_documents = !documents.is_empty();
    let mut html_files = Vec::new();
    let mut linked_groups = Vec::new();
    let mut js_paths = BTreeSet::new();
    let mut ambiguous = false;
    for html_path in documents {
        let Ok(html) = fs::read_to_string(&html_path) else {
            continue;
        };
        let (links, scripts) = scan_html(&html);
        // Nested generated documents can identify the applicable bundle only in
        // the absence of an entry document. Keep their individual orders separate.
        let authoritative = entry
            .as_ref()
            .map_or(has_containers, |path| path == &html_path);
        let mut local = false;
        let mut group = Vec::new();
        for link in links {
            let paths = local_asset_candidates(project, &build_root, &html_path, &link.href);
            local |= !paths.is_empty();
            if !authoritative {
                continue;
            }
            let mut matches = paths.iter().filter_map(match_css);
            if let Some(index) = matches.next() {
                if has_containers && (!link.unconditional || matches.any(|other| other != index)) {
                    ambiguous = true;
                }
                expand_artifact(index, &chains, &mut group);
            } else if has_containers && is_local_asset(strip_url_tail(&link.href)) {
                ambiguous = true;
            }
        }
        if local && html_path.starts_with(&build_root) {
            html_files.push(html_path.strip_prefix(project).ok()?.to_owned());
        }
        if !group.is_empty() {
            // Preserve repeated occurrences for order evidence. A bundle followed by
            // one of its parts can put that part on both sides of another sheet.
            linked_groups.push(group);
        }
        if !authoritative {
            continue;
        }
        for script in scripts {
            if let Some(path) = local_asset_candidates(project, &build_root, &html_path, &script)
                .into_iter()
                .next()
            {
                if !has_containers
                    && let Some(parent) = project.join(&path).parent()
                    && let Ok(entries) = fs::read_dir(parent)
                {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.extension().is_some_and(|ext| ext == "js")
                            && let Ok(relative) = path.strip_prefix(project)
                            && let Some(normalized) = normalize_relative(relative)
                        {
                            js_paths.insert(normalized);
                        }
                    }
                }
                js_paths.insert(path);
            }
        }
    }
    if !has_containers {
        for path in files_with_extension(&build_root, "js") {
            if let Ok(relative) = path.strip_prefix(project)
                && let Some(normalized) = normalize_relative(relative)
            {
                js_paths.insert(normalized);
            }
        }
    }
    let mut lazy_groups = Vec::new();
    let mut add_lazy_group = |group: Vec<String>| {
        let mut proved = Vec::new();
        for asset in group {
            let paths = local_asset_candidates(project, &build_root, &evidence_html, &asset);
            let mut matches = paths.iter().filter_map(match_css);
            if let Some(index) = matches.next() {
                if has_containers && matches.any(|other| other != index) {
                    ambiguous = true;
                }
                expand_artifact(index, &chains, &mut proved);
            }
        }
        lazy_groups.push(proved);
    };
    for script_path in js_paths {
        let Ok(js) = fs::read_to_string(project.join(&script_path)) else {
            continue;
        };
        for group in vite_preload_css_groups(&js) {
            add_lazy_group(group);
        }
    }
    for manifest_path in [
        build_root.join(".vite/manifest.json"),
        project.join(".vite/manifest.json"),
    ] {
        if let Ok(manifest) = fs::read_to_string(manifest_path) {
            for group in manifest_css_groups(&manifest) {
                add_lazy_group(group);
            }
        }
    }

    let mut edges = BTreeSet::new();
    let linked: BTreeSet<_> = linked_groups.iter().flatten().copied().collect();
    let lazy: BTreeSet<_> = lazy_groups.iter().flatten().copied().collect();
    for group in linked_groups.iter().chain(&lazy_groups) {
        add_chain(&mut edges, group);
    }
    for before in &linked {
        for after in &lazy {
            if before != after {
                edges.insert((*before, *after));
            }
        }
    }

    // Contradictory orders become ties in the graph below. Different document membership
    // is stronger uncertainty: even a unique or more specific rule may not apply at all.
    let output_root = build_root.strip_prefix(project).ok()?.to_owned();
    if ambiguous
        || (has_containers && has_documents && linked.is_empty() && lazy.is_empty())
        || linked_groups
            .iter()
            .any(|group| group.iter().collect::<BTreeSet<_>>().len() != linked.len())
    {
        return Some(BuiltCssInput {
            output_root,
            files: Vec::new(),
            html_files,
            stylesheet_containers: Vec::new(),
            diagnostics: vec![m::Diagnostic {
                code: "unproven-built-css-applicability".into(),
                message: AMBIGUOUS_DOCUMENTS.into(),
                location: None,
            }],
        });
    }
    let retained: BTreeSet<usize> = if !has_containers {
        (0..relative.len()).collect()
    } else if !linked.is_empty() || !lazy.is_empty() {
        linked.union(&lazy).copied().collect()
    } else {
        // A standalone build can still prove internal order without any document.
        let mut parts = BTreeSet::new();
        for &index in chains.keys() {
            let mut group = Vec::new();
            expand_artifact(index, &chains, &mut group);
            add_chain(&mut edges, &group);
            parts.extend(group);
        }
        parts
    };
    let mut stylesheet_containers = Vec::new();
    for &combined_index in chains.keys() {
        let artifact = &relative[combined_index];
        let mut chain = Vec::new();
        expand_artifact(combined_index, &chains, &mut chain);
        let Some(artifact_sha256) = &digests[combined_index] else {
            continue;
        };
        for constituent_index in chain {
            if !retained.contains(&constituent_index) {
                continue;
            }
            let stylesheet = &relative[constituent_index];
            let Some(stylesheet_sha256) = &digests[constituent_index] else {
                continue;
            };
            stylesheet_containers.push(BuiltCssStylesheetContainer {
                stylesheet: stylesheet.clone(),
                stylesheet_sha256: stylesheet_sha256.clone(),
                artifact: artifact.to_path_buf(),
                artifact_sha256: artifact_sha256.clone(),
            });
        }
    }
    stylesheet_containers.sort_by(|a, b| {
        a.stylesheet
            .cmp(&b.stylesheet)
            .then_with(|| a.artifact.cmp(&b.artifact))
    });
    stylesheet_containers.dedup_by(|a, b| a.stylesheet == b.stylesheet && a.artifact == b.artifact);

    let files = order_files(&relative, &retained, edges);
    let mut diagnostics = Vec::new();
    let names = files
        .iter()
        .map(|file| file.path.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    diagnostics.push(m::Diagnostic {
        code: "built-css-files".into(),
        message: names,
        location: None,
    });
    let mut tied_groups: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for file in &files {
        if file.order_tied {
            tied_groups
                .entry(file.order_group)
                .or_default()
                .push(file.path.display().to_string());
        }
    }
    for paths in tied_groups.values() {
        if paths.len() > 1 {
            diagnostics.push(m::Diagnostic {
                code: "unproven-built-css-order".into(),
                message: format!("order is unproven between {}", paths.join(", ")),
                location: None,
            });
        }
    }
    Some(BuiltCssInput {
        files,
        output_root,
        html_files,
        stylesheet_containers,
        diagnostics,
    })
}

/// Rank only selected artifacts. Unrelated inventory entries must not join otherwise
/// ordered groups through a pair of incomparable edges.
fn order_files(
    relative: &[PathBuf],
    retained: &BTreeSet<usize>,
    edges: BTreeSet<(usize, usize)>,
) -> Vec<OrderedBuiltCss> {
    let count = relative.len();
    let reaches = |from: usize, to: usize| {
        let mut pending = vec![from];
        let mut seen = BTreeSet::from([from]);
        while let Some(current) = pending.pop() {
            if current == to {
                return true;
            }
            for (_, after) in edges.iter().filter(|(before, _)| *before == current) {
                if seen.insert(*after) {
                    pending.push(*after);
                }
            }
        }
        false
    };
    let mut union = UnionFind::new(count);
    for &a in retained {
        for &b in retained.range((a + 1)..) {
            let forward = reaches(a, b);
            let backward = reaches(b, a);
            if forward == backward {
                union.union(a, b);
            }
        }
    }
    let mut groups = BTreeMap::new();
    for &index in retained {
        groups
            .entry(union.find(index))
            .or_insert_with(Vec::new)
            .push(index);
    }
    let group_of: BTreeMap<usize, usize> = groups
        .iter()
        .flat_map(|(root, members)| members.iter().map(move |index| (*index, *root)))
        .collect();
    let mut group_edges = BTreeSet::new();
    for (before, after) in edges {
        let before = group_of[&before];
        let after = group_of[&after];
        if before != after {
            group_edges.insert((before, after));
        }
    }
    let group_keys: Vec<usize> = groups.keys().copied().collect();
    let mut indegree: BTreeMap<usize, usize> = group_keys.iter().map(|key| (*key, 0)).collect();
    for (_, after) in &group_edges {
        *indegree.entry(*after).or_default() += 1;
    }
    let mut ready: Vec<usize> = group_keys
        .iter()
        .copied()
        .filter(|key| indegree.get(key).copied().unwrap_or(0) == 0)
        .collect();
    ready.sort();
    let mut ranks = BTreeMap::new();
    let mut rank = 0u32;
    let mut seen = 0usize;
    while !ready.is_empty() {
        let mut next = Vec::new();
        for key in ready {
            ranks.insert(key, rank);
            seen += 1;
            for (_, after) in group_edges.iter().filter(|(before, _)| *before == key) {
                let degree = indegree.entry(*after).or_default();
                *degree = degree.saturating_sub(1);
                if *degree == 0 {
                    next.push(*after);
                }
            }
        }
        next.sort();
        next.dedup();
        ready = next;
        rank += 1;
    }
    if seen != group_keys.len() {
        // A residual cycle is contradictory evidence. Keep every group at one rank so the
        // cascade cannot use it to choose a winner.
        for key in group_keys {
            ranks.insert(key, 0);
        }
    }

    let mut rank_counts = BTreeMap::<u32, usize>::new();
    for order_group in ranks.values() {
        *rank_counts.entry(*order_group).or_default() += 1;
    }
    let mut files: Vec<OrderedBuiltCss> = retained
        .iter()
        .map(|&index| {
            let path = &relative[index];
            let key = group_of[&index];
            let order_group = ranks.get(&key).copied().unwrap_or(0);
            let tied = groups.get(&key).is_some_and(|members| members.len() > 1)
                || rank_counts.get(&order_group).copied().unwrap_or(0) > 1;
            OrderedBuiltCss {
                path: path.clone(),
                order_group,
                order_tied: tied,
            }
        })
        .collect();
    files.sort_by(|a, b| {
        a.order_group
            .cmp(&b.order_group)
            .then_with(|| a.path.cmp(&b.path))
    });

    files
}

/// Cascade evidence extracted from the stylesheet files a project build emitted.
pub struct BuiltCssCascadeEvidence {
    pub cascade: m::BuiltCssCascade,
    pub diagnostics: Vec<m::Diagnostic>,
    pub files: Vec<m::SourceFile>,
}

fn project_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Discover, order, read and parse the built stylesheet artifacts of any web project.
///
/// The returned file rows make the build artifacts part of source-model provenance. Parsing is
/// shared with every web input through `dui-css`; this crate only performs the filesystem shell.
pub fn cascade_model(project: &Path) -> Result<Option<BuiltCssCascadeEvidence>, String> {
    let Some(input) = discover(project) else {
        return Ok(None);
    };
    if input.files.is_empty() {
        // No single document cascade is proven. Keep the diagnostic and an unknown
        // participant instead of asking combine_sources to concatenate zero sheets.
        let file = dui_css::StylesheetFile::parse("<dui-built-css>.css", String::new())?;
        let mut cascade = dui_css::parse_file(&file).model;
        cascade.unknown_sheets.push(m::BuiltCssUnknownSheet {
            position: 0,
            href: None,
            reason: AMBIGUOUS_DOCUMENTS.into(),
            when: Vec::new(),
        });
        return Ok(Some(BuiltCssCascadeEvidence {
            cascade,
            diagnostics: input.diagnostics,
            files: Vec::new(),
        }));
    }
    let mut sheets = Vec::new();
    let mut files = Vec::new();
    for ordered in &input.files {
        let full = project.join(&ordered.path);
        let bytes = fs::read(&full).map_err(|error| {
            format!("cannot read built CSS {}: {error}", ordered.path.display())
        })?;
        let src = String::from_utf8(bytes)
            .map_err(|_| format!("built CSS is not UTF-8: {}", ordered.path.display()))?;
        files.push(m::SourceFile {
            path: project_path(&ordered.path),
            language: m::Language::Css,
            sha256: format!("{:x}", Sha256::digest(src.as_bytes())),
            imports: vec![],
        });
        sheets.push((project_path(&ordered.path), src, ordered));
    }
    let sources: Vec<_> = sheets
        .iter()
        .map(|(path, src, ordered)| dui_css::StylesheetSource {
            path,
            src,
            order_tied: ordered.order_tied,
            order_group: ordered.order_group,
        })
        .collect();
    let combined = dui_css::combine_sources(&sources)?;
    let file = dui_css::StylesheetFile::parse("<dui-built-css>.css", combined.src)?;
    let mut cascade = dui_css::parse_file(&file);
    dui_css::finish_concatenated_cascade(&mut cascade, &combined.segments, &combined.line_maps);
    // Parse-time drops are correct per CSS Syntax but never silent.
    let mut diagnostics = input.diagnostics;
    diagnostics.extend(cascade.drops.iter().cloned());
    Ok(Some(BuiltCssCascadeEvidence {
        cascade: cascade.model,
        diagnostics,
        files,
    }))
}
