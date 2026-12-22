//! Static HTML font-resource resolution.
//!
//! CSS parsing stays in `dui-css`; this module owns only project-relative resource resolution,
//! bounded reads, diagnostics, and conversion into source-model font facts. Remote font
//! stylesheets and font files are read through the shared bounded intake in `dui-built-css`:
//! the same fixed request shape, content-hash cache, provenance and offline replay as the
//! executed path. A remote source that cannot be materialized stays evidence with the reason
//! recorded; bytes are never invented.

use super::{
    cascade::mask_except_range,
    dom::Dom,
    media_assets::sha256,
    paths::{normalize_relative, project_relative, safe_project_path},
};
use dui_built_css::remote;
use dui_core::source_model as m;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

const DIAGNOSTIC: &str = "unsupported-font-resource";
const MAX_DEPTH: usize = 8;
const MAX_SHEETS: usize = 32;
const MAX_FONT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_TOTAL_FONT_BYTES: u64 = 12 * 1024 * 1024;

#[derive(Default)]
pub(crate) struct FontIntake {
    pub(crate) faces: Vec<m::FontFace>,
    pub(crate) palettes: Vec<m::FontPaletteValues>,
    pub(crate) external_stylesheets: Vec<String>,
    pub(crate) diagnostics: Vec<m::Diagnostic>,
    pub(crate) files: BTreeMap<String, String>,
    pub(crate) imports: BTreeMap<String, Vec<String>>,
    /// Remote stylesheet and font fetch provenance keyed by URL and kind. Successful responses
    /// are recorded whether or not their bytes prove usable; failures have no response to record.
    pub(crate) remote_resources: BTreeMap<(String, m::RemoteResourceKind), m::RemoteResource>,
}

fn diagnostic(location: Option<m::Location>, message: String) -> m::Diagnostic {
    m::Diagnostic {
        code: DIAGNOSTIC.into(),
        message,
        location,
    }
}

fn unquote(raw: &str) -> String {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && matches!(bytes[0], b'"' | b'\'') && bytes[bytes.len() - 1] == bytes[0] {
        trimmed[1..trimmed.len() - 1].replace('\\', "")
    } else {
        trimmed.replace('\\', "")
    }
}

fn remote_url(url: &str) -> bool {
    url.starts_with("//") || url.contains("://")
}

use m::font_extension as extension;

/// Resolve a CSS URL against the remote sheet that declared it, or absolutely when there is
/// no remote base. Protocol-relative URLs inherit the base scheme and default to HTTPS, the
/// scheme every materialized remote resource must end up on.
fn resolve_remote_url(raw: &str, base: Option<&url::Url>) -> Result<url::Url, String> {
    let mut url = if let Some(rest) = raw.strip_prefix("//") {
        let scheme = base.map(url::Url::scheme).unwrap_or("https");
        url::Url::parse(&format!("{scheme}://{rest}")).map_err(|error| error.to_string())?
    } else if let Some(base) = base {
        base.join(raw).map_err(|error| error.to_string())?
    } else {
        url::Url::parse(raw).map_err(|error| error.to_string())?
    };
    url.set_fragment(None);
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http and https resources are fetched".to_owned());
    }
    Ok(url)
}

fn owner_evidence(node: &super::dom::DomNode) -> m::FontFaceScreenEvidence {
    let media = node.attrs.get("media").and_then(Value::as_str);
    let handler = node
        .attrs
        .keys()
        .any(|name| name.len() > 2 && name.starts_with("on"));
    m::static_font_sheet_screen_evidence(media, handler)
}

fn imported_evidence(
    parent: &Option<m::FontFaceScreenEvidence>,
) -> Option<m::FontFaceScreenEvidence> {
    let parent = parent.as_ref()?;
    match parent.status {
        m::FontFaceScreenApplicability::DoesNotApply | m::FontFaceScreenApplicability::Unknown => {
            Some(parent.clone())
        }
        m::FontFaceScreenApplicability::Applies => Some(m::FontFaceScreenEvidence {
            status: m::FontFaceScreenApplicability::Unknown,
            media: None,
            owner_has_event_handler: Some(false),
            reason: Some("the stylesheet import's media applicability is unproven".to_owned()),
        }),
    }
}

