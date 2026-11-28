//! Local `@font-face` intake for static HTML.
//!
//! Element cascade stays in `css`. This module only records font facts. It does not fetch, and it
//! does not call the TypeScript adapter's public-font downloader. A remote `@import` or remote
//! `src` remains evidence: an external stylesheet URL or an external source without archive
//! bytes. A file copied into the project keeps that project-relative path; the path is not
//! rewritten into the remote URL the bytes came from.
//!
//! Local bytes are bounded, magic-checked and named `asset-<sha256>.<extension>`. The archive
//! writer reads the project file again and rejects a stale hash.

use dui_core::source_model as m;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::Path,
};

const MAX_FONT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TOTAL_FONT_BYTES: u64 = 12 * 1024 * 1024;
const MAX_CSS_BYTES: u64 = 1024 * 1024;
const MAX_SHEETS: usize = 16;
const MAX_NESTING: usize = 8;
const DIAGNOSTIC: &str = "unsupported-font-resource";

/// One stylesheet region. `file_src[start..end]` is the CSS text; locations use `file_src` offsets.
pub(crate) struct CssSheet {
    pub path: String,
    pub file_src: String,
    pub start: usize,
    pub end: usize,
}

pub(crate) struct FontIntake {
    pub faces: Vec<m::FontFace>,
    pub external_stylesheets: Vec<String>,
    pub extra_files: Vec<m::SourceFile>,
    /// Local stylesheets a file actually imported. Keys are project-relative paths.
    pub imports: BTreeMap<String, Vec<String>>,
}

/// A public stylesheet URL declared by HTML or by `@import`. Protocol-relative URLs stay as written.
pub(crate) fn external_stylesheet_url(url: &str) -> Option<String> {
    canonical_remote(url)
}

