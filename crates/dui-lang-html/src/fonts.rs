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
    dom::{Dom, DomNode},
    external_styles::listed_external_url,
    media_assets::{read_asset, sha256},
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

impl FontIntake {
    fn external_stylesheet(&mut self, url: &str) {
        if let Some(url) = listed_external_url(url)
            && !self.external_stylesheets.contains(&url)
        {
            self.external_stylesheets.push(url);
        }
    }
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

fn owner_evidence(node: &DomNode) -> m::FontFaceScreenEvidence {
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

/// The names and the origin of a sheet whose text is scanned.
struct ScannedSheet<'a> {
    base: SheetBase,
    project_path: &'a str,
    owner: &'a str,
    bytes_hash: String,
    depth: usize,
    evidence: Option<m::FontFaceScreenEvidence>,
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
            &ScannedSheet {
                base: SheetBase::Local(sheet.site_path.to_owned()),
                project_path: sheet.project_path,
                owner: sheet.project_path,
                bytes_hash: sheet.bytes_hash,
                depth: sheet.depth,
                evidence: sheet.evidence,
            },
            sheet.src,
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
            &ScannedSheet {
                base: SheetBase::Remote(base),
                project_path: &surrogate,
                owner: &key,
                bytes_hash: resource.sha256.clone(),
                depth,
                evidence,
            },
            src,
        );
    }

    fn scan_one_text(&mut self, intake: &mut FontIntake, sheet: &ScannedSheet<'_>, src: String) {
        let project_path = sheet.project_path;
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
            .or_insert(sheet.bytes_hash.clone());
        let scan = dui_css::fonts::scan_fonts(&file);
        for import in &scan.imports {
            self.import(intake, sheet, import);
        }
        for face in scan.faces {
            self.face(intake, sheet, face);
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
                    stylesheet: Some(sheet.owner.to_owned()),
                    location: rule.location,
                }
            }));
    }

    /// Scan the sheet that an `@import` names, relative to the sheet that holds the rule.
    fn import(
        &mut self,
        intake: &mut FontIntake,
        sheet: &ScannedSheet<'_>,
        import: &dui_css::fonts::StylesheetImport,
    ) {
        let imported = if import.url.starts_with("data:") {
            Err(format!(
                "{}: embedded stylesheet imports are not extracted",
                import.url
            ))
        } else {
            match &sheet.base {
                SheetBase::Local(site_path) if !remote_url(&import.url) => {
                    self.import_local(intake, sheet, site_path, import)
                }
                SheetBase::Local(_) => resolve_remote_url(&import.url, None)
                    .inspect(|url| intake.external_stylesheet(url.as_str()))
                    .map(|url| self.import_remote(intake, sheet, &url, import))
                    .map_err(|reason| format!("{}: {reason}", import.url)),
                SheetBase::Remote(base) => resolve_remote_url(&import.url, Some(base))
                    .map(|url| self.import_remote(intake, sheet, &url, import))
                    .map_err(|reason| format!("{}: {reason}", import.url)),
            }
        };
        if let Err(message) = imported {
            intake
                .diagnostics
                .push(diagnostic(Some(import.location.clone()), message));
        }
    }

    fn import_remote(
        &mut self,
        intake: &mut FontIntake,
        sheet: &ScannedSheet<'_>,
        url: &url::Url,
        import: &dui_css::fonts::StylesheetImport,
    ) {
        self.scan_remote_sheet(
            intake,
            url,
            sheet.depth + 1,
            imported_evidence(&sheet.evidence),
            true,
            &import.location,
        );
    }

    fn import_local(
        &mut self,
        intake: &mut FontIntake,
        sheet: &ScannedSheet<'_>,
        base_site_path: &str,
        import: &dui_css::fonts::StylesheetImport,
    ) -> Result<(), String> {
        let Some(site_path) = normalize_relative(base_site_path, &import.url) else {
            return Err(format!(
                "{}: imported stylesheet escapes the HTML root",
                import.url
            ));
        };
        let project_path = project_relative(self.site_prefix, &site_path);
        intake
            .imports
            .entry(sheet.project_path.to_owned())
            .or_default()
            .push(project_path.clone());
        let (src, bytes_hash) = self.read_sheet(&site_path, &project_path, "imported")?;
        self.scan_sheet(
            intake,
            LocalSheet {
                site_path: &site_path,
                project_path: &project_path,
                src,
                bytes_hash,
                depth: sheet.depth + 1,
                evidence: imported_evidence(&sheet.evidence),
                counts_toward_import_bound: true,
            },
        );
        Ok(())
    }

    /// The text and the content hash of a stylesheet in the project.
    fn read_sheet(
        &self,
        site_path: &str,
        project_path: &str,
        relation: &str,
    ) -> Result<(String, String), String> {
        let Some(full) = safe_project_path(self.site_root, site_path) else {
            return Err(format!(
                "{project_path}: {relation} stylesheet is unavailable"
            ));
        };
        let bytes = fs::read(&full).map_err(|error| format!("{project_path}: {error}"))?;
        let bytes_hash = sha256(&bytes);
        let src = String::from_utf8(bytes)
            .map_err(|_| format!("{project_path}: {relation} stylesheet is not UTF-8"))?;
        Ok((src, bytes_hash))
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
        sheet: &ScannedSheet<'_>,
        face: dui_css::fonts::FontFaceRule,
    ) {
        let owner = sheet.owner;
        let Some(family) = face.descriptors.get("font-family").map(|raw| unquote(raw)) else {
            intake.diagnostics.push(diagnostic(
                Some(face.location.clone()),
                format!("{owner}: @font-face has no font-family"),
            ));
            return;
        };
        let mut sources = Vec::new();
        if let Some(src) = face.descriptors.get("src") {
            for mut entry in dui_css::fonts::parse_font_src(src) {
                let tech = std::mem::take(&mut entry.tech);
                match self.source(intake, &sheet.base, &family, &face.location, entry) {
                    Ok(Some(mut source)) => {
                        source.set_tech(tech);
                        sources.push(source);
                    }
                    Ok(None) => {}
                    Err(message) => intake
                        .diagnostics
                        .push(diagnostic(Some(face.location.clone()), message)),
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
            stylesheet_sha256: Some(sheet.bytes_hash.clone()),
            screen_evidence: sheet.evidence.clone(),
            sources,
            origin: m::Origin::Syntax,
            location: face.location,
        });
    }

    /// The archive source of one `src` entry, when it can be named.
    fn source(
        &mut self,
        intake: &mut FontIntake,
        base: &SheetBase,
        family: &str,
        location: &m::Location,
        entry: dui_css::fonts::FontSrc,
    ) -> Result<Option<m::FontSource>, String> {
        let format = entry.format;
        let Some(url) = entry.url else {
            return Ok(entry.local.map(|name| m::FontSource::Local { name }));
        };
        if url.starts_with("data:") {
            return Err(format!(
                "{family}: embedded data font URLs are not extracted"
            ));
        }
        match base {
            SheetBase::Remote(sheet_url) => {
                Ok(self.remote_font_source(intake, &url, Some(sheet_url), format, location))
            }
            SheetBase::Local(_) if remote_url(&url) => {
                Ok(self.remote_font_source(intake, &url, None, format, location))
            }
            SheetBase::Local(base_site_path) => self
                .local_font_source(base_site_path, &url, format)
                .map(Some),
        }
    }

    fn local_font_source(
        &mut self,
        base_site_path: &str,
        url: &str,
        format: Option<String>,
    ) -> Result<m::FontSource, String> {
        let Some(font_site) = normalize_relative(base_site_path, url) else {
            return Err(format!(
                "{url}: font path escapes the HTML root or is not a file URL"
            ));
        };
        let path = project_relative(self.site_prefix, &font_site);
        let Some(ext) = extension(&path) else {
            return Err(format!(
                "{path}: font extension is not woff2, woff, ttf, otf, ttc or otc"
            ));
        };
        let Some(full) = safe_project_path(self.site_root, &font_site) else {
            return Err(format!("{path}: font file is unavailable"));
        };
        let Some(bytes) = read_asset(&full, MAX_FONT_BYTES)
            .map_err(|error| format!("{path}: {error}"))?
            .filter(|bytes| dui_css::fonts::font_magic_matches(ext, bytes))
        else {
            return Err(format!(
                "{path}: font bytes are empty, oversized or do not match their extension"
            ));
        };
        let len = bytes.len() as u64;
        self.total_font_bytes += len;
        if self.total_font_bytes > MAX_TOTAL_FONT_BYTES {
            return Err(format!(
                "{path}: project font assets exceed the bounded total size"
            ));
        }
        let digest = sha256(&bytes);
        Ok(m::FontSource::Asset {
            path,
            asset: format!("asset-{digest}.{ext}"),
            sha256: digest,
            bytes: len,
            format,
            tech: Vec::new(),
            license: None,
        })
    }

    /// Scan the sheet of a `<link rel="stylesheet">` element.
    fn scan_linked_sheet(
        &mut self,
        intake: &mut FontIntake,
        dom: &Dom,
        node: &DomNode,
        href: &str,
    ) -> Result<(), String> {
        if remote_url(href) {
            let url = resolve_remote_url(href, None).map_err(|reason| {
                intake.external_stylesheet(href);
                format!("{href}: {reason}")
            })?;
            intake.external_stylesheet(url.as_str());
            self.scan_remote_sheet(
                intake,
                &url,
                0,
                Some(owner_evidence(node)),
                false,
                &node.location,
            );
            return Ok(());
        }
        let Some(site_path) = normalize_relative(&dom.site_path, href) else {
            return Ok(());
        };
        let project_path = project_relative(self.site_prefix, &site_path);
        let (src, bytes_hash) = self.read_sheet(&site_path, &project_path, "linked")?;
        self.scan_sheet(
            intake,
            LocalSheet {
                site_path: &site_path,
                project_path: &project_path,
                src,
                bytes_hash,
                depth: 0,
                evidence: Some(owner_evidence(node)),
                counts_toward_import_bound: false,
            },
        );
        Ok(())
    }

    /// Scan the text of a `<style>` element at its place in the document.
    fn scan_inline_sheet(&mut self, intake: &mut FontIntake, dom: &Dom, node: &DomNode) {
        let Some((start, end)) = node.raw_text_range else {
            return;
        };
        if end <= start {
            return;
        }
        self.scan_one_text(
            intake,
            &ScannedSheet {
                base: SheetBase::Local(dom.site_path.clone()),
                project_path: &dom.path,
                owner: &dom.path,
                bytes_hash: sha256(&dom.src.as_bytes()[start..end]),
                depth: 0,
                evidence: Some(owner_evidence(node)),
            },
            mask_except_range(&dom.src, start, end),
        );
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
            Some("link") if node.links_stylesheet() => {
                let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                    continue;
                };
                if let Err(message) = context.scan_linked_sheet(&mut out, dom, node, href) {
                    out.diagnostics
                        .push(diagnostic(Some(node.location.clone()), message));
                }
            }
            Some("style") => context.scan_inline_sheet(&mut out, dom, node),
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