/// Where relative URLs in one scanned sheet resolve: project files for local and inline CSS,
/// the sheet's final URL for CSS that itself came from a remote server.
enum SheetBase {
    Local(String),
    Remote(url::Url),
}

struct LocalSheet<'a> {
    site_path: &'a str,
    project_path: &'a str,
    src: String,
    bytes_hash: String,
    depth: usize,
    evidence: Option<m::FontFaceScreenEvidence>,
    counts_toward_import_bound: bool,
}

struct ScanContext<'a> {
    site_root: &'a Path,
    site_prefix: &'a str,
    seen_sheets: BTreeSet<String>,
    imported_sheets: usize,
    total_font_bytes: u64,
    font_cache: BTreeMap<String, Option<m::FontSource>>,
}

impl ScanContext<'_> {
    fn record_resource(
        intake: &mut FontIntake,
        resource: &remote::RemoteResource,
        kind: m::RemoteResourceKind,
    ) {
        intake
            .remote_resources
            .entry((resource.url.clone(), kind))
            .or_insert_with(|| remote::model_resource(resource, kind));
    }

    fn scan_sheet(&mut self, intake: &mut FontIntake, sheet: LocalSheet<'_>) {
        if sheet.depth > MAX_DEPTH {
            intake.diagnostics.push(diagnostic(
                None,
                format!(
                    "{}: stylesheet nesting exceeds the bounded font scan",
                    sheet.project_path
                ),
            ));
            return;
        }
        if !self.seen_sheets.insert(sheet.site_path.to_owned()) {
            return;
        }
        if sheet.counts_toward_import_bound {
            self.imported_sheets += 1;
            if self.imported_sheets > MAX_SHEETS {
                intake.diagnostics.push(diagnostic(
                    None,
                    format!(
                        "{}: stylesheet nesting exceeds the bounded font scan",
                        sheet.project_path
                    ),
                ));
                return;
            }
        }
        self.scan_one_text(
            intake,
            &SheetBase::Local(sheet.site_path.to_owned()),
            sheet.project_path,
            sheet.project_path,
            sheet.src,
            sheet.bytes_hash,
            sheet.depth,
            sheet.evidence,
        );
    }

    /// Read one remote stylesheet through the shared bounded intake and scan it for font facts.
    /// Provenance is recorded for every response; a sheet that cannot be read keeps its reason
    /// in a diagnostic and contributes no faces.
    fn scan_remote_sheet(
        &mut self,
        intake: &mut FontIntake,
        url: &url::Url,
        depth: usize,
        evidence: Option<m::FontFaceScreenEvidence>,
        counts_toward_import_bound: bool,
        location: &m::Location,
    ) {
        let key = url.as_str().to_owned();
        if depth > MAX_DEPTH {
            intake.diagnostics.push(diagnostic(
                Some(location.clone()),
                format!("{key}: stylesheet nesting exceeds the bounded font scan"),
            ));
            return;
        }
        if !self.seen_sheets.insert(key.clone()) {
            return;
        }
        if counts_toward_import_bound {
            self.imported_sheets += 1;
            if self.imported_sheets > MAX_SHEETS {
                intake.diagnostics.push(diagnostic(
                    Some(location.clone()),
                    format!("{key}: stylesheet nesting exceeds the bounded font scan"),
                ));
                return;
            }
        }
        if url.scheme() != "https" {
            intake.diagnostics.push(diagnostic(
                Some(location.clone()),
                format!("{key}: only public HTTPS font stylesheets are materialized"),
            ));
            return;
        }
        let resource = match remote::fetch(
            &key,
            remote::MAX_STYLESHEET_BYTES,
            remote::RequestMode::NoCors,
        ) {
            Ok(resource) => resource,
            Err(reason) => {
                intake.diagnostics.push(diagnostic(
                    Some(location.clone()),
                    format!("{key}: {reason}"),
                ));
                return;
            }
        };
        Self::record_resource(intake, &resource, m::RemoteResourceKind::Stylesheet);
        // A response the browser certainly refuses as CSS has no rules at all, font rules
        // included. Responses without a proven type still apply in a browser and are scanned.
        if resource.stylesheet_refused() {
            let content_type = resource
                .content_type
                .clone()
                .unwrap_or_else(|| "no content type".to_owned());
            intake.diagnostics.push(diagnostic(
                Some(location.clone()),
                format!("{key}: remote stylesheet content type is not text/css: {content_type}"),
            ));
            return;
        }
        let base = url::Url::parse(&resource.final_url).unwrap_or_else(|_| url.clone());
        let src = match String::from_utf8(resource.bytes.clone()) {
            Ok(src) => src,
            Err(_) => {
                intake.diagnostics.push(diagnostic(
                    Some(location.clone()),
                    format!("{key}: remote stylesheet is not UTF-8"),
                ));
                return;
            }
        };
        // The surrogate path names locations and the content-addressed file entry exactly as
        // the cascade intake names the same sheet, so both consumers see one identity.
        let surrogate = format!("remote-stylesheet/{}.css", resource.sha256);
        self.scan_one_text(
            intake,
            &SheetBase::Remote(base),
            &surrogate,
            &key,
            src,
            resource.sha256.clone(),
            depth,
            evidence,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn scan_one_text(
        &mut self,
        intake: &mut FontIntake,
        base: &SheetBase,
        project_path: &str,
        owner: &str,
        src: String,
        bytes_hash: String,
        depth: usize,
        evidence: Option<m::FontFaceScreenEvidence>,
    ) {
        let file = match dui_css::StylesheetFile::parse(project_path.to_owned(), src) {
            Ok(file) => file,
            Err(error) => {
                intake.diagnostics.push(diagnostic(
                    None,
                    format!("{project_path}: stylesheet cannot be parsed for font facts: {error}"),
                ));
                return;
            }
        };
        intake
            .files
            .entry(project_path.to_owned())
            .or_insert(bytes_hash.clone());
        let scan = dui_css::fonts::scan_fonts(&file);
        for import in &scan.imports {
            if import.url.starts_with("data:") {
                intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!(
                        "{}: embedded stylesheet imports are not extracted",
                        import.url
                    ),
                ));
                continue;
            }
            let remote_import = match base {
                SheetBase::Remote(sheet_url) => {
                    Some(resolve_remote_url(&import.url, Some(sheet_url)))
                }
                SheetBase::Local(_) if remote_url(&import.url) => {
                    Some(resolve_remote_url(&import.url, None))
                }
                SheetBase::Local(_) => None,
            };
            if let Some(resolved) = remote_import {
                match resolved {
                    Ok(url) => {
                        if let SheetBase::Local(_) = base {
                            let absolute = url.as_str().to_owned();
                            if !intake.external_stylesheets.contains(&absolute) {
                                intake.external_stylesheets.push(absolute);
                            }
                        }
                        self.scan_remote_sheet(
                            intake,
                            &url,
                            depth + 1,
                            imported_evidence(&evidence),
                            true,
                            &import.location,
                        );
                    }
                    Err(reason) => intake.diagnostics.push(diagnostic(
                        Some(import.location.clone()),
                        format!("{}: {reason}", import.url),
                    )),
                }
                continue;
            }
            let SheetBase::Local(base_site_path) = base else {
                continue;
            };
            let Some(import_site) = normalize_relative(base_site_path, &import.url) else {
                intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!("{}: imported stylesheet escapes the HTML root", import.url),
                ));
                continue;
            };
            let import_project = project_relative(self.site_prefix, &import_site);
            intake
                .imports
                .entry(project_path.to_owned())
                .or_default()
                .push(import_project.clone());
            let Some(full) = safe_project_path(self.site_root, &import_site) else {
                intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!("{import_project}: imported stylesheet is unavailable"),
                ));
                continue;
            };
            match fs::read(&full) {
                Ok(bytes) => match String::from_utf8(bytes.clone()) {
                    Ok(import_src) => self.scan_sheet(
                        intake,
                        LocalSheet {
                            site_path: &import_site,
                            project_path: &import_project,
                            src: import_src,
                            bytes_hash: sha256(&bytes),
                            depth: depth + 1,
                            evidence: imported_evidence(&evidence),
                            counts_toward_import_bound: true,
                        },
                    ),
                    Err(_) => intake.diagnostics.push(diagnostic(
                        Some(import.location.clone()),
                        format!("{import_project}: imported stylesheet is not UTF-8"),
                    )),
                },
                Err(error) => intake.diagnostics.push(diagnostic(
                    Some(import.location.clone()),
                    format!("{import_project}: {error}"),
                )),
            }
        }
        for face in scan.faces {
            self.face(intake, base, owner, &bytes_hash, face, &evidence);
        }
        intake
            .palettes
            .extend(scan.palettes.into_iter().map(|rule| {
                m::FontPaletteValues {
                    family: rule.descriptors.get("font-family").map(|raw| unquote(raw)),
                    base_palette: rule.descriptors.get("base-palette").cloned(),
                    override_colors: rule.descriptors.get("override-colors").cloned(),
                    overrides: rule
                        .overrides()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(index, color)| m::PaletteOverride { index, color })
                        .collect(),
                    name: rule.name,
                    stylesheet: Some(owner.to_owned()),
                    location: rule.location,
                }
            }));
    }

    /// Fetch one remote font through the shared bounded intake. Every response is recorded as
    /// provenance; only bytes whose public HTTPS container, content type, format hint and magic
    /// agree are materialized into the source. The byte bound counts materialized fonts only.
    fn fetch_remote_font(
        &mut self,
        intake: &mut FontIntake,
        key: &str,
        format: &Option<String>,
    ) -> Result<(String, String, u64, String), String> {
        if !key.starts_with("https://") {
            return Err("only public HTTPS font resources are materialized".to_owned());
        }
        let resource = remote::fetch(key, MAX_FONT_BYTES, remote::RequestMode::Cors)?;
        Self::record_resource(intake, &resource, m::RemoteResourceKind::Font);
        let len = resource.bytes.len() as u64;
        let Some((ext, hint)) = remote::font_container(resource.content_type.as_deref()) else {
            return Err("font response content type is not a supported font container".to_owned());
        };
        if format
            .as_deref()
            .is_some_and(|declared| !declared.eq_ignore_ascii_case(hint))
        {
            return Err("the declared font format does not match the response content type".into());
        }
        if resource.bytes.is_empty() || !dui_css::fonts::font_magic_matches(ext, &resource.bytes) {
            return Err("font bytes are empty or do not match their content type".to_owned());
        }
        if self.total_font_bytes + len > MAX_TOTAL_FONT_BYTES {
            return Err("project font assets exceed the bounded total size".to_owned());
        }
        self.total_font_bytes += len;
        Ok((
            format!("asset-{}.{ext}", resource.sha256),
            resource.sha256,
            len,
            resource.final_url,
        ))
    }

    fn remote_font_source(
        &mut self,
        intake: &mut FontIntake,
        raw: &str,
        base: Option<&url::Url>,
        format: Option<String>,
        location: &m::Location,
    ) -> Option<m::FontSource> {
        let url = match resolve_remote_url(raw, base) {
            Ok(url) => url,
            Err(reason) => {
                intake.diagnostics.push(diagnostic(
                    Some(location.clone()),
                    format!("{raw}: {reason}"),
                ));
                return None;
            }
        };
        let key = url.as_str().to_owned();
        let evidence = |asset: Option<String>,
                        sha256: Option<String>,
                        bytes: Option<u64>,
                        retrieved_url: Option<String>| {
            m::FontSource::External {
                url: key.clone(),
                format: format.clone(),
                tech: Vec::new(),
                asset,
                sha256,
                bytes,
                retrieved_url,
                license: None,
            }
        };
        if let Some(cached) = self.font_cache.get(&key) {
            return Some(
                cached
                    .clone()
                    .unwrap_or_else(|| evidence(None, None, None, None)),
            );
        }
        match self.fetch_remote_font(intake, &key, &format) {
            Ok((asset, digest, bytes, retrieved_url)) => {
                let source = evidence(Some(asset), Some(digest), Some(bytes), Some(retrieved_url));
                self.font_cache.insert(key, Some(source.clone()));
                Some(source)
            }
            Err(reason) => {
                intake.diagnostics.push(diagnostic(
                    Some(location.clone()),
                    format!("{key}: {reason}"),
                ));
                self.font_cache.insert(key.clone(), None);
                Some(evidence(None, None, None, None))
            }
        }
    }

    fn face(
        &mut self,
        intake: &mut FontIntake,
        base: &SheetBase,
        owner: &str,
        bytes_hash: &str,
        face: dui_css::fonts::FontFaceRule,
        evidence: &Option<m::FontFaceScreenEvidence>,
    ) {
        let Some(family) = face.descriptors.get("font-family").map(|raw| unquote(raw)) else {
            intake.diagnostics.push(diagnostic(
                Some(face.location.clone()),
                format!("{owner}: @font-face has no font-family"),
            ));
            return;
        };
        let mut sources = Vec::new();
        if let Some(src) = face.descriptors.get("src") {
            for entry in dui_css::fonts::parse_font_src(src) {
                let count = sources.len();
                self.source(
                    intake,
                    base,
                    &family,
                    &face.location,
                    &mut sources,
                    entry.clone(),
                );
                if let Some(source) = sources.get_mut(count..).and_then(<[_]>::first_mut) {
                    source.set_tech(entry.tech);
                }
            }
        }
        if sources.is_empty() {
            return;
        }
        sources.dedup();
        intake.faces.push(m::FontFace {
            id: format!("{owner}#font-face-{}", face.start),
            order: u32::try_from(intake.faces.len()).ok(),
            family,
            style: face.descriptors.get("font-style").cloned(),
            weight: face.descriptors.get("font-weight").cloned(),
            stretch: face.descriptors.get("font-stretch").cloned(),
            display: face.descriptors.get("font-display").cloned(),
            unicode_range: face.descriptors.get("unicode-range").cloned(),
            settings: m::FontFaceSettings::from_descriptors(|name| {
                face.descriptors.get(name).cloned()
            }),
            stylesheet: Some(owner.to_owned()),
            stylesheet_sha256: Some(bytes_hash.to_owned()),
            screen_evidence: evidence.clone(),
            sources,
            origin: m::Origin::Syntax,
            location: face.location,
        });
    }

    /// The archive source of one `src` entry, appended to `sources` when it can be named.
    fn source(
        &mut self,
        intake: &mut FontIntake,
        base: &SheetBase,
        family: &str,
        location: &m::Location,
        sources: &mut Vec<m::FontSource>,
        entry: dui_css::fonts::FontSrc,
    ) {
        let format = entry.format;
        let Some(url) = entry.url else {
            if let Some(name) = entry.local {
                sources.push(m::FontSource::Local { name });
            }
            return;
        };
        if url.starts_with("data:") {
            intake.diagnostics.push(diagnostic(
                Some(location.clone()),
                format!("{family}: embedded data font URLs are not extracted"),
            ));
            return;
        }
        match base {
            SheetBase::Remote(sheet_url) => {
                if let Some(source) =
                    self.remote_font_source(intake, &url, Some(sheet_url), format, location)
                {
                    sources.push(source);
                }
            }
            SheetBase::Local(base_site_path) => {
                if remote_url(&url) {
                    if let Some(source) =
                        self.remote_font_source(intake, &url, None, format, location)
                    {
                        sources.push(source);
                    }
                    return;
                }
                let Some(font_site) = normalize_relative(base_site_path, &url) else {
                    intake.diagnostics.push(diagnostic(
                        Some(location.clone()),
                        format!("{url}: font path escapes the HTML root or is not a file URL"),
                    ));
                    return;
                };
                let font_project = project_relative(self.site_prefix, &font_site);
                let Some(ext) = extension(&font_project) else {
                    intake.diagnostics.push(diagnostic(
                        Some(location.clone()),
                        format!(
                            "{font_project}: font extension is not woff2, woff, ttf, otf, ttc or otc"
                        ),
                    ));
                    return;
                };
                let Some(full) = safe_project_path(self.site_root, &font_site) else {
                    intake.diagnostics.push(diagnostic(
                        Some(location.clone()),
                        format!("{font_project}: font file is unavailable"),
                    ));
                    return;
                };
                match fs::read(&full) {
                    Ok(bytes) => {
                        let digest = sha256(&bytes);
                        if bytes.is_empty()
                            || bytes.len() as u64 > MAX_FONT_BYTES
                            || !dui_css::fonts::font_magic_matches(ext, &bytes)
                        {
                            intake.diagnostics.push(diagnostic(
                                Some(location.clone()),
                                format!(
                                    "{font_project}: font bytes are empty, oversized or do not match their extension"
                                ),
                            ));
                            return;
                        }
                        self.total_font_bytes += bytes.len() as u64;
                        if self.total_font_bytes > MAX_TOTAL_FONT_BYTES {
                            intake.diagnostics.push(diagnostic(
                                Some(location.clone()),
                                format!("{font_project}: project font assets exceed the bounded total size"),
                            ));
                            return;
                        }
                        sources.push(m::FontSource::Asset {
                            path: font_project,
                            asset: format!("asset-{digest}.{ext}"),
                            sha256: digest,
                            bytes: bytes.len() as u64,
                            format,
                            tech: Vec::new(),
                            license: None,
                        });
                    }
                    Err(error) => intake.diagnostics.push(diagnostic(
                        Some(location.clone()),
                        format!("{font_project}: {error}"),
                    )),
                }
            }
        }
    }
}