pub(crate) fn intake(
    project: &Path,
    sheets: Vec<CssSheet>,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> FontIntake {
    let Ok(project) = project.canonicalize() else {
        return FontIntake {
            faces: vec![],
            external_stylesheets: vec![],
            extra_files: vec![],
            imports: BTreeMap::new(),
        };
    };
    let mut faces = Vec::new();
    let mut external = BTreeSet::new();
    let mut extra_files = Vec::new();
    let mut imports: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut known: BTreeSet<String> = sheets.iter().map(|sheet| sheet.path.clone()).collect();
    let mut seen_regions = BTreeSet::new();
    let mut font_cache: BTreeMap<String, Option<m::FontSource>> = BTreeMap::new();
    let mut total_bytes = 0u64;
    let mut pending: VecDeque<CssSheet> = sheets.into();
    let mut scanned = 0usize;

    while let Some(sheet) = pending.pop_front() {
        if scanned >= MAX_SHEETS {
            diagnose(
                diagnostics,
                &sheet,
                sheet.start,
                sheet.start,
                format!(
                    "{}: font stylesheet bound of {MAX_SHEETS} files exceeded",
                    sheet.path
                ),
            );
            break;
        }
        let region = format!("{}@{}:{}", sheet.path, sheet.start, sheet.end);
        if !seen_regions.insert(region) {
            continue;
        }
        scanned += 1;
        let end = sheet.end.min(sheet.file_src.len());
        let start = sheet.start.min(end);
        if end - start > MAX_CSS_BYTES as usize {
            diagnose(
                diagnostics,
                &sheet,
                start,
                end,
                format!(
                    "{}: stylesheet exceeds the {MAX_CSS_BYTES} byte font scan",
                    sheet.path
                ),
            );
            continue;
        }
        let events = scan_events(&sheet.file_src, start, end);
        for event in events {
            match event {
                Event::Face {
                    start,
                    end,
                    body_start,
                    body_end,
                    nested,
                } => {
                    if nested {
                        diagnose(
                            diagnostics,
                            &sheet,
                            start,
                            end,
                            format!("{}: nested @font-face is not a document face", sheet.path),
                        );
                        continue;
                    }
                    if let Some(face) = face_from_block(
                        &project,
                        &sheet,
                        start,
                        end,
                        body_start,
                        body_end,
                        diagnostics,
                        &mut font_cache,
                        &mut total_bytes,
                    ) {
                        faces.push(face);
                    }
                }
                Event::Import {
                    start,
                    end,
                    prelude,
                } => {
                    note_import(
                        &project,
                        &sheet,
                        start,
                        end,
                        &prelude,
                        diagnostics,
                        &mut external,
                        &mut known,
                        &mut imports,
                        &mut pending,
                        &mut extra_files,
                    );
                }
                Event::Deep { start, end } => diagnose(
                    diagnostics,
                    &sheet,
                    start,
                    end,
                    format!(
                        "{}: stylesheet nesting is deeper than the font scan",
                        sheet.path
                    ),
                ),
            }
        }
    }

    faces.sort_by(|left, right| left.id.cmp(&right.id));
    faces.dedup_by(|left, right| left.id == right.id);
    FontIntake {
        faces,
        external_stylesheets: external.into_iter().collect(),
        extra_files,
        imports: imports
            .into_iter()
            .map(|(path, set)| (path, set.into_iter().collect()))
            .collect(),
    }
}

fn note_import(
    project: &Path,
    sheet: &CssSheet,
    start: usize,
    end: usize,
    prelude: &str,
    diagnostics: &mut Vec<m::Diagnostic>,
    external: &mut BTreeSet<String>,
    known: &mut BTreeSet<String>,
    imports: &mut BTreeMap<String, BTreeSet<String>>,
    pending: &mut VecDeque<CssSheet>,
    extra_files: &mut Vec<m::SourceFile>,
) {
    let Some(url) = import_target(prelude) else {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{}: @import has no stylesheet URL", sheet.path),
        );
        return;
    };
    if let Some(remote) = canonical_remote(&url) {
        external.insert(remote.clone());
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!(
                "{remote}: remote stylesheet is evidence only; the static HTML adapter does not fetch it"
            ),
        );
        return;
    }
    let Some(path) = local_project_path(&sheet.path, &url) else {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{url}: @import is not a project stylesheet"),
        );
        return;
    };
    if !path.rsplit_once('.').is_some_and(|(_, ext)| ext == "css") {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{path}: @import is not a .css file"),
        );
        return;
    }
    if path == sheet.path {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{path}: @import refers to its own stylesheet"),
        );
        return;
    }
    imports
        .entry(sheet.path.clone())
        .or_default()
        .insert(path.clone());
    if !known.insert(path.clone()) {
        return;
    }
    let Some(full) = read_project_file(project, &path) else {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{path}: imported stylesheet is unavailable"),
        );
        known.remove(&path);
        imports.entry(sheet.path.clone()).or_default().remove(&path);
        return;
    };
    if full.len() as u64 > MAX_CSS_BYTES {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{path}: imported stylesheet exceeds the font scan"),
        );
        known.remove(&path);
        imports.entry(sheet.path.clone()).or_default().remove(&path);
        return;
    }
    let Ok(src) = String::from_utf8(full) else {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{path}: imported stylesheet is not UTF-8"),
        );
        known.remove(&path);
        imports.entry(sheet.path.clone()).or_default().remove(&path);
        return;
    };
    let sha256 = format!("{:x}", Sha256::digest(src.as_bytes()));
    let end = src.len();
    extra_files.push(m::SourceFile {
        path: path.clone(),
        language: m::Language::Css,
        sha256,
        imports: vec![],
    });
    pending.push_back(CssSheet {
        path,
        file_src: src,
        start: 0,
        end,
    });
}