/// Collect font facts from the entry document's linked and inline stylesheets plus their
/// bounded `@import` closure. Local sheets read project files; remote stylesheets and remote
/// font URLs are fetched through the shared bounded intake, which replays its content-hash
/// cache offline. Anything that cannot be read or proven stays evidence with its reason.
pub(crate) fn intake(site_root: &Path, site_prefix: &str, dom: &Dom) -> FontIntake {
    let mut out = FontIntake::default();
    let mut context = ScanContext {
        site_root,
        site_prefix,
        seen_sheets: BTreeSet::new(),
        imported_sheets: 0,
        total_font_bytes: 0,
        font_cache: BTreeMap::new(),
    };
    for node in &dom.nodes {
        match node.tag.as_deref() {
            Some("link") => {
                let rel = node
                    .attrs
                    .get("rel")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if !rel
                    .split_ascii_whitespace()
                    .any(|part| part.eq_ignore_ascii_case("stylesheet"))
                {
                    continue;
                }
                let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                    continue;
                };
                if remote_url(href) {
                    match resolve_remote_url(href, None) {
                        Ok(url) => {
                            let absolute = url.as_str().to_owned();
                            if !out.external_stylesheets.contains(&absolute) {
                                out.external_stylesheets.push(absolute);
                            }
                            context.scan_remote_sheet(
                                &mut out,
                                &url,
                                0,
                                Some(owner_evidence(node)),
                                false,
                                &node.location,
                            );
                        }
                        Err(reason) => {
                            if !out.external_stylesheets.contains(&href.to_owned()) {
                                out.external_stylesheets.push(href.to_owned());
                            }
                            out.diagnostics.push(diagnostic(
                                Some(node.location.clone()),
                                format!("{href}: {reason}"),
                            ));
                        }
                    }
                    continue;
                }
                let Some(site_path) = normalize_relative(&dom.site_path, href) else {
                    continue;
                };
                let project_path = project_relative(site_prefix, &site_path);
                let Some(full) = safe_project_path(site_root, &site_path) else {
                    out.diagnostics.push(diagnostic(
                        Some(node.location.clone()),
                        format!("{project_path}: linked stylesheet is unavailable"),
                    ));
                    continue;
                };
                match fs::read(&full) {
                    Ok(bytes) => match String::from_utf8(bytes.clone()) {
                        Ok(src) => context.scan_sheet(
                            &mut out,
                            LocalSheet {
                                site_path: &site_path,
                                project_path: &project_path,
                                src,
                                bytes_hash: sha256(&bytes),
                                depth: 0,
                                evidence: Some(owner_evidence(node)),
                                counts_toward_import_bound: false,
                            },
                        ),
                        Err(_) => out.diagnostics.push(diagnostic(
                            Some(node.location.clone()),
                            format!("{project_path}: linked stylesheet is not UTF-8"),
                        )),
                    },
                    Err(error) => out.diagnostics.push(diagnostic(
                        Some(node.location.clone()),
                        format!("{project_path}: {error}"),
                    )),
                }
            }
            Some("style") => {
                let Some((start, end)) = node.raw_text_range else {
                    continue;
                };
                if end <= start {
                    continue;
                }
                let src = mask_except_range(&dom.src, start, end);
                context.scan_one_text(
                    &mut out,
                    &SheetBase::Local(dom.site_path.clone()),
                    &dom.path,
                    &dom.path,
                    src,
                    sha256(&dom.src.as_bytes()[start..end]),
                    0,
                    Some(owner_evidence(node)),
                );
            }
            _ => {}
        }
    }
    out.faces.sort_by(|a, b| a.id.cmp(&b.id));
    out.external_stylesheets.sort();
    out.external_stylesheets.dedup();
    for imports in out.imports.values_mut() {
        imports.sort();
        imports.dedup();
    }
    out
}