fn face_from_block(
    project: &Path,
    sheet: &CssSheet,
    start: usize,
    end: usize,
    body_start: usize,
    body_end: usize,
    diagnostics: &mut Vec<m::Diagnostic>,
    cache: &mut BTreeMap<String, Option<m::FontSource>>,
    total_bytes: &mut u64,
) -> Option<m::FontFace> {
    let body =
        &sheet.file_src[body_start.min(sheet.file_src.len())..body_end.min(sheet.file_src.len())];
    let mut family = None;
    let mut src = None;
    let mut descriptors = BTreeMap::new();
    for (name, value) in declarations(body) {
        match name.as_str() {
            "font-family" => {
                let family_name = unquote_css(&value);
                if !family_name.is_empty() {
                    family = Some(family_name);
                }
            }
            "src" => src = Some(value),
            "font-style" | "font-weight" | "font-stretch" | "font-display" | "unicode-range" => {
                let value = descriptor_value(&value);
                if !value.is_empty() {
                    descriptors.insert(name, value);
                }
            }
            _ => {}
        }
    }
    let family = family?;
    let src = src?;
    if src.to_ascii_lowercase().contains("local(") {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{family}: local() font names are not archive assets"),
        );
    }
    let mut sources = Vec::new();
    for (url, format) in parse_font_src(&src) {
        if url.starts_with("data:") || url.to_ascii_lowercase().starts_with("data:") {
            diagnose(
                diagnostics,
                sheet,
                start,
                end,
                format!("{family}: embedded data font URLs are not extracted"),
            );
            continue;
        }
        if let Some(remote) = canonical_remote(&url) {
            diagnose(
                diagnostics,
                sheet,
                start,
                end,
                format!(
                    "{remote}: remote font URL is evidence only; the static HTML adapter does not fetch it"
                ),
            );
            let source = m::FontSource::External {
                url: remote,
                format,
                asset: None,
                sha256: None,
                bytes: None,
                retrieved_url: None,
                license: None,
            };
            if !sources.contains(&source) {
                sources.push(source);
            }
            continue;
        }
        if let Some(source) = local_font_source(
            project,
            &sheet.path,
            &url,
            format,
            sheet,
            start,
            end,
            diagnostics,
            cache,
            total_bytes,
        ) && !sources.contains(&source)
        {
            sources.push(source);
        }
    }
    if sources.is_empty() {
        return None;
    }
    Some(m::FontFace {
        id: format!("{}#font-face-{start}", sheet.path),
        family,
        style: descriptors.get("font-style").cloned(),
        weight: descriptors.get("font-weight").cloned(),
        stretch: descriptors.get("font-stretch").cloned(),
        display: descriptors.get("font-display").cloned(),
        unicode_range: descriptors.get("unicode-range").cloned(),
        stylesheet: Some(sheet.path.clone()),
        stylesheet_sha256: None,
        sources,
        origin: m::Origin::Syntax,
        location: location(&sheet.path, &sheet.file_src, start, end),
    })
}

fn local_font_source(
    project: &Path,
    css_path: &str,
    url: &str,
    format: Option<String>,
    sheet: &CssSheet,
    start: usize,
    end: usize,
    diagnostics: &mut Vec<m::Diagnostic>,
    cache: &mut BTreeMap<String, Option<m::FontSource>>,
    total_bytes: &mut u64,
) -> Option<m::FontSource> {
    let Some(path) = local_project_path(css_path, url) else {
        diagnose(
            diagnostics,
            sheet,
            start,
            end,
            format!("{url}: font path escapes the project or is not a file URL"),
        );
        return None;
    };
    if let Some(cached) = cache.get(&path) {
        return cached.clone();
    }
    let reject = |reason: String,
                  cache: &mut BTreeMap<String, Option<m::FontSource>>,
                  diagnostics: &mut Vec<m::Diagnostic>| {
        diagnose(diagnostics, sheet, start, end, format!("{path}: {reason}"));
        cache.insert(path.clone(), None);
        None
    };
    let Some(extension) = path.rsplit_once('.').map(|(_, ext)| ext) else {
        return reject("font path has no extension".into(), cache, diagnostics);
    };
    if !matches!(extension, "woff2" | "woff" | "ttf" | "otf") {
        return reject(
            "font extension is not woff2, woff, ttf or otf".into(),
            cache,
            diagnostics,
        );
    }
    let Some(bytes) = read_project_file(project, &path) else {
        return reject("font file is unavailable".into(), cache, diagnostics);
    };
    let len = bytes.len() as u64;
    if len == 0 || len > MAX_FONT_BYTES || !font_magic_matches(extension, &bytes) {
        return reject(
            "font bytes are empty, oversized or do not match their extension".into(),
            cache,
            diagnostics,
        );
    }
    if *total_bytes + len > MAX_TOTAL_FONT_BYTES {
        return reject(
            "project font assets exceed the bounded total size".into(),
            cache,
            diagnostics,
        );
    }
    *total_bytes += len;
    let sha256 = format!("{:x}", Sha256::digest(&bytes));
    let source = m::FontSource::Asset {
        path: path.clone(),
        asset: format!("asset-{sha256}.{extension}"),
        sha256,
        bytes: len,
        format,
        license: None,
    };
    cache.insert(path, Some(source.clone()));
    Some(source)
}

fn read_project_file(project: &Path, relative: &str) -> Option<Vec<u8>> {
    if relative.is_empty()
        || relative.starts_with('/')
        || relative.contains('\\')
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let full = project.join(relative).canonicalize().ok()?;
    if !full.starts_with(project) || !full.is_file() {
        return None;
    }
    fs::read(full).ok()
}

fn local_project_path(css_path: &str, url: &str) -> Option<String> {
    let clean = url.split(['?', '#']).next()?.trim();
    if clean.is_empty()
        || clean.contains('\\')
        || clean.contains('\0')
        || clean.contains("://")
        || clean.starts_with("//")
        || clean.to_ascii_lowercase().starts_with("data:")
    {
        return None;
    }
    let clean = percent_decode(clean)?;
    let mut parts = Vec::new();
    if !clean.starts_with('/')
        && let Some(parent) = Path::new(css_path).parent()
    {
        for part in parent.iter() {
            parts.push(part.to_str()?.to_owned());
        }
    }
    for part in clean.trim_start_matches('/').split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part if !part.contains('\\') && !part.contains('\0') => parts.push(part.to_owned()),
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn canonical_remote(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.starts_with("//") {
        return Some(trimmed.to_owned());
    }
    let (scheme, rest) = trimmed.split_once(':')?;
    if !rest.starts_with("//") {
        return None;
    }
    match scheme.to_ascii_lowercase().as_str() {
        "https" | "http" => Some(format!("{}:{rest}", scheme.to_ascii_lowercase())),
        _ => None,
    }
}

fn font_magic_matches(extension: &str, bytes: &[u8]) -> bool {
    match extension {
        "woff2" => bytes.starts_with(b"wOF2"),
        "woff" => bytes.starts_with(b"wOFF"),
        "ttf" => bytes.starts_with(&[0, 1, 0, 0]) || bytes.starts_with(b"true"),
        "otf" => bytes.starts_with(b"OTTO"),
        _ => false,
    }
}

fn diagnose(
    diagnostics: &mut Vec<m::Diagnostic>,
    sheet: &CssSheet,
    start: usize,
    end: usize,
    message: impl Into<String>,
) {
    diagnostics.push(m::Diagnostic {
        code: DIAGNOSTIC.into(),
        message: message.into(),
        location: Some(location(&sheet.path, &sheet.file_src, start, end)),
    });
}

fn location(path: &str, src: &str, start: usize, end: usize) -> m::Location {
    let start = start.min(src.len());
    let end = end.min(src.len()).max(start);
    let before = &src[..start];
    m::Location {
        file: path.to_owned(),
        line: before.bytes().filter(|byte| *byte == b'\n').count() as u32 + 1,
        column: before
            .rsplit('\n')
            .next()
            .unwrap_or_default()
            .chars()
            .count() as u32
            + 1,
        start: start as u32,
        end: end as u32,
    }
}

enum Event {
    Face {
        start: usize,
        end: usize,
        body_start: usize,
        body_end: usize,
        nested: bool,
    },
    Import {
        start: usize,
        end: usize,
        prelude: String,
    },
    Deep {
        start: usize,
        end: usize,
    },
}

fn scan_events(src: &str, start: usize, end: usize) -> Vec<Event> {
    let mut events = Vec::new();
    let mut scan = Scan { src, i: start, end };
    walk(&mut scan, false, 0, &mut events);
    events
}

struct Scan<'a> {
    src: &'a str,
    i: usize,
    end: usize,
}

impl<'a> Scan<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.i.min(self.end)..self.end.min(self.src.len())]
    }

    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.i).copied()
    }

    fn skip_ws_comments(&mut self) {
        loop {
            let rest = self.rest();
            let trimmed = rest.trim_start_matches(char::is_whitespace);
            self.i += rest.len() - trimmed.len();
            if self.rest().starts_with("/*") {
                if let Some(close) = self.rest().find("*/") {
                    self.i += close + 2;
                } else {
                    self.i = self.end;
                }
                continue;
            }
            break;
        }
    }

    fn read_at_keyword(&mut self) -> String {
        let bytes = self.src.as_bytes();
        if self.i >= self.end || bytes[self.i] != b'@' {
            return String::new();
        }
        let start = self.i;
        self.i += 1;
        while self.i < self.end {
            let byte = bytes[self.i];
            if byte.is_ascii_alphanumeric() || byte == b'-' {
                self.i += 1;
            } else {
                break;
            }
        }
        self.src[start..self.i].to_ascii_lowercase()
    }

    fn consume_string(&mut self) {
        let bytes = self.src.as_bytes();
        if self.i >= self.end {
            return;
        }
        let quote = bytes[self.i];
        self.i += 1;
        while self.i < self.end {
            let byte = bytes[self.i];
            if byte == b'\\' && self.i + 1 < self.end {
                self.i += 2;
                continue;
            }
            self.i += 1;
            if byte == quote {
                break;
            }
        }
    }

    fn skip_comment(&mut self) -> bool {
        let bytes = self.src.as_bytes();
        if self.i + 1 < self.end && bytes[self.i] == b'/' && bytes[self.i + 1] == b'*' {
            self.i += 2;
            if let Some(close) = self.src[self.i..self.end].find("*/") {
                self.i += close + 2;
            } else {
                self.i = self.end;
            }
            true
        } else {
            false
        }
    }

    /// Move to the next top-level `;` or `{`, leaving the index on `{` or just past `;`.
    fn advance_statement(&mut self) -> Stop {
        let bytes = self.src.as_bytes();
        let mut paren = 0i32;
        while self.i < self.end {
            if self.skip_comment() {
                continue;
            }
            let byte = bytes[self.i];
            if byte == b'"' || byte == b'\'' {
                self.consume_string();
                continue;
            }
            if byte == b'(' {
                paren += 1;
                self.i += 1;
                continue;
            }
            if byte == b')' {
                paren = paren.saturating_sub(1);
                self.i += 1;
                continue;
            }
            if paren == 0 && byte == b'{' {
                return Stop::Brace;
            }
            if paren == 0 && byte == b';' {
                self.i += 1;
                return Stop::Semi;
            }
            self.i += 1;
        }
        Stop::End
    }

    fn read_block(&mut self) -> Option<(usize, usize)> {
        let bytes = self.src.as_bytes();
        if self.i >= self.end || bytes.get(self.i) != Some(&b'{') {
            return None;
        }
        self.i += 1;
        let inner_start = self.i;
        let mut depth = 1i32;
        while self.i < self.end && depth > 0 {
            if self.skip_comment() {
                continue;
            }
            let byte = bytes[self.i];
            if byte == b'"' || byte == b'\'' {
                self.consume_string();
                continue;
            }
            if byte == b'{' {
                depth += 1;
            } else if byte == b'}' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            self.i += 1;
        }
        let inner_end = self.i;
        if self.i < self.end && bytes.get(self.i) == Some(&b'}') {
            self.i += 1;
        }
        Some((inner_start, inner_end))
    }
}

enum Stop {
    Semi,
    Brace,
    End,
}

fn walk(scan: &mut Scan<'_>, nested: bool, depth: usize, events: &mut Vec<Event>) {
    if depth > MAX_NESTING {
        events.push(Event::Deep {
            start: scan.i,
            end: scan.i,
        });
        scan.i = scan.end;
        return;
    }
    while scan.i < scan.end {
        let before = scan.i;
        scan.skip_ws_comments();
        if scan.i >= scan.end || scan.peek() == Some(b'}') {
            break;
        }
        if scan.peek() == Some(b'@') {
            let at = scan.i;
            let keyword = scan.read_at_keyword();
            scan.skip_ws_comments();
            if keyword == "@font-face" && scan.peek() == Some(b'{') {
                let rule_end_start = scan.i;
                if let Some((body_start, body_end)) = scan.read_block() {
                    events.push(Event::Face {
                        start: at,
                        end: scan.i,
                        body_start,
                        body_end,
                        nested,
                    });
                } else {
                    scan.i = (rule_end_start + 1).min(scan.end);
                }
            } else if keyword == "@import" {
                let prelude_start = scan.i;
                match scan.advance_statement() {
                    Stop::Semi => {
                        if !nested {
                            events.push(Event::Import {
                                start: at,
                                end: scan.i,
                                prelude: scan.src[prelude_start..scan.i.saturating_sub(1)]
                                    .to_owned(),
                            });
                        }
                    }
                    Stop::Brace => {
                        if let Some((body_start, body_end)) = scan.read_block() {
                            let mut inner = Scan {
                                src: scan.src,
                                i: body_start,
                                end: body_end,
                            };
                            walk(&mut inner, true, depth + 1, events);
                        }
                    }
                    Stop::End => {}
                }
            } else {
                let prelude_start = scan.i;
                match scan.advance_statement() {
                    Stop::Brace => {
                        let _ = prelude_start;
                        if let Some((body_start, body_end)) = scan.read_block() {
                            let mut inner = Scan {
                                src: scan.src,
                                i: body_start,
                                end: body_end,
                            };
                            walk(&mut inner, true, depth + 1, events);
                        }
                    }
                    Stop::Semi | Stop::End => {}
                }
            }
        } else {
            match scan.advance_statement() {
                Stop::Brace => {
                    if let Some((body_start, body_end)) = scan.read_block() {
                        let mut inner = Scan {
                            src: scan.src,
                            i: body_start,
                            end: body_end,
                        };
                        walk(&mut inner, true, depth + 1, events);
                    }
                }
                Stop::Semi | Stop::End => {}
            }
        }
        if scan.i <= before {
            scan.i = (before + 1).min(scan.end);
        }
    }
}

fn declarations(body: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = body.as_bytes();
    let mut i = 0usize;
    let mut paren = 0i32;
    let mut part_start = 0usize;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            if let Some(close) = body[i..].find("*/") {
                i += close + 2;
            } else {
                break;
            }
            continue;
        }
        let byte = bytes[i];
        if byte == b'"' || byte == b'\'' {
            i = consume_string_at(body, i);
            continue;
        }
        if byte == b'(' {
            paren += 1;
        } else if byte == b')' {
            paren = paren.saturating_sub(1);
        } else if paren == 0 && byte == b';' {
            push_declaration(&mut out, &body[part_start..i]);
            part_start = i + 1;
        }
        i += 1;
    }
    push_declaration(&mut out, &body[part_start..]);
    out
}

fn consume_string_at(src: &str, start: usize) -> usize {
    let bytes = src.as_bytes();
    let quote = bytes[start];
    let mut i = start + 1;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == quote {
            return i + 1;
        }
        i += 1;
    }
    i
}

fn push_declaration(out: &mut Vec<(String, String)>, part: &str) {
    let Some((name, value)) = part.split_once(':') else {
        return;
    };
    let name = name.trim().to_ascii_lowercase();
    let value = value.trim();
    if !name.is_empty() && !value.is_empty() {
        out.push((name, value.to_owned()));
    }
}

fn descriptor_value(raw: &str) -> String {
    let value = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    value
        .strip_suffix(" !important")
        .unwrap_or(if value.eq_ignore_ascii_case("!important") {
            ""
        } else {
            &value
        })
        .to_owned()
}

fn unquote_css(raw: &str) -> String {
    let raw = raw.trim();
    let bytes = raw.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        return raw[1..raw.len() - 1].trim().to_owned();
    }
    raw.to_owned()
}

fn import_target(prelude: &str) -> Option<String> {
    let prelude = prelude.trim();
    if let Some(url) = first_url(prelude) {
        return Some(url);
    }
    let bytes = prelude.as_bytes();
    if bytes
        .first()
        .is_some_and(|byte| matches!(byte, b'"' | b'\''))
    {
        let end = consume_string_at(prelude, 0);
        return Some(unquote_css(&prelude[..end]));
    }
    None
}

fn parse_font_src(raw: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut rest = raw;
    while let Some(at) = rest.find("url(") {
        let after = &rest[at + 4..];
        let Some(end) = matching_paren(after) else {
            break;
        };
        let url = unquote_css(after[..end].trim());
        let tail = after[end + 1..].trim_start();
        let mut format = None;
        if let Some(args) = tail.strip_prefix("format(")
            && let Some(close) = matching_paren(args)
        {
            format = Some(unquote_css(args[..close].trim()));
        }
        if !url.is_empty() {
            out.push((url, format.filter(|value| !value.is_empty())));
        }
        rest = &after[end + 1..];
    }
    out
}

fn first_url(raw: &str) -> Option<String> {
    let at = raw.find("url(")?;
    let after = &raw[at + 4..];
    let end = matching_paren(after)?;
    let url = unquote_css(after[..end].trim());
    (!url.is_empty()).then_some(url)
}

fn matching_paren(raw: &str) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut i = 0usize;
    let mut depth = 0i32;
    while i < bytes.len() {
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            i = consume_string_at(raw, i);
            continue;
        }
        if bytes[i] == b'(' {
            depth += 1;
        } else if bytes[i] == b')' {
            if depth == 0 {
                return Some(i);
            }
            depth -= 1;
        }
        i += 1;
    }
    None
}

fn percent_decode(raw: &str) -> Option<String> {
    fn hex(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            if index + 2 >= bytes.len() {
                return None;
            }
            out.push((hex(bytes[index + 1])? << 4) | hex(bytes[index + 2])?);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extract;

    fn font_bytes() -> Vec<u8> {
        let mut bytes = b"wOF2".to_vec();
        bytes.extend(std::iter::repeat(7u8).take(64));
        bytes
    }

    fn page(css: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let dir = tempfile::tempdir().expect("temp project");
        fs::write(dir.path().join("style.css"), css).expect("css");
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<link rel="stylesheet" href="./style.css">
<title>Public mark fixture</title>
</head>
<body>
<main class="sheet"><p class="mark">Mark</p></main>
</body>
</html>
"#,
        )
        .expect("html");
        let font = dir.path().join("fixture-sans.woff2");
        fs::write(&font, font_bytes()).expect("font");
        (dir, font)
    }

    #[test]
    fn local_face_keeps_family_axes_hash_and_source_path() {
        let css = r#"@font-face { font-family: "Fixture Sans"; src: url("./fixture-sans.woff2") format("woff2"), url("https://fonts.example.com/demo.woff2") format("woff2"); font-weight: 400; font-style: normal; unicode-range: U+0000-00FF; }
html { background: #112233; color: #abcdef; font-family: "Fixture Sans", sans-serif; font-size: 16px; }
"#;
        let (dir, _) = page(css);
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.clone().expect("document style");
        let root_family = document
            .root
            .as_ref()
            .and_then(|root| {
                root.style
                    .iter()
                    .find(|declaration| declaration.property == m::StyleProperty::FontFamily)
            })
            .expect("root font-family");
        assert!(
            matches!(&root_family.value, m::StyleValue::Keyword { value } if value.contains("Fixture Sans")),
            "the element rule stays a font-family declaration: {root_family:?}"
        );
        assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
        let face = &document.font_faces[0];
        assert_eq!(face.family, "Fixture Sans");
        assert_eq!(face.weight.as_deref(), Some("400"));
        assert_eq!(face.style.as_deref(), Some("normal"));
        assert_eq!(face.unicode_range.as_deref(), Some("U+0000-00FF"));
        assert_eq!(face.stylesheet.as_deref(), Some("style.css"));
        assert!(face.stylesheet_sha256.is_none());
        assert!(
            model
                .files
                .iter()
                .all(|file| file.path != "fixture-sans.woff2"),
            "the font file is an archive asset, not a source file"
        );
        match &face.sources[0] {
            m::FontSource::Asset {
                path,
                asset,
                sha256,
                bytes,
                format,
                license,
            } => {
                assert_eq!(path, "fixture-sans.woff2");
                assert_ne!(path, "https://fonts.example.com/demo.woff2");
                assert_eq!(*bytes, font_bytes().len() as u64);
                assert_eq!(asset, &format!("asset-{sha256}.woff2"));
                assert_eq!(format.as_deref(), Some("woff2"));
                assert!(
                    license.is_none(),
                    "a missing name-table license stays unknown"
                );
            }
            other => panic!("local source first: {other:?}"),
        }
        match &face.sources[1] {
            m::FontSource::External {
                url,
                asset,
                sha256,
                bytes,
                retrieved_url,
                ..
            } => {
                assert_eq!(url, "https://fonts.example.com/demo.woff2");
                assert!(asset.is_none() && sha256.is_none() && bytes.is_none());
                assert!(retrieved_url.is_none());
            }
            other => panic!("remote source stays unmaterialized: {other:?}"),
        }
        assert!(
            model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == DIAGNOSTIC && diagnostic.message.contains("does not fetch")
            }),
            "{:#?}",
            model.diagnostics
        );
        let again = extract(dir.path(), Path::new("index.html")).expect("fresh");
        assert_eq!(model, again, "a second extract matches the warm result");
    }

    #[test]
    fn remote_import_is_external_evidence_and_not_a_face() {
        let (dir, _) = page(
            r#"@import url("https://cdn.jsdelivr.net/gh/orioncactus/pretendard@v1.3.9/dist/web/variable/pretendardvariable.min.css");
html, body { background: #112233; }
"#,
        );
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.expect("document");
        assert!(document.font_faces.is_empty(), "{:#?}", document.font_faces);
        assert_eq!(
            document.external_stylesheets,
            vec!["https://cdn.jsdelivr.net/gh/orioncactus/pretendard@v1.3.9/dist/web/variable/pretendardvariable.min.css".to_owned()]
        );
        assert!(
            model.diagnostics.iter().any(|diagnostic| {
                diagnostic.message.contains("does not fetch")
                    && diagnostic.message.contains("cdn.jsdelivr.net")
            }),
            "{:#?}",
            model.diagnostics
        );
    }

    #[test]
    fn missing_bad_and_escaped_paths_stay_explicit() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(
            dir.path().join("style.css"),
            r#"@font-face { font-family: "Missing"; src: url("./missing.woff2") format("woff2"); }
@font-face { font-family: "Broken"; src: url("./broken.woff2"); }
@font-face { font-family: "Outside"; src: url("../secret.woff2"); }
@font-face { font-family: "Legacy"; src: url("./mark.eot"); }
/* @font-face { font-family: "Hidden"; src: url("./missing.woff2"); } */
@font-face { font-family: "Noted"; src: local("Noted Sans"), url("./fixture-sans.woff2") format("woff2"); }
"#,
        )
        .expect("css");
        fs::write(dir.path().join("broken.woff2"), b"not-a-font").expect("bad");
        fs::write(dir.path().join("fixture-sans.woff2"), font_bytes()).expect("font");
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"></head><body><p>Mark</p></body></html>"#,
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.expect("document");
        assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
        assert_eq!(document.font_faces[0].family, "Noted");
        let messages: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == DIAGNOSTIC)
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert!(
            messages
                .iter()
                .any(|message| message.contains("missing.woff2"))
        );
        assert!(
            messages
                .iter()
                .any(|message| message.contains("broken.woff2"))
        );
        assert!(
            messages
                .iter()
                .any(|message| message.contains("escapes") || message.contains("../secret"))
        );
        assert!(messages.iter().any(|message| message.contains("mark.eot")));
        assert!(messages.iter().any(|message| message.contains("local()")));
        assert!(!messages.iter().any(|message| message.contains("Hidden")));
    }

    #[test]
    fn faces_and_local_imports_are_deterministic() {
        let dir = tempfile::tempdir().expect("temp");
        fs::create_dir(dir.path().join("fonts")).expect("dir");
        fs::write(dir.path().join("fonts/a.woff2"), font_bytes()).expect("a");
        let mut other = font_bytes();
        other.push(9);
        fs::write(dir.path().join("fonts/b.woff2"), &other).expect("b");
        fs::write(
            dir.path().join("extra.css"),
            r#"@font-face { font-family: "Second"; src: url("./fonts/b.woff2") format("woff2"); font-style: italic; }
"#,
        )
        .expect("extra");
        fs::write(
            dir.path().join("style.css"),
            r#"@import "./extra.css";
@font-face { font-family: "First"; src: url("./fonts/a.woff2") format("woff2"); font-weight: 700; }
"#,
        )
        .expect("css");
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html><html><head>
<link rel="stylesheet" href="https://cdn.example/z.css">
<link rel="stylesheet" href="//cdn.example/a.css">
<link rel="stylesheet" href="./style.css">
<style>@font-face { font-family: "Inline"; src: url("./fonts/a.woff2") format("woff2"); }</style>
</head><body><p>Mark</p></body></html>"#,
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.clone().expect("document");
        let mut families: Vec<_> = document
            .font_faces
            .iter()
            .map(|face| face.family.as_str())
            .collect();
        families.sort();
        assert_eq!(families, vec!["First", "Inline", "Second"]);
        let ids: Vec<_> = document
            .font_faces
            .iter()
            .map(|face| face.id.as_str())
            .collect();
        let mut sorted = ids.clone();
        sorted.sort();
        assert_eq!(ids, sorted, "font face ids are lexicographic and stable");
        assert_eq!(
            document
                .font_faces
                .iter()
                .find(|face| face.family == "Second")
                .and_then(|face| face.style.as_deref()),
            Some("italic")
        );
        assert_eq!(
            document.external_stylesheets,
            vec![
                "//cdn.example/a.css".to_owned(),
                "https://cdn.example/z.css".to_owned(),
            ]
        );
        let style = model
            .files
            .iter()
            .find(|file| file.path == "style.css")
            .expect("style");
        assert!(style.imports.iter().any(|import| import == "extra.css"));
        assert!(model.files.iter().any(|file| file.path == "extra.css"));
        let again = extract(dir.path(), Path::new("index.html")).expect("fresh");
        assert_eq!(model.document_style, again.document_style);
        fs::write(dir.path().join("fonts/a.woff2"), {
            let mut changed = font_bytes();
            changed.push(3);
            changed
        })
        .expect("rewrite");
        let changed = extract(dir.path(), Path::new("index.html")).expect("changed");
        let asset_named = |document: &m::DocumentStyle, family: &str| {
            document
                .font_faces
                .iter()
                .find(|face| face.family == family)
                .and_then(|face| face.sources.first())
                .map(|source| match source {
                    m::FontSource::Asset { asset, .. } => asset.clone(),
                    other => panic!("{other:?}"),
                })
                .expect(family)
        };
        let old_asset = asset_named(&document, "First");
        let changed_document = changed.document_style.expect("doc");
        assert_ne!(old_asset, asset_named(&changed_document, "First"));
        assert_eq!(
            asset_named(&document, "Second"),
            asset_named(&changed_document, "Second"),
            "an untouched font keeps its digest"
        );
    }
}
