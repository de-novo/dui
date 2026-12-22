//! First-party, reusable browserless HTML intake.
//!
//! The public entry points extract a schema-v1 source model from ordinary static HTML without
//! executing scripts, starting a server, or opening a browser. Framework integrations should call
//! this crate instead of duplicating HTML parsing in Next/Vue/Astro adapters.

use dui_core::served_content::{StylesheetResponseDecision, stylesheet_response_decision};
use dui_core::{html_parser, source_model as m};
use dui_css::properties::direct;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use tree_sitter::Parser;

mod declared;
mod directory;
mod fonts;
mod scripts;

/// A local image or media file materialized for an archive. `path` is project-relative source
/// evidence; `asset` is the content-addressed archive name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MediaAsset {
    pub path: String,
    pub asset: String,
    pub sha256: String,
    pub bytes: u64,
}

/// Extraction result. The model is self-contained schema-v1 JSON; assets must be copied beside it
/// by the caller when an archive is written.
#[derive(Clone, Debug)]
pub struct Extraction {
    pub model: m::SourceModel,
    pub assets: Vec<MediaAsset>,
}

/// Select the conventional static HTML entry, currently only an unambiguous root `index.html`.
pub fn conventional_entry(project: &Path) -> Option<PathBuf> {
    let entry = project.join("index.html");
    entry.is_file().then_some(PathBuf::from("index.html"))
}

#[derive(Clone, Debug)]
struct DomNode {
    children: Vec<usize>,
    tag: Option<String>,
    attrs: BTreeMap<String, Value>,
    text: Option<String>,
    raw_text_range: Option<(usize, usize)>,
    location: m::Location,
    occurrence: usize,
}

impl DomNode {
    fn offset_key(&self) -> String {
        match self.occurrence {
            0 => self.location.start.to_string(),
            n => format!("{}~{n}", self.location.start),
        }
    }
}

struct Dom {
    recovery: html_parser::HtmlRecovery,
    document_mode: dui_core::html_parser::HtmlDocumentMode,
    path: String,
    site_path: String,
    src: String,
    nodes: Vec<DomNode>,
}

struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(src: &str) -> Self {
        let mut starts = vec![0];
        for (index, byte) in src.bytes().enumerate() {
            if byte == b'\n' {
                starts.push(index + 1);
            }
        }
        Self { starts }
    }

    fn location(&self, path: &str, src: &str, start: usize, end: usize) -> m::Location {
        let start = start.min(src.len());
        let end = end.min(src.len());
        let line_idx = self
            .starts
            .partition_point(|&offset| offset <= start)
            .saturating_sub(1);
        let line_start = self.starts[line_idx];
        let column = src[line_start..start].chars().count() as u32 + 1;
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
fn parse_html(path: &str, src: String) -> Result<Dom, String> {
    parse_html_in_site(path, path, src)
}

fn parse_html_in_site(path: &str, site_path: &str, src: String) -> Result<Dom, String> {
    let (parsed, recovery) = html_parser::parse_with_recovery(&src);
    let document_mode = parsed.document_mode;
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
        path: path.into(),
        site_path: site_path.into(),
        src,
        nodes,
    })
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn normalize_relative(base_file: &str, target: &str) -> Option<String> {
    let target = target.split(['?', '#']).next()?.trim();
    if target.is_empty()
        || target.starts_with("//")
        || target.starts_with("data:")
        || target.contains("://")
        || target.starts_with("mailto:")
        || target.starts_with("tel:")
    {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if target.starts_with('/') {
        // Static project roots treat a leading slash as the project root.
    } else {
        let mut base: Vec<_> = base_file.split('/').collect();
        base.pop();
        parts = base.into_iter().map(str::to_owned).collect();
    }
    for part in target.trim_start_matches('/').split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part if !part.contains('\\') => parts.push(part.into()),
            _ => return None,
        }
    }
    if parts.is_empty() || target.ends_with('/') {
        parts.push("index.html".into());
    }
    (!parts.is_empty()).then_some(parts.join("/"))
}

fn route_for_file(path: &str) -> String {
    if path == "index.html" {
        "/".into()
    } else if let Some(stripped) = path.strip_suffix("/index.html") {
        format!("/{stripped}/")
    } else {
        format!("/{path}")
    }
}

fn file_for_route(route: &str) -> Option<String> {
    let clean = route.split(['?', '#']).next()?.trim_start_matches('/');
    if clean.is_empty() {
        return Some("index.html".into());
    }
    if clean.ends_with('/') {
        return Some(format!("{clean}index.html"));
    }
    if clean.ends_with(".html") || clean.ends_with(".htm") {
        return Some(clean.into());
    }
    None
}

fn safe_project_path(project: &Path, relative: &str) -> Option<PathBuf> {
    if relative.starts_with('/')
        || relative.contains('\\')
        || relative
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let root = project.canonicalize().ok()?;
    let path = root.join(relative).canonicalize().ok()?;
    (path.starts_with(root) && path.is_file()).then_some(path)
}

fn literal(value: &Value) -> m::Expr {
    m::Expr::Literal {
        value: value.clone(),
    }
}

fn image_extension(path: &str) -> Option<&'static str> {
    Some(
        match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "png" => "png",
            "jpg" | "jpeg" => "jpg",
            "gif" => "gif",
            "webp" => "webp",
            "avif" => "avif",
            "svg" => "svg",
            _ => return None,
        },
    )
}

fn project_relative(site_prefix: &str, site_rel: &str) -> String {
    if site_prefix.is_empty() {
        site_rel.to_owned()
    } else {
        format!("{site_prefix}/{site_rel}")
    }
}

fn resolve_html_link(site_root: &Path, base_site_file: &str, href: &str) -> Option<String> {
    let file = normalize_relative(base_site_file, href)?;
    if file_for_route(&route_for_file(&file)).is_some() {
        return Some(file);
    }
    let last = file.rsplit('/').next().unwrap_or_default();
    if !last.contains('.') {
        for candidate in [
            format!("{file}/index.html"),
            format!("{file}.html"),
            format!("{file}.htm"),
        ] {
            if safe_project_path(site_root, &candidate).is_some() {
                return Some(candidate);
            }
        }
    }
    None
}

fn asset_for(
    site_root: &Path,
    site_prefix: &str,
    html_site_file: &str,
    src: &str,
    assets: &mut BTreeMap<String, MediaAsset>,
    diagnostics: &mut Vec<m::Diagnostic>,
    location: m::Location,
) -> Option<String> {
    let relative = normalize_relative(html_site_file, src)?;
    let project_path = project_relative(site_prefix, &relative);
    if let Some(asset) = assets.get(&project_path) {
        return Some(asset.asset.clone());
    }
    let Some(full) = safe_project_path(site_root, &relative) else {
        diagnostics.push(m::Diagnostic {
            code: "missing-image".into(),
            message: format!("local image `{src}` could not be resolved inside the project"),
            location: Some(location),
        });
        return None;
    };
    let extension = image_extension(&relative)?;
    let bytes = fs::read(&full).ok()?;
    if bytes.is_empty() || bytes.len() > 8 * 1024 * 1024 {
        diagnostics.push(m::Diagnostic {
            code: "unbounded-image".into(),
            message: format!("local image `{src}` is empty or exceeds the bounded extraction size"),
            location: Some(location),
        });
        return None;
    }
    if !image_magic_matches(extension, &bytes) {
        diagnostics.push(m::Diagnostic {
            code: "invalid-image".into(),
            message: format!("local image `{src}` does not match `{extension}` header bytes"),
            location: Some(location),
        });
        return None;
    }
    let sha256 = sha256(&bytes);
    let asset = format!("asset-{sha256}.{extension}");
    assets.insert(
        project_path.clone(),
        MediaAsset {
            path: project_path,
            asset: asset.clone(),
            sha256,
            bytes: bytes.len() as u64,
        },
    );
    Some(asset)
}

fn image_magic_matches(ext: &str, bytes: &[u8]) -> bool {
    match ext {
        "png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
        "jpg" => bytes.starts_with(&[0xff, 0xd8, 0xff]),
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "webp" => bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP",
        "avif" => bytes.len() >= 12 && bytes[4..12].starts_with(b"ftypavif"),
        "svg" => {
            let trimmed = bytes
                .iter()
                .position(|b| !b.is_ascii_whitespace())
                .map(|i| &bytes[i..])
                .unwrap_or(&[]);
            trimmed.starts_with(b"<svg") || trimmed.starts_with(b"<?xml")
        }
        _ => false,
    }
}

fn element_children(dom: &Dom, index: usize) -> Vec<usize> {
    dom.nodes[index].children.clone()
}

fn find_first(dom: &Dom, tag: &str) -> Option<usize> {
    dom.nodes
        .iter()
        .position(|node| node.tag.as_deref() == Some(tag))
}

fn element_text_attr(dom: &Dom, index: usize, name: &str) -> Option<String> {
    dom.nodes[index]
        .attrs
        .get(name)?
        .as_str()
        .map(str::to_owned)
}

fn slug(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').chars().take(48).collect()
}

fn inline_style_declarations(
    inline: &str,
    location: &m::Location,
    drops: &mut Vec<m::Diagnostic>,
) -> (
    Vec<m::StyleDeclaration>,
    Vec<m::UnresolvedStyle>,
    Vec<m::UnmodeledStyle>,
) {
    let mut style = Vec::new();
    let mut unsupported = Vec::new();
    let mut unmodeled = Vec::new();
    let mut background_input = dui_css::cascade::BackgroundInput::default();
    let mut mask_input = dui_css::mask::MaskInput::default();
    for piece in dui_css::split_declarations(inline) {
        let piece = piece.trim();
        let Some((name, value)) = piece.split_once(':') else {
            continue;
        };
        let Some(name) = dui_css::supports::declaration_property_name(name.trim()) else {
            continue;
        };
        let raw_value = value.trim();
        let (value_without_importance, importance) =
            dui_css::syntax::split_declaration_importance(raw_value);
        let value = if importance == Some(true) {
            value_without_importance
        } else {
            raw_value
        };
        if dui_css::legacy::invalid_declaration(&name, value) {
            continue;
        }
        background_input.push(&name, value);
        mask_input.push_with_importance(&name, value, importance == Some(true));
    }
    let has_background_input = background_input.present();
    let mut background_values =
        has_background_input.then(|| dui_css::cascade::compose_background(&background_input));
    // Mask longhands compose into one value, as the background longhands do.
    let has_mask_input = mask_input.present();
    let mut mask_value = has_mask_input.then(|| mask_input.inline_value());
    for piece in dui_css::split_declarations(inline) {
        let piece = piece.trim();
        if piece.is_empty() {
            continue;
        }
        let Some((name, value)) = piece.split_once(':') else {
            unsupported.push(m::UnresolvedStyle {
                css_property: None,
                syntax: m::StyleSyntax::Inline,
                text: format!("{piece};"),
                reason: "Malformed inline CSS declaration".into(),
                location: location.clone(),
            });
            continue;
        };
        let raw_name = name.trim();
        let Some(name) = dui_css::supports::declaration_property_name(raw_name) else {
            continue;
        };
        let raw_value = value.trim();
        let (value_without_importance, importance) =
            dui_css::syntax::split_declaration_importance(raw_value);
        let important = importance == Some(true);
        let value = if important {
            value_without_importance.to_owned()
        } else {
            raw_value.to_owned()
        };
        if dui_css::legacy::invalid_declaration(&name, &value) {
            // The drop is correct per CSS Syntax 3 §5.3, but it is never silent.
            drops.push(dui_css::invalid_css_declaration_diagnostic(
                &name,
                &value,
                location.clone(),
            ));
            continue;
        }
        let from = m::StyleSource {
            syntax: m::StyleSyntax::Inline,
            text: format!("{name}: {raw_value};"),
            location: location.clone(),
        };
        let declaration = dui_css::expand_declaration(&name, &value, important, from);
        let shared_background =
            has_background_input && dui_css::cascade::background_input_property(&name);
        let shared_mask = has_mask_input && dui_css::mask::input_property(&name);
        let mut emitted = false;
        for longhand in declaration
            .longhands
            .iter()
            .chain(declaration.omitted_longhand_resets.iter())
        {
            if dui_css::motion::CSS_PROPERTIES.contains(&longhand.css_property.as_str()) {
                dui_css::motion::record_inline(
                    &mut unmodeled,
                    &mut unsupported,
                    &longhand.css_property,
                    &declaration.from.text,
                    location,
                );
                emitted = true;
                continue;
            }
            // A property that holds several model values, written itself or reset by a
            // shorthand such as `font`, keeps its place in the order of the declarations.
            let written = if name == longhand.css_property {
                Some(value.as_str())
            } else if let m::StyleValue::Keyword { value } = &longhand.value {
                Some(value.as_str())
            } else {
                None
            };
            if let Some(parts) =
                written.and_then(|written| dui_css::simple::split(&longhand.css_property, written))
            {
                emitted = true;
                style.extend(
                    parts
                        .into_iter()
                        .map(|(property, value)| m::StyleDeclaration {
                            important: importance,
                            property,
                            value,
                            when: None,
                            provenance: None,
                            cascade: None,
                            font_size_evidence: None,
                            from: declaration.from.clone(),
                        }),
                );
                continue;
            }
            for property in model_properties(&longhand.css_property, &longhand.value) {
                if shared_background
                    && dui_css::cascade::background_composed_model_property(property)
                    || shared_mask && property == m::StyleProperty::MaskLayers
                {
                    continue;
                }
                emitted = true;
                // One CSS declaration can hold several model values, such as the axes of
                // `transform-origin`. Nothing competes here, so each takes its own part.
                let part = matches!(longhand.value, m::StyleValue::Unresolved { .. })
                    .then(|| dui_css::value::shorthand(&longhand.css_property, &value))
                    .flatten()
                    .and_then(|parts| {
                        parts
                            .into_iter()
                            .find(|(part, _)| *part == property)
                            .map(|(_, value)| value)
                    })
                    .or_else(|| {
                        dui_css::corner_radius::inline_value(
                            &longhand.css_property,
                            property,
                            &longhand.value,
                        )
                    });
                let value = if let Some(part) = part {
                    part
                } else if dui_core::source_model::accepts_style_value(property, &longhand.value) {
                    longhand.value.clone()
                } else if let Some(weight) = named_weight(property, &longhand.value) {
                    weight
                } else if let Some(value) =
                    css_wide_value(&longhand.css_property, property, &longhand.value)
                {
                    value
                } else {
                    m::StyleValue::Unresolved {
                        text: longhand_text(&longhand.value),
                        reason: "CSS value has no neutral typed representation for this property"
                            .into(),
                        refinement: None,
                    }
                };
                style.push(m::StyleDeclaration {
                    important: importance,
                    property,
                    value,
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: declaration.from.clone(),
                });
            }
        }
        if shared_background {
            emitted = true;
            if let Some(values) = background_values.take() {
                for (property, value) in values {
                    style.push(m::StyleDeclaration {
                        important: importance,
                        property,
                        value,
                        when: None,
                        provenance: None,
                        cascade: None,
                        font_size_evidence: None,
                        from: declaration.from.clone(),
                    });
                }
            }
        }
        if shared_mask {
            emitted = true;
            if let Some((value, importance)) = mask_value.take() {
                style.push(m::StyleDeclaration {
                    important: importance,
                    property: m::StyleProperty::MaskLayers,
                    value,
                    when: None,
                    provenance: None,
                    cascade: None,
                    font_size_evidence: None,
                    from: declaration.from.clone(),
                });
            }
        }
        if let Some(property) = dui_css::properties::composition_input(&name)
            && !style
                .iter()
                .any(|entry| entry.property == property && entry.from == declaration.from)
        {
            emitted = true;
            style.push(m::StyleDeclaration {
                important: importance,
                property,
                value: m::StyleValue::Unresolved {
                    text: value.clone(),
                    reason: dui_css::syntax::INLINE_COMPOSITION_REASON.into(),
                    refinement: None,
                },
                when: None,
                provenance: None,
                cascade: None,
                font_size_evidence: None,
                from: declaration.from.clone(),
            });
        }
        if !emitted && !name.starts_with("--") {
            let effect = dui_css::property_effects::classify(&name);
            let text = format!("{name}: {value};");
            unmodeled.push(m::UnmodeledStyle {
                substituted_value: None,
                css_property: name.clone(),
                syntax: m::StyleSyntax::Inline,
                text: text.clone(),
                affects_paint: effect.affects_paint,
                affects_layout: effect.affects_layout,
                location: location.clone(),
            });
            if effect.degrades() {
                unsupported.push(m::UnresolvedStyle {
                    css_property: Some(name.clone()),
                    syntax: m::StyleSyntax::Inline,
                    text,
                    reason: format!("unmodeled property {name}"),
                    location: location.clone(),
                });
            }
        }
    }
    (style, unsupported, unmodeled)
}

const CASCADE_REASON: &str = "Cannot prove the winning built CSS cascade";

fn longhand_text(value: &m::StyleValue) -> String {
    match value {
        m::StyleValue::Unresolved { text, .. } => text.clone(),
        m::StyleValue::Keyword { value } => value.clone(),
        m::StyleValue::Color { value, .. } => value.clone(),
        m::StyleValue::Number { value } => value.to_string(),
        m::StyleValue::Length { value, unit } => format!("{value}{}", length_unit_text(*unit)),
        _ => "CSS value".into(),
    }
}

fn length_unit_text(unit: m::LengthUnit) -> &'static str {
    match unit {
        m::LengthUnit::Px => "px",
        m::LengthUnit::Dp => "dp",
        m::LengthUnit::Sp => "sp",
        m::LengthUnit::Rem => "rem",
        m::LengthUnit::Em => "em",
        m::LengthUnit::Ch => "ch",
        m::LengthUnit::Ex => "ex",
        m::LengthUnit::Cap => "cap",
        m::LengthUnit::Ic => "ic",
        m::LengthUnit::Lh => "lh",
        m::LengthUnit::Rlh => "rlh",
        m::LengthUnit::Rex => "rex",
        m::LengthUnit::Rch => "rch",
        m::LengthUnit::Rcap => "rcap",
        m::LengthUnit::Ric => "ric",
        m::LengthUnit::Percent => "%",
        m::LengthUnit::Vw => "vw",
        m::LengthUnit::Vh => "vh",
        m::LengthUnit::Svw => "svw",
        m::LengthUnit::Svh => "svh",
        m::LengthUnit::Lvw => "lvw",
        m::LengthUnit::Lvh => "lvh",
        m::LengthUnit::Dvw => "dvw",
        m::LengthUnit::Dvh => "dvh",
        m::LengthUnit::Vmin => "vmin",
        m::LengthUnit::Vmax => "vmax",
        m::LengthUnit::Cqw => "cqw",
        m::LengthUnit::Cqh => "cqh",
        m::LengthUnit::Cqi => "cqi",
        m::LengthUnit::Cqb => "cqb",
        m::LengthUnit::Cqmin => "cqmin",
        m::LengthUnit::Cqmax => "cqmax",
        m::LengthUnit::Pt => "pt",
    }
}

/// The number of the weight names the `font` shorthand writes (CSS Fonts 4 §2.2).
fn named_weight(property: m::StyleProperty, value: &m::StyleValue) -> Option<m::StyleValue> {
    let m::StyleValue::Keyword { value } = value else {
        return None;
    };
    let value = match value.as_str() {
        "normal" => 400.0,
        "bold" => 700.0,
        _ => return None,
    };
    (property == m::StyleProperty::FontWeight).then_some(m::StyleValue::Number { value })
}

/// `initial` as the initial value of the property's definition and `unset` as `inherit` or
/// that initial value (CSS Cascade 5 §7.3), where the model has no keyword for them.
fn css_wide_value(
    css_property: &str,
    property: m::StyleProperty,
    value: &m::StyleValue,
) -> Option<m::StyleValue> {
    let m::StyleValue::Keyword { value } = value else {
        return None;
    };
    let facts = dui_css::property_values::facts(css_property)?;
    let value = match value.as_str() {
        "unset" if facts.inherited == "yes" => m::StyleValue::Keyword {
            value: "inherit".into(),
        },
        "initial" | "unset" => {
            let value = dui_css::cascade::typed_value(css_property, &facts.initial);
            named_weight(property, &value).unwrap_or(value)
        }
        _ => return None,
    };
    dui_core::source_model::accepts_style_value(property, &value).then_some(value)
}

fn model_properties(css_property: &str, value: &m::StyleValue) -> Vec<m::StyleProperty> {
    use m::StyleProperty as P;
    if css_property == "grid-template-columns" {
        return dui_css::properties::projected(css_property, value);
    }
    if let Some(radii) = dui_css::corner_radius::inline_properties(css_property) {
        return radii.to_vec();
    }
    let mut out: Vec<P> = direct()
        .filter_map(|(name, property)| (name == css_property).then_some(property))
        .collect();
    match css_property {
        "overflow" => out.extend([P::OverflowX, P::OverflowY]),
        "padding-left" => out.push(P::PaddingStart),
        "padding-right" => out.push(P::PaddingEnd),
        "padding-block-start" => out.push(P::PaddingTop),
        "padding-block-end" => out.push(P::PaddingBottom),
        "margin-left" => out.push(P::MarginStart),
        "margin-right" => out.push(P::MarginEnd),
        "margin-block-start" => out.push(P::MarginTop),
        "margin-block-end" => out.push(P::MarginBottom),
        "inline-size" => out.push(P::Width),
        "block-size" => out.push(P::Height),
        "min-inline-size" => out.push(P::MinWidth),
        "min-block-size" => out.push(P::MinHeight),
        "max-inline-size" => out.push(P::MaxWidth),
        "max-block-size" => out.push(P::MaxHeight),
        "overflow-inline" => out.push(P::OverflowX),
        "overflow-block" => out.push(P::OverflowY),
        _ => {}
    }
    out.sort();
    out.dedup();
    out
}

fn subject_could_match(rule: &m::BuiltCssRule, dom: &Dom, index: usize) -> bool {
    let Some(subject) = rule.selector_ast.compounds.last() else {
        return true;
    };
    let node = &dom.nodes[index];
    let tag = node.tag.as_deref().unwrap_or_default();
    if subject
        .pseudo_classes
        .iter()
        .any(|pseudo| pseudo.name == "root")
        && tag != "html"
    {
        return false;
    }
    if let Some(selector_tag) = &subject.tag
        && !selector_tag.eq_ignore_ascii_case(tag)
    {
        return false;
    }
    let class_text = node
        .attrs
        .get("class")
        .and_then(Value::as_str)
        .unwrap_or("");
    let classes: BTreeSet<&str> = class_text.split_ascii_whitespace().collect();
    if subject
        .classes
        .iter()
        .any(|class| !classes.contains(class.as_str()))
    {
        return false;
    }
    let id = node.attrs.get("id").and_then(Value::as_str).unwrap_or("");
    subject.ids.iter().all(|wanted| wanted == id)
}

struct Build<'a> {
    site_root: &'a Path,
    site_prefix: &'a str,
    dom: &'a Dom,
    cascade: Option<&'a m::BuiltCssCascade>,
    candidate_set_id: &'a str,
    assets: &'a mut BTreeMap<String, MediaAsset>,
    diagnostics: &'a mut Vec<m::Diagnostic>,
    edges: Vec<m::Edge>,
    overlay_screens: Vec<(usize, String, String)>,
    skip_dialogs: BTreeSet<usize>,
    overlay_mode: bool,
    script_facts: scripts::ScriptFacts,
}

impl Build<'_> {
    fn style(&self, index: usize) -> (Vec<m::StyleDeclaration>, Vec<m::UnresolvedStyle>) {
        let Some(table) = self.cascade else {
            return (vec![], vec![]);
        };
        let mut style = Vec::new();
        let mut seen = BTreeSet::new();
        for rule in &table.rules {
            if !subject_could_match(rule, self.dom, index) {
                continue;
            }
            for declaration in &rule.declarations {
                for longhand in declaration
                    .longhands
                    .iter()
                    .chain(declaration.omitted_longhand_resets.iter())
                {
                    for property in model_properties(&longhand.css_property, &longhand.value) {
                        if !seen.insert((longhand.css_property.clone(), property)) {
                            continue;
                        }
                        style.push(m::StyleDeclaration {
                            important: None,
                            property,
                            value: m::StyleValue::Unresolved {
                                text: longhand_text(&longhand.value),
                                reason: CASCADE_REASON.into(),
                                refinement: None,
                            },
                            when: None,
                            provenance: None,
                            cascade: Some(m::BuiltCssCascadeReference {
                                candidate_set_id: self.candidate_set_id.into(),
                                css_property: longhand.css_property.clone(),
                                proof: m::BuiltCssCascadeProof::DefinitionLocalIncomplete,
                                incompleteness: vec![],
                            }),
                            font_size_evidence: None,
                            from: declaration.from.clone(),
                        });
                    }
                }
            }
        }
        (style, vec![])
    }

    fn convert(&mut self, index: usize) -> Option<m::Node> {
        let node = &self.dom.nodes[index];
        if let Some(text) = &node.text {
            return Some(m::Node::Text(m::Text {
                id: format!("{}#t{}", self.dom.path, node.offset_key()),
                parts: vec![literal(&Value::String(text.clone()))],
                location: node.location.clone(),
            }));
        }
        let tag = node.tag.clone()?;
        if matches!(tag.as_str(), "script" | "style" | "template" | "head")
            || (!self.overlay_mode && self.skip_dialogs.contains(&index))
        {
            return None;
        }
        let mut props = BTreeMap::new();
        for (name, value) in &node.attrs {
            props.insert(name.clone(), literal(value));
        }
        if let Some(facts) = self.script_facts.attrs.get(&index) {
            for (name, fact) in facts {
                match fact {
                    scripts::AttrFact::Value(value) => {
                        props.insert(name.clone(), literal(value));
                    }
                    scripts::AttrFact::Unknown(reason) => {
                        props.insert(
                            name.clone(),
                            m::Expr::Opaque {
                                text: reason.clone(),
                                reads: vec![],
                            },
                        );
                    }
                    scripts::AttrFact::Removed => {
                        props.insert(name.clone(), m::Expr::Undefined);
                    }
                }
            }
        }
        let effective_src = match props.get("src") {
            Some(m::Expr::Literal {
                value: Value::String(src),
            }) => Some(src.clone()),
            _ => None,
        };
        if tag == "img"
            // Keep unchanged markup assets in the project inventory, but only
            // bind an asset to the element when its final source is literal.
            && let Some(src) = effective_src.as_deref().or_else(|| {
                if self.script_facts.has_unproven_effects && !self.script_facts.changed_sources.contains(&index) {
                    node.attrs.get("src").and_then(Value::as_str)
                } else {
                    None
                }
            })
            && let Some(asset) = asset_for(
                self.site_root,
                self.site_prefix,
                &self.dom.site_path,
                src,
                self.assets,
                self.diagnostics,
                node.location.clone(),
            )
            && effective_src.is_some()
        {
            props.insert("assetSrc".into(), literal(&Value::String(asset)));
        }
        if self.overlay_mode && tag == "dialog" {
            props.insert("open".into(), literal(&Value::Bool(true)));
        }
        if tag == "a"
            && !self.overlay_mode
            && let Some(href) = node.attrs.get("href").and_then(Value::as_str)
            && let Some(file) = resolve_html_link(self.site_root, &self.dom.site_path, href)
        {
            self.edges.push(m::Edge {
                id: format!("edge-{}-{}", self.dom.path, node.offset_key()),
                from: format!("{}#e{}", self.dom.path, node.offset_key()),
                kind: m::EdgeKind::Link,
                to: m::EdgeTarget::Screen {
                    screen: format!("route:{}", route_for_file(&file)),
                },
                origin: m::Origin::Syntax,
                location: node.location.clone(),
            });
        }
        if tag == "dialog" && !self.overlay_mode {
            let id = element_text_attr(self.dom, index, "id")
                .unwrap_or_else(|| format!("dialog-{}", node.offset_key()));
            let slugged = slug(&id);
            self.overlay_screens.push((index, id, slugged));
        }
        let (mut style, mut unresolved_style, mut unmodeled_style) =
            (Vec::new(), Vec::new(), Vec::new());
        if let Some(inline) = node.attrs.get("style").and_then(Value::as_str) {
            let (inline_style, inline_unresolved, inline_unmodeled) =
                inline_style_declarations(inline, &node.location, self.diagnostics);
            style.extend(inline_style);
            unresolved_style.extend(inline_unresolved);
            unmodeled_style.extend(inline_unmodeled);
        }
        let children = if let Some(fact) = self.script_facts.text.get(&index) {
            let part = match fact {
                scripts::TextFact::Value(text) => literal(&Value::String(text.clone())),
                scripts::TextFact::Unknown(reason) => m::Expr::Opaque {
                    text: reason.clone(),
                    reads: vec![],
                },
            };
            vec![m::Node::Text(m::Text {
                id: format!("{}#e{}/textContent", self.dom.path, node.offset_key()),
                parts: vec![part],
                location: node.location.clone(),
            })]
        } else {
            element_children(self.dom, index)
                .into_iter()
                .filter_map(|child| self.convert(child))
                .collect()
        };
        let class_evidence = None;
        let prop_sources = vec![];
        Some(m::Node::Element(m::Element {
            prop_sources,
            id: format!("{}#e{}", self.dom.path, node.offset_key()),
            tag,
            role: None,
            role_provenance: None,
            module: None,
            package: None,
            props,
            class_evidence,
            style,
            unresolved_style,
            unmodeled_style,
            generated_text: None,
            generated_boxes: None,
            marker: None,
            omitted_component_ancestors: Vec::new(),
            drawing: None,
            control: None,
            symbol: None,
            particles: None,
            children,
            shadow_root: None,
            location: node.location.clone(),
        }))
    }
}

fn document_files(dom: &Dom) -> Vec<String> {
    let mut out = Vec::new();
    for node in &dom.nodes {
        if node.tag.as_deref() != Some("link") {
            continue;
        }
        let rel = node
            .attrs
            .get("rel")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if rel
            .split_ascii_whitespace()
            .any(|part| part == "stylesheet")
            && let Some(href) = node.attrs.get("href").and_then(Value::as_str)
            && let Some(path) = normalize_relative(&dom.site_path, href)
            && !out.contains(&path)
        {
            out.push(path);
        }
    }
    out
}

#[derive(Clone, Debug)]
enum OrderedCssInput {
    Linked {
        site_path: String,
        project_path: String,
    },
    Remote {
        project_path: String,
        src: String,
    },
    Inline {
        html_site_path: String,
        project_path: String,
        start: usize,
        end: usize,
    },
}

fn push_readable_stylesheet(
    readable: &mut Vec<m::ReadableStylesheet>,
    sheet: m::ReadableStylesheet,
) {
    if !readable
        .iter()
        .any(|existing| match (&existing.file, &sheet.file) {
            (Some(left), Some(right)) => {
                left == right
                    && existing.source_start == sheet.source_start
                    && existing.source_end == sheet.source_end
            }
            _ => existing.href == sheet.href && existing.cascade_file == sheet.cascade_file,
        })
    {
        readable.push(sheet);
    }
}

struct StylesheetImportEvidence<'a> {
    site_root: &'a Path,
    site_prefix: &'a str,
    seen: &'a mut BTreeSet<String>,
    observed: &'a mut BTreeSet<m::StyleEvidenceKind>,
    unreadable: &'a mut Vec<m::UnreadableStylesheet>,
    readable: &'a mut Vec<m::ReadableStylesheet>,
}

impl StylesheetImportEvidence<'_> {
    fn scan(
        &mut self,
        base_site_path: &str,
        project_path: &str,
        sheet: m::ReadableStylesheet,
        src: &str,
        depth: usize,
    ) {
        if depth > 8 || self.seen.len() >= 32 {
            self.unreadable.push(m::UnreadableStylesheet {
                href: project_path.to_owned(),
                reason: "stylesheet import closure exceeds the bounded scan".into(),
            });
            return;
        }
        if !self.seen.insert(project_path.to_owned()) {
            return;
        }
        let file = match dui_css::StylesheetFile::parse(project_path.to_owned(), src.to_owned()) {
            Ok(file) => file,
            Err(_) => {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: project_path.to_owned(),
                    reason: "stylesheet rules could not be extracted".into(),
                });
                return;
            }
        };
        push_readable_stylesheet(self.readable, sheet);
        for import in dui_css::fonts::scan_fonts(&file).imports {
            self.observed.insert(m::StyleEvidenceKind::StylesheetImport);
            let url = import.url;
            if url.starts_with("//") || url.contains("://") {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "external stylesheet rules are unavailable without fetching".into(),
                });
                continue;
            }
            if url.starts_with("data:") {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "embedded stylesheet rules are not extracted".into(),
                });
                continue;
            }
            let Some(import_site) = normalize_relative(base_site_path, &url) else {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "stylesheet reference escapes the served document root".into(),
                });
                continue;
            };
            let import_project = project_relative(self.site_prefix, &import_site);
            let Some(full) = safe_project_path(self.site_root, &import_site) else {
                self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "stylesheet is unavailable inside the served document root".into(),
                });
                continue;
            };
            match fs::read(full) {
                Ok(bytes) => match String::from_utf8(bytes) {
                    Ok(import_src) => self.scan(
                        &import_site,
                        &import_project,
                        m::ReadableStylesheet {
                            href: Some(url.clone()),
                            file: Some(import_project.clone()),
                            cascade_file: None,
                            source_start: None,
                            source_end: None,
                        },
                        &import_src,
                        depth + 1,
                    ),
                    Err(_) => self.unreadable.push(m::UnreadableStylesheet {
                        href: url,
                        reason: "stylesheet is not UTF-8".into(),
                    }),
                },
                Err(_) => self.unreadable.push(m::UnreadableStylesheet {
                    href: url,
                    reason: "stylesheet could not be read".into(),
                }),
            }
        }
    }
}

fn document_style_evidence(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    script_has_unproven_effects: bool,
    screen_ids: &[String],
    diagnostics: &mut Vec<m::Diagnostic>,
    remotes: &BTreeMap<String, RemoteCssState>,
) -> Vec<m::ScreenStyleEvidence> {
    let mut observed = BTreeSet::new();
    let mut unreadable = Vec::new();
    let mut readable = Vec::new();
    let mut seen_imports = BTreeSet::new();
    if dom.recovery == html_parser::HtmlRecovery::Incomplete {
        observed.insert(m::StyleEvidenceKind::IncompleteDocument);
    }
    if script_has_unproven_effects {
        observed.insert(m::StyleEvidenceKind::UnprovenScript);
    }
    for node in &dom.nodes {
        if node.attrs.contains_key("class") {
            observed.insert(m::StyleEvidenceKind::ClassAttribute);
        }
        if node.attrs.contains_key("style") {
            observed.insert(m::StyleEvidenceKind::StyleAttribute);
        }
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
                observed.insert(m::StyleEvidenceKind::StylesheetLink);
                let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                    continue;
                };
                let Some(site_path) = normalize_relative(&dom.site_path, href) else {
                    if let Some(url) = external_stylesheet_url(href)
                        && let Some(remote) = remotes.get(&url)
                    {
                        if remote.readable
                            && let Some(path) = &remote.cascade_path
                        {
                            push_readable_stylesheet(
                                &mut readable,
                                m::ReadableStylesheet {
                                    href: Some(href.to_owned()),
                                    file: Some(path.clone()),
                                    cascade_file: Some(path.clone()),
                                    source_start: None,
                                    source_end: None,
                                },
                            );
                        }
                        if let Some(reason) = &remote.unknown_reason {
                            unreadable.push(m::UnreadableStylesheet {
                                href: href.to_owned(),
                                reason: reason.clone(),
                            });
                        }
                        if let Some(reason) = &remote.failed_reason {
                            let message = format!("{href}: {reason}");
                            if !diagnostics.iter().any(|diagnostic| {
                                diagnostic.code == "stylesheet-load-failed"
                                    && diagnostic.message == message
                            }) {
                                diagnostics.push(m::Diagnostic {
                                    code: "stylesheet-load-failed".into(),
                                    message,
                                    location: None,
                                });
                            }
                        }
                    } else {
                        unreadable.push(m::UnreadableStylesheet {
                            href: href.to_owned(),
                            reason: "external stylesheet rules are unavailable without fetching"
                                .into(),
                        });
                    }
                    continue;
                };
                let project_path = project_relative(site_prefix, &site_path);
                let decision =
                    stylesheet_response_decision(&site_path, href, Some(dom.document_mode));
                match &decision {
                    StylesheetResponseDecision::Accepted { .. } => {}
                    StylesheetResponseDecision::Refused { reason, .. } => {
                        let message = format!("{href}: {reason}");
                        if !diagnostics.iter().any(|diagnostic| {
                            diagnostic.code == "stylesheet-load-failed"
                                && diagnostic.message == message
                        }) {
                            diagnostics.push(m::Diagnostic {
                                code: "stylesheet-load-failed".into(),
                                message,
                                location: None,
                            });
                        }
                        continue;
                    }
                    StylesheetResponseDecision::Unknown { reason, .. } => {
                        unreadable.push(m::UnreadableStylesheet {
                            href: href.to_owned(),
                            reason: reason.clone(),
                        });
                        continue;
                    }
                }
                let Some(full) = safe_project_path(site_root, &site_path) else {
                    unreadable.push(m::UnreadableStylesheet {
                        href: href.to_owned(),
                        reason: "stylesheet is unavailable inside the served document root".into(),
                    });
                    continue;
                };
                match fs::read_to_string(full) {
                    Ok(src) => StylesheetImportEvidence {
                        site_root,
                        site_prefix,
                        seen: &mut seen_imports,
                        observed: &mut observed,
                        unreadable: &mut unreadable,
                        readable: &mut readable,
                    }
                    .scan(
                        &site_path,
                        &project_path,
                        m::ReadableStylesheet {
                            href: Some(href.to_owned()),
                            file: Some(project_path.clone()),
                            cascade_file: Some(project_path.clone()),
                            source_start: None,
                            source_end: None,
                        },
                        &src,
                        0,
                    ),
                    Err(_) => unreadable.push(m::UnreadableStylesheet {
                        href: href.to_owned(),
                        reason: "stylesheet could not be read as UTF-8".into(),
                    }),
                }
            }
            Some("style") => {
                observed.insert(m::StyleEvidenceKind::StyleElement);
                if let Some((start, end)) = node.raw_text_range
                    && end > start
                    && let Some(src) = dom.src.get(start..end)
                {
                    let project_path = dom.path.clone();
                    StylesheetImportEvidence {
                        site_root,
                        site_prefix,
                        seen: &mut seen_imports,
                        observed: &mut observed,
                        unreadable: &mut unreadable,
                        readable: &mut readable,
                    }
                    .scan(
                        &dom.site_path,
                        &project_path,
                        m::ReadableStylesheet {
                            href: None,
                            file: Some(project_path.clone()),
                            cascade_file: Some(project_path.clone()),
                            source_start: u32::try_from(start).ok(),
                            source_end: u32::try_from(end).ok(),
                        },
                        src,
                        0,
                    );
                }
            }
            _ => {}
        }
    }
    if observed.is_empty() && unreadable.is_empty() {
        return Vec::new();
    }
    let observed: Vec<_> = observed.into_iter().collect();
    screen_ids
        .iter()
        .map(|screen| m::ScreenStyleEvidence {
            screen: screen.clone(),
            observed: observed.clone(),
            unreadable_stylesheets: unreadable.clone(),
            readable_stylesheets: readable.clone(),
        })
        .collect()
}

#[derive(Clone, Debug, Default)]
struct RemoteCssState {
    readable: bool,
    cascade_path: Option<String>,
    sha256: Option<String>,
    unknown_reason: Option<String>,
    /// A successful response the browser certainly refuses as CSS. Such a sheet has no rules;
    /// it is a failed load, not unknown cascade evidence.
    failed_reason: Option<String>,
}

fn external_stylesheet_url(href: &str) -> Option<String> {
    let absolute = if let Some(rest) = href.strip_prefix("//") {
        format!("https://{rest}")
    } else {
        href.to_owned()
    };
    let mut url = url::Url::parse(&absolute).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    url.set_fragment(None);
    Some(url.to_string())
}

fn ordered_css_inputs(
    doms: &BTreeMap<String, Dom>,
    html_paths: &[String],
    site_prefix: &str,
    local_only: bool,
) -> (
    Vec<OrderedCssInput>,
    BTreeMap<String, RemoteCssState>,
    BTreeMap<String, m::RemoteResource>,
) {
    let mut out = Vec::new();
    let mut remotes = BTreeMap::new();
    let mut records = BTreeMap::new();
    let mut seen_linked = BTreeSet::new();
    for html_site_path in html_paths {
        let dom = &doms[html_site_path];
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
                    let Some(site_path) = normalize_relative(&dom.site_path, href) else {
                        if local_only {
                            continue;
                        }
                        let Some(url) = external_stylesheet_url(href) else {
                            continue;
                        };
                        if remotes.contains_key(&url) {
                            continue;
                        }
                        if remotes.len() >= 32 {
                            remotes.insert(
                                url.clone(),
                                RemoteCssState {
                                    unknown_reason: Some(
                                        "the remote stylesheet bound was exceeded".into(),
                                    ),
                                    ..RemoteCssState::default()
                                },
                            );
                            continue;
                        }
                        match dui_built_css::remote::fetch_stylesheet(&url) {
                            dui_built_css::remote::StylesheetIntake::Readable(fetched) => {
                                for resource in std::iter::once(&fetched.resource)
                                    .chain(fetched.imported_resources.iter())
                                {
                                    records.insert(
                                        resource.url.clone(),
                                        dui_built_css::remote::model_resource(
                                            resource,
                                            m::RemoteResourceKind::Stylesheet,
                                        ),
                                    );
                                }
                                let sha256 = fetched.resource.sha256.clone();
                                let project_path = format!("remote-stylesheet/{sha256}.css");
                                remotes.insert(
                                    url.clone(),
                                    RemoteCssState {
                                        readable: true,
                                        cascade_path: Some(project_path.clone()),
                                        sha256: Some(sha256),
                                        unknown_reason: fetched.import_gap.clone(),
                                        failed_reason: None,
                                    },
                                );
                                out.push(OrderedCssInput::Remote {
                                    project_path,
                                    src: fetched.css,
                                });
                            }
                            dui_built_css::remote::StylesheetIntake::Unreadable {
                                reason,
                                resource,
                            } => {
                                let failed = resource
                                    .as_ref()
                                    .is_some_and(|resource| resource.stylesheet_refused());
                                if let Some(resource) = resource {
                                    records.insert(
                                        resource.url.clone(),
                                        dui_built_css::remote::model_resource(
                                            &resource,
                                            m::RemoteResourceKind::Stylesheet,
                                        ),
                                    );
                                }
                                remotes.insert(
                                    url,
                                    RemoteCssState {
                                        unknown_reason: (!failed).then(|| reason.clone()),
                                        failed_reason: failed.then_some(reason),
                                        ..RemoteCssState::default()
                                    },
                                );
                            }
                        }
                        continue;
                    };
                    if stylesheet_response_decision(&site_path, href, Some(dom.document_mode))
                        .is_accepted()
                        && seen_linked.insert(site_path.clone())
                    {
                        out.push(OrderedCssInput::Linked {
                            project_path: project_relative(site_prefix, &site_path),
                            site_path,
                        });
                    }
                }
                Some("style") => {
                    if let Some((start, end)) = node.raw_text_range
                        && end > start
                    {
                        out.push(OrderedCssInput::Inline {
                            html_site_path: html_site_path.clone(),
                            project_path: dom.path.clone(),
                            start,
                            end,
                        });
                    }
                }
                _ => {}
            }
        }
    }
    (out, remotes, records)
}

fn mask_except_range(src: &str, start: usize, end: usize) -> String {
    let mut bytes = src.as_bytes().to_vec();
    for (index, byte) in bytes.iter_mut().enumerate() {
        if !(start..end).contains(&index) && *byte != b'\n' {
            *byte = b' ';
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

fn empty_static_cascade() -> m::BuiltCssCascade {
    m::BuiltCssCascade {
        version: 1,
        support_baseline: Some(m::BuiltCssSupportBaseline {
            engine: m::BuiltCssSupportEngine::Chromium,
            data_version: dui_css::supports::SUPPORT_DATA_VERSION.into(),
        }),
        layers: Vec::new(),
        rules: Vec::new(),
        registered_properties: Vec::new(),
        keyframes: Vec::new(),
        candidate_sets: Vec::new(),
        match_limits: Vec::new(),
        unknown_sheets: Vec::new(),
    }
}

fn push_unknown_sheet(
    sheets: &mut Vec<m::BuiltCssUnknownSheet>,
    seen: &mut BTreeSet<(String, String)>,
    position: u32,
    href: Option<String>,
    reason: String,
) {
    let key = (href.clone().unwrap_or_default(), reason.clone());
    if !seen.insert(key) {
        return;
    }
    sheets.push(m::BuiltCssUnknownSheet {
        position,
        href,
        reason,
        when: Vec::new(),
    });
}

/// Static document sheets whose rules extraction cannot prove. Positions count style
/// owners in extraction order, including refused sheets, matching the document-order
/// evidence available to the shared cascade. The media bound is deliberately empty for
/// linked sheets: as in the runtime model, a pending or failed network load cannot prove
/// that the settled media attribute bounds the unknown rules.
fn scan_static_unknown_sheets(
    doms: &BTreeMap<String, Dom>,
    html_paths: &[String],
    site_root: &Path,
    remotes: &BTreeMap<String, RemoteCssState>,
) -> Vec<m::BuiltCssUnknownSheet> {
    let mut sheets = Vec::new();
    let mut seen = BTreeSet::new();
    let mut position = 0u32;
    for html_path in html_paths {
        let dom = &doms[html_path];
        for node in &dom.nodes {
            match node.tag.as_deref() {
                Some("style") => {
                    let current = position;
                    position = position.saturating_add(1);
                    let Some((start, end)) = node.raw_text_range else {
                        continue;
                    };
                    if end <= start {
                        continue;
                    }
                    let Some(src) = dom.src.get(start..end) else {
                        push_unknown_sheet(
                            &mut sheets,
                            &mut seen,
                            current,
                            None,
                            "inline stylesheet source range is unavailable".into(),
                        );
                        continue;
                    };
                    if dui_css::StylesheetFile::parse(dom.path.clone(), src.to_owned()).is_err() {
                        push_unknown_sheet(
                            &mut sheets,
                            &mut seen,
                            current,
                            None,
                            "inline stylesheet rules could not be extracted".into(),
                        );
                    }
                }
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
                    let current = position;
                    position = position.saturating_add(1);
                    let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                        continue;
                    };
                    let Some(site_path) = normalize_relative(&dom.site_path, href) else {
                        if let Some(url) = external_stylesheet_url(href)
                            && let Some(remote) = remotes.get(&url)
                        {
                            if let Some(reason) = &remote.unknown_reason {
                                push_unknown_sheet(
                                    &mut sheets,
                                    &mut seen,
                                    current,
                                    Some(href.to_owned()),
                                    reason.clone(),
                                );
                            }
                        } else {
                            push_unknown_sheet(
                                &mut sheets,
                                &mut seen,
                                current,
                                Some(href.to_owned()),
                                "external stylesheet rules are unavailable without fetching".into(),
                            );
                        }
                        continue;
                    };
                    match stylesheet_response_decision(&site_path, href, Some(dom.document_mode)) {
                        StylesheetResponseDecision::Accepted { .. } => {
                            let unavailable = safe_project_path(site_root, &site_path)
                                .and_then(|full| fs::read_to_string(full).ok());
                            match unavailable {
                                None => push_unknown_sheet(
                                    &mut sheets,
                                    &mut seen,
                                    current,
                                    Some(href.to_owned()),
                                    "stylesheet could not be read as UTF-8".into(),
                                ),
                                Some(src) => {
                                    if dui_css::StylesheetFile::parse(site_path.clone(), src)
                                        .is_err()
                                    {
                                        push_unknown_sheet(
                                            &mut sheets,
                                            &mut seen,
                                            current,
                                            Some(href.to_owned()),
                                            "stylesheet rules could not be extracted".into(),
                                        );
                                    }
                                }
                            }
                        }
                        StylesheetResponseDecision::Refused { .. } => {}
                        StylesheetResponseDecision::Unknown { reason, .. } => push_unknown_sheet(
                            &mut sheets,
                            &mut seen,
                            current,
                            Some(href.to_owned()),
                            reason,
                        ),
                    }
                }
                _ => {}
            }
        }
    }
    sheets
}

struct SharedCascade {
    table: m::BuiltCssCascade,
    candidate_set_id: String,
}

fn build_shared_cascade(
    inputs: &[OrderedCssInput],
    site_root: &Path,
    doms: &BTreeMap<String, Dom>,
    diagnostics: &mut Vec<m::Diagnostic>,
    unknown_sheets: Vec<m::BuiltCssUnknownSheet>,
) -> Option<SharedCascade> {
    struct OwnedSheet {
        path: String,
        src: String,
    }
    let mut sheets = Vec::new();
    for input in inputs {
        match input {
            OrderedCssInput::Linked {
                site_path,
                project_path,
            } => {
                let read_result = match safe_project_path(site_root, site_path) {
                    Some(full) => fs::read_to_string(full).map_err(|error| error.to_string()),
                    None => Err("stylesheet not found inside HTML root".into()),
                };
                match read_result {
                    Ok(src) => sheets.push(OwnedSheet {
                        path: project_path.clone(),
                        src,
                    }),
                    Err(error) => diagnostics.push(m::Diagnostic {
                        code: "missing-stylesheet".into(),
                        message: format!("{project_path}: {error}"),
                        location: None,
                    }),
                }
            }
            OrderedCssInput::Remote {
                project_path, src, ..
            } => {
                sheets.push(OwnedSheet {
                    path: project_path.clone(),
                    src: src.clone(),
                });
            }
            OrderedCssInput::Inline {
                html_site_path,
                project_path,
                start,
                end,
            } => {
                let dom = &doms[html_site_path];
                sheets.push(OwnedSheet {
                    path: project_path.clone(),
                    src: mask_except_range(&dom.src, *start, *end),
                });
            }
        }
    }
    if sheets.is_empty() {
        if unknown_sheets.is_empty() {
            return None;
        }
        let mut table = empty_static_cascade();
        table.unknown_sheets = unknown_sheets;
        let candidate_set_id = String::new();
        return Some(SharedCascade {
            table,
            candidate_set_id,
        });
    }
    let sources: Vec<_> = sheets
        .iter()
        .enumerate()
        .map(|(index, sheet)| dui_css::StylesheetSource {
            path: &sheet.path,
            src: &sheet.src,
            order_tied: false,
            order_group: index as u32,
        })
        .collect();
    let Ok(combined) = dui_css::combine_sources(&sources) else {
        let mut table = empty_static_cascade();
        table.unknown_sheets.push(m::BuiltCssUnknownSheet {
            position: 0,
            href: None,
            reason: "the document's static stylesheets could not be combined".into(),
            when: Vec::new(),
        });
        let candidate_set_id = String::new();
        return Some(SharedCascade {
            table,
            candidate_set_id,
        });
    };
    let mut parser = Parser::new();
    let Ok(file) =
        dui_css::parse_stylesheet("<dui-static-html-css>.css", combined.src, &mut parser)
    else {
        let mut table = empty_static_cascade();
        table.unknown_sheets.push(m::BuiltCssUnknownSheet {
            position: 0,
            href: None,
            reason: "the document's static stylesheets could not be parsed".into(),
            when: Vec::new(),
        });
        let candidate_set_id = String::new();
        return Some(SharedCascade {
            table,
            candidate_set_id,
        });
    };
    let mut cascade = dui_css::parse_file(&file);
    dui_css::finish_concatenated_cascade(&mut cascade, &combined.segments, &combined.line_maps);
    // Parse-time drops are correct per CSS Syntax but never silent.
    diagnostics.extend(cascade.drops.iter().cloned());
    cascade.model.unknown_sheets = unknown_sheets;
    let rule_ids: Vec<String> = cascade
        .model
        .rules
        .iter()
        .map(|rule| rule.id.clone())
        .collect();
    let candidate_set_id = if rule_ids.is_empty() {
        String::new()
    } else {
        dui_css::intern_candidate_set(&mut cascade.model, rule_ids)
    };
    Some(SharedCascade {
        table: cascade.model,
        candidate_set_id,
    })
}

fn document_element_facts(dom: &Dom, index: usize, closed: bool) -> m::DocumentElementFacts {
    let node = &dom.nodes[index];
    let mut attributes = BTreeMap::new();
    for (name, value) in &node.attrs {
        let value = match value {
            Value::String(text) => Some(text.clone()),
            Value::Bool(true) => Some(String::new()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        };
        if let Some(value) = value {
            attributes.insert(name.clone(), value);
        }
    }
    let classes = attributes
        .get("class")
        .map(|class| {
            class
                .split_ascii_whitespace()
                .map(str::to_owned)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect()
        })
        .unwrap_or_default();
    m::DocumentElementFacts {
        tag: node.tag.clone().unwrap_or_default(),
        closed,
        classes,
        attributes,
        location: node.location.clone(),
    }
}

fn document_style(
    build: &Build<'_>,
    html: Option<usize>,
    body: Option<usize>,
) -> Option<m::DocumentStyle> {
    let one = |index| {
        let (style, _) = build.style(index);
        (!style.is_empty()).then_some(m::DocumentElementStyle { style })
    };
    let mount_ancestors = match (html, body) {
        (Some(html), Some(body)) => vec![
            document_element_facts(build.dom, html, true),
            document_element_facts(build.dom, body, true),
        ],
        _ => vec![],
    };
    let root = html.and_then(one);
    let body = body.and_then(one);
    if root.is_none() && body.is_none() && mount_ancestors.is_empty() {
        None
    } else {
        Some(m::DocumentStyle {
            display_classes: Default::default(),
            root,
            body,
            root_font_size: None,
            color_scheme: None,
            external_stylesheets: vec![],
            remote_resources: vec![],
            page_styles: None,
            style_evidence: vec![],
            font_faces: vec![],
            font_palette_values: vec![],
            stylesheet_containers: vec![],
            mount_ancestors,
        })
    }
}

/// The dialogs that are not on the page until something opens them. A dialog with `open` is
/// shown in its place in the page (HTML, "the dialog element").
fn collect_dialogs(dom: &Dom) -> Vec<usize> {
    dom.nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.tag.as_deref() == Some("dialog"))
        .filter(|(_, node)| !node.attrs.contains_key("open"))
        .map(|(index, _)| index)
        .collect()
}

fn dialog_trigger_edges(
    dom: &Dom,
    dialogs: &[(usize, String, String)],
    route: &str,
) -> Vec<m::Edge> {
    let mut out = Vec::new();
    for node in &dom.nodes {
        if node.tag.is_none() {
            continue;
        }
        for attr in ["aria-controls", "commandfor", "popovertarget"] {
            let Some(ids) = node.attrs.get(attr).and_then(Value::as_str) else {
                continue;
            };
            for id in ids.split_ascii_whitespace() {
                if let Some((_, _, slugged)) =
                    dialogs.iter().find(|(_, dialog_id, _)| dialog_id == id)
                {
                    out.push(m::Edge {
                        id: format!("present-{}-{}", dom.path, node.offset_key()),
                        from: format!("{}#e{}", dom.path, node.offset_key()),
                        kind: m::EdgeKind::Present,
                        to: m::EdgeTarget::Screen {
                            screen: format!("route:{route}#overlay:{slugged}"),
                        },
                        origin: m::Origin::Syntax,
                        location: node.location.clone(),
                    });
                }
            }
        }
    }
    out
}

fn extract_document(
    site_root: &Path,
    site_prefix: &str,
    dom: &Dom,
    cascade: Option<&m::BuiltCssCascade>,
    candidate_set_id: &str,
    assets: &mut BTreeMap<String, MediaAsset>,
    diagnostics: &mut Vec<m::Diagnostic>,
) -> (
    Vec<m::Screen>,
    Vec<m::Component>,
    Vec<m::Edge>,
    Option<m::DocumentStyle>,
    bool,
) {
    let body = find_first(dom, "body");
    let html = find_first(dom, "html");
    let route = route_for_file(&dom.site_path);
    let dialogs = collect_dialogs(dom);
    let dialog_meta: Vec<(usize, String, String)> = dialogs
        .iter()
        .copied()
        .map(|index| {
            let id = element_text_attr(dom, index, "id")
                .unwrap_or_else(|| format!("dialog-{}", dom.nodes[index].offset_key()));
            let slugged = slug(&id);
            (index, id, slugged)
        })
        .collect();
    let script_facts =
        scripts::analyze_first_visit_scripts(site_root, site_prefix, dom, diagnostics);
    let script_has_unproven_effects = script_facts.has_unproven_effects;
    let mut build = Build {
        site_root,
        site_prefix,
        dom,
        cascade,
        candidate_set_id,
        assets,
        diagnostics,
        edges: vec![],
        overlay_screens: dialog_meta.clone(),
        skip_dialogs: dialogs.into_iter().collect(),
        overlay_mode: false,
        script_facts,
    };
    let document = document_style(&build, html, body);
    let root_index = html.or(body).unwrap_or(0);
    let root = build.convert(root_index).unwrap_or_else(|| {
        m::Node::Placeholder(m::Placeholder {
            id: format!("{}#missing-body", dom.path),
            reason: "HTML document body unavailable".into(),
            subject: None,
            location: dom.nodes[root_index].location.clone(),
        })
    });
    let component_id = format!("{}#document", dom.path);
    let component = m::Component {
        id: component_id.clone(),
        name: dom
            .nodes
            .iter()
            .find(|node| node.tag.as_deref() == Some("title"))
            .and_then(|title| {
                title
                    .children
                    .first()
                    .and_then(|child| dom.nodes[*child].text.clone())
            })
            .unwrap_or_else(|| route.clone()),
        location: dom.nodes[root_index].location.clone(),
        slots: vec![],
        root,
    };
    let mut screens = vec![m::Screen {
        route_template: None,
        id: format!("route:{route}"),
        name: component.name.clone(),
        route: Some(route.clone()),
        component: component_id.clone(),
        layout_chain: Vec::new(),
        origin: m::Origin::Syntax,
        location: dom.nodes[root_index].location.clone(),
    }];
    let mut components = vec![component];
    for (dialog_index, id, slugged) in &dialog_meta {
        build.overlay_mode = true;
        build.skip_dialogs.clear();
        if let Some(root) = build.convert(*dialog_index) {
            let overlay_component_id = format!("{}#dialog-{}", dom.path, slugged);
            let title =
                element_text_attr(dom, *dialog_index, "aria-label").unwrap_or_else(|| id.clone());
            components.push(m::Component {
                id: overlay_component_id.clone(),
                name: title.clone(),
                location: dom.nodes[*dialog_index].location.clone(),
                slots: vec![],
                root,
            });
            screens.push(m::Screen {
                route_template: None,
                id: format!("route:{route}#overlay:{slugged}"),
                name: title,
                route: Some(format!("{route}#overlay:{slugged}")),
                component: overlay_component_id,
                layout_chain: Vec::new(),
                origin: m::Origin::Syntax,
                location: dom.nodes[*dialog_index].location.clone(),
            });
        }
        build.overlay_mode = false;
        build.skip_dialogs = dialog_meta.iter().map(|(index, _, _)| *index).collect();
    }
    let mut edges = build.edges;
    edges.extend(dialog_trigger_edges(dom, &dialog_meta, &route));
    (
        screens,
        components,
        edges,
        document,
        script_has_unproven_effects,
    )
}

fn entry_site_relative(
    project: &Path,
    site_root: &Path,
    site_prefix: &str,
    entry: &Path,
) -> Result<String, String> {
    let entry_full = if entry.is_absolute() {
        entry.to_owned()
    } else if site_root.join(entry).is_file() {
        site_root.join(entry)
    } else {
        project.join(entry)
    };
    let entry_full = entry_full.canonicalize().map_err(|e| e.to_string())?;
    if !entry_full.starts_with(site_root) || !entry_full.is_file() {
        return Err(if site_prefix.is_empty() {
            "HTML entry must be inside the project".into()
        } else {
            "HTML entry must be inside the HTML root".into()
        });
    }
    entry_full
        .strip_prefix(site_root)
        .map_err(|e| e.to_string())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
}

/// Extract a source model and bounded local media assets from static HTML entries served under
/// `site_root`, which must be `project` or a directory inside `project`. Entries seed the crawl in
/// the order given; literal same-root links then add further documents breadth-first.
///
/// Leading-slash `href` / `src` references and screen routes resolve relative to `site_root`,
/// while recorded source file paths, locations and media asset paths remain project-relative.
pub fn extract_with_assets_in_root_entries<P: AsRef<Path>>(
    project: &Path,
    site_root: &Path,
    entries: &[P],
) -> Result<Extraction, String> {
    extract_entries(project, site_root, entries, false)
}

fn extract_entries<P: AsRef<Path>>(
    project: &Path,
    site_root: &Path,
    entries: &[P],
    include_declared: bool,
) -> Result<Extraction, String> {
    if entries.is_empty() {
        return Err("at least one HTML entry is required".into());
    }
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    let site_full = if site_root.is_absolute() {
        site_root.to_owned()
    } else {
        project.join(site_root)
    };
    let site_root = site_full.canonicalize().map_err(|e| e.to_string())?;
    if !site_root.starts_with(&project) || !site_root.is_dir() {
        return Err("HTML root must be a directory inside the project".into());
    }
    let site_prefix = site_root
        .strip_prefix(&project)
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .replace('\\', "/");
    let mut html_paths = Vec::new();
    let mut seen = BTreeSet::new();
    for entry in entries {
        let site_path = entry_site_relative(&project, &site_root, &site_prefix, entry.as_ref())?;
        if seen.insert(site_path.clone()) {
            html_paths.push(site_path);
        }
    }
    let Some(entry_site_rel) = html_paths.first().cloned() else {
        return Err("at least one HTML entry is required".into());
    };
    let mut doms = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut cursor = 0usize;
    while cursor < html_paths.len() {
        let site_path = html_paths[cursor].clone();
        cursor += 1;
        let project_path = project_relative(&site_prefix, &site_path);
        let src = fs::read_to_string(site_root.join(&site_path))
            .map_err(|e| format!("{project_path}: {e}"))?;
        let dom = parse_html_in_site(&project_path, &site_path, src)?;
        for node in &dom.nodes {
            if node.tag.as_deref() != Some("a") {
                continue;
            }
            let Some(href) = node.attrs.get("href").and_then(Value::as_str) else {
                continue;
            };
            if let Some(file) = resolve_html_link(&site_root, &site_path, href)
                && safe_project_path(&site_root, &file).is_some()
                && seen.insert(file.clone())
            {
                html_paths.push(file);
            }
        }
        doms.insert(site_path, dom);
    }

    // Preserve the original crawl order and do not recursively crawl unlinked pages.
    if include_declared && entry_site_rel == "index.html" {
        match declared::additional(&site_root, &doms[&entry_site_rel], &seen) {
            Ok(extra) => {
                if extra.from_sitemap > 0 {
                    diagnostics.push(m::Diagnostic {
                        code: "static-sitemap-documents".into(),
                        message: format!("{} additional local HTML documents match the sitemap. File routes do not establish public URLs, navigation or execution.", extra.from_sitemap),
                        location: None,
                    });
                }
                html_paths.extend(extra.documents.keys().cloned());
                doms.extend(extra.documents);
            }
            Err(reason) => diagnostics.push(m::Diagnostic {
                code: "static-page-inventory-limit".into(),
                message: reason.into(),
                location: None,
            }),
        }
    }

    finish_documents(
        site_root,
        site_prefix,
        html_paths,
        doms,
        Some(entry_site_rel),
        diagnostics,
    )
}

/// Which directories contribute documents. Linked assets remain project-relative.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectoryScope {
    Recursive,
    Direct,
}

/// Map only standalone HTML documents under an explicit project-relative directory.
/// The project remains the root for asset paths and file routes. A directory has
/// no single entry document from which to inherit global styles.
pub fn extract_directory(project: &Path, directory: &Path) -> Result<Extraction, String> {
    extract_directory_with_scope(project, directory, DirectoryScope::Recursive)
}

/// Select documents without changing the site root or following navigation links.
pub fn extract_directory_with_scope(
    project: &Path,
    directory: &Path,
    scope: DirectoryScope,
) -> Result<Extraction, String> {
    let root = project.canonicalize().map_err(|e| e.to_string())?;
    let doms = directory::documents(&root, directory, scope)?;
    let selection = match scope {
        DirectoryScope::Recursive => "by directory",
        DirectoryScope::Direct => "in the selected directory only, excluding subdirectories",
    };
    let paths = doms.keys().cloned().collect::<Vec<_>>();
    let diagnostics = vec![m::Diagnostic {
        code: "static-html-directory".into(),
        message: format!(
            "{} local HTML documents were selected {selection}. File routes do not establish public URLs, navigation or execution.",
            paths.len()
        ),
        location: None,
    }];
    finish_documents(root, String::new(), paths, doms, None, diagnostics)
}

fn finish_documents(
    site_root: PathBuf,
    site_prefix: String,
    html_paths: Vec<String>,
    doms: BTreeMap<String, Dom>,
    entry_site_rel: Option<String>,
    mut diagnostics: Vec<m::Diagnostic>,
) -> Result<Extraction, String> {
    // Report recovery for every selected document, including sitemap entries.
    for path in &html_paths {
        let dom = &doms[path];
        let message = match dom.recovery {
            html_parser::HtmlRecovery::None => continue,
            html_parser::HtmlRecovery::RedundantDataAttributes => {
                "repeated identical HTML data attributes were discarded"
            }
            html_parser::HtmlRecovery::ImpliedParagraph => {
                "an unmatched paragraph end following a block produced an implied empty paragraph"
            }
            html_parser::HtmlRecovery::DuplicateClass => {
                "duplicate class attributes were discarded after the first class"
            }
            html_parser::HtmlRecovery::IgnoredFlowEnd => {
                "an unmatched end tag was ignored before the surrounding block closed"
            }
            html_parser::HtmlRecovery::Incomplete => {
                "HTML parse errors were recovered by the clean-room HTML parser"
            }
        };
        diagnostics.push(m::Diagnostic {
            code: "html-parse-recovered".into(),
            message: format!("{}: {message}", dom.path),
            location: None,
        });
    }

    // Link and style-element order across the breadth-first documents is extraction evidence.
    // The shared CSS crate parses and records that order; it does not decide the cascade here.
    let separate = entry_site_rel.is_none() && !directory::same_sheet_sequence(&doms);
    let (ordered_css, remote_css, remote_records) = if separate {
        (Vec::new(), BTreeMap::new(), BTreeMap::new())
    } else {
        ordered_css_inputs(&doms, &html_paths, &site_prefix, entry_site_rel.is_none())
    };
    let mut css_files = BTreeMap::new();
    for remote in remote_css.values() {
        if let (Some(path), Some(hash)) = (&remote.cascade_path, &remote.sha256) {
            css_files.insert(path.clone(), hash.clone());
        }
    }
    for input in &ordered_css {
        if let OrderedCssInput::Linked {
            site_path,
            project_path,
        } = input
            && let Some(full) = safe_project_path(&site_root, site_path)
            && let Ok(bytes) = fs::read(full)
        {
            css_files.insert(project_path.clone(), sha256(&bytes));
        }
    }
    let shared_cascade = if separate {
        diagnostics.push(m::Diagnostic {
            code: "html-directory-distinct-styles".into(),
            message: "The directory records document-specific stylesheet sequences.".into(),
            location: None,
        });
        None
    } else {
        build_shared_cascade(
            &ordered_css,
            &site_root,
            &doms,
            &mut diagnostics,
            scan_static_unknown_sheets(&doms, &html_paths, &site_root, &remote_css),
        )
    };
    // Every document of a shared directory links the same sheet sequence, so the first one
    // declares the faces of all of them. Separate sequences are scanned per page below.
    let font_document = match &entry_site_rel {
        Some(entry) => Some(entry),
        None if !separate => html_paths.first(),
        None => None,
    };
    let mut font_intake = font_document
        .and_then(|path| doms.get(path))
        .map(|entry_dom| fonts::intake(&site_root, &site_prefix, entry_dom))
        .unwrap_or_default();
    diagnostics.append(&mut font_intake.diagnostics);

    let mut assets = BTreeMap::new();
    let mut screens = Vec::new();
    let mut components = Vec::new();
    let mut edges = Vec::new();
    let mut document_style = None;
    if separate {
        let pages = directory::page_styles(
            &site_root,
            &doms,
            &mut css_files,
            &mut font_intake,
            &mut diagnostics,
        )?;
        document_style = Some(m::DocumentStyle {
            page_styles: Some(pages),
            ..Default::default()
        });
    }
    for site_path in &html_paths {
        let dom = &doms[site_path];
        let (s, c, e, document, script_has_unproven_effects) = extract_document(
            &site_root,
            &site_prefix,
            dom,
            shared_cascade.as_ref().map(|shared| &shared.table),
            shared_cascade
                .as_ref()
                .map_or("", |shared| shared.candidate_set_id.as_str()),
            &mut assets,
            &mut diagnostics,
        );
        let evidence = document_style_evidence(
            &site_root,
            &site_prefix,
            dom,
            script_has_unproven_effects,
            &s.iter().map(|screen| screen.id.clone()).collect::<Vec<_>>(),
            &mut diagnostics,
            &remote_css,
        );
        screens.extend(s);
        components.extend(c);
        edges.extend(e);
        if !evidence.is_empty() {
            let target = document_style.get_or_insert_with(m::DocumentStyle::default);
            target.style_evidence.extend(evidence);
        }
        if Some(site_path) == entry_site_rel.as_ref()
            && let Some(document) = document
        {
            let target = document_style.get_or_insert_with(m::DocumentStyle::default);
            target.display_classes = document.display_classes;
            target.root = document.root;
            target.body = document.body;
            target.root_font_size = document.root_font_size;
            target.color_scheme = document.color_scheme;
            target.mount_ancestors = document.mount_ancestors;
        }
    }

    // Cascade stylesheet provenance and font-scan provenance share one content-hash cache,
    // so the same URL replays identical bytes in both. Merge keyed by URL and kind, which is
    // also the sorted order the model requires.
    let mut merged_records = BTreeMap::<(String, m::RemoteResourceKind), m::RemoteResource>::new();
    for record in remote_records
        .values()
        .chain(font_intake.remote_resources.values())
    {
        merged_records.insert((record.url.clone(), record.kind), record.clone());
    }
    if !merged_records.is_empty() {
        let document = document_style.get_or_insert_with(m::DocumentStyle::default);
        document.remote_resources = merged_records.values().cloned().collect();
    }

    if !font_intake.faces.is_empty()
        || !font_intake.palettes.is_empty()
        || !font_intake.external_stylesheets.is_empty()
    {
        let document = document_style.get_or_insert_with(|| m::DocumentStyle {
            display_classes: Default::default(),
            root: None,
            body: None,
            root_font_size: None,
            color_scheme: None,
            external_stylesheets: vec![],
            remote_resources: vec![],
            page_styles: None,
            style_evidence: vec![],
            font_faces: vec![],
            font_palette_values: vec![],
            stylesheet_containers: vec![],
            mount_ancestors: vec![],
        });
        document.font_faces = font_intake.faces;
        document.font_palette_values = font_intake.palettes;
        document.external_stylesheets = font_intake.external_stylesheets;
    }
    for (path, hash) in font_intake.files {
        if path.ends_with(".css") {
            css_files.entry(path).or_insert(hash);
        }
    }

    // Route edges pointing at unavailable HTML stay explicit route targets instead of pretending
    // they are screens.
    let screen_ids: BTreeSet<String> = screens.iter().map(|screen| screen.id.clone()).collect();
    for edge in &mut edges {
        if let m::EdgeTarget::Screen { screen } = &edge.to
            && !screen_ids.contains(screen)
        {
            edge.to = m::EdgeTarget::Route {
                route: screen.trim_start_matches("route:").into(),
            };
        }
    }

    let mut files: Vec<m::SourceFile> = html_paths
        .iter()
        .map(|site_path| {
            let dom = &doms[site_path];
            let mut imports: Vec<String> = document_files(dom)
                .into_iter()
                .map(|import| project_relative(&site_prefix, &import))
                .filter(|import| css_files.contains_key(import))
                .collect();
            // The source model stores imports in sorted order. Cascade order is the link order
            // used while parsing, above.
            imports.sort();
            m::SourceFile {
                path: dom.path.clone(),
                language: m::Language::Html,
                sha256: sha256(dom.src.as_bytes()),
                imports,
            }
        })
        .collect();
    files.extend(css_files.into_iter().map(|(path, hash)| m::SourceFile {
        imports: font_intake.imports.get(&path).cloned().unwrap_or_default(),
        path,
        language: m::Language::Css,
        sha256: hash,
    }));
    files.sort_by(|a, b| a.path.cmp(&b.path));
    screens.sort_by(|a, b| a.id.cmp(&b.id));
    components.sort_by(|a, b| a.id.cmp(&b.id));
    edges.sort_by(|a, b| a.id.cmp(&b.id));
    edges.dedup_by(|a, b| a.id == b.id);
    let model = m::SourceModel {
        schema_version: m::SCHEMA_VERSION,
        extractor: m::Extractor {
            name: "dui-lang-html".into(),
            version: env!("CARGO_PKG_VERSION").into(),
        },
        files,
        screens,
        components,
        document_style,
        document_ancestry: Vec::new(),
        motion: vec![],
        animations: vec![],
        item_schemas: vec![],
        session_reads: vec![],
        session_writes: vec![],
        fetch_reads: vec![],
        tokens: vec![],
        edges,
        redirect_edges: Vec::new(),
        diagnostics,
        built_css_cascade: shared_cascade.map(|shared| shared.table),
        mock_values: Vec::new(),
        viewport_values: Vec::new(),
        environment: None,
        executed_document: None,
    };
    if let Err(errors) = m::validate(&model) {
        return Err(errors
            .into_iter()
            .map(|error| error.to_string())
            .collect::<Vec<_>>()
            .join("; "));
    }
    Ok(Extraction {
        model,
        assets: assets.into_values().collect(),
    })
}

/// Extract a source model and bounded local media assets from one static HTML entry served under
/// `site_root`. This is the single-entry form of [`extract_with_assets_in_root_entries`].
pub fn extract_with_assets_in_root(
    project: &Path,
    site_root: &Path,
    entry: &Path,
) -> Result<Extraction, String> {
    extract_with_assets_in_root_entries(project, site_root, &[entry])
}

/// Extract a source model and bounded local media assets from a static HTML entry.
///
/// `entry` may be project-relative or absolute. Linked same-project `.html` documents are read
/// breadth-first from literal anchors. At the site root, matching document URLs can additionally
/// identify unlinked directory indexes and anchor a local sitemap. Page scripts are analysed with the bounded first-visit
/// semantics documented for the source model; no browser or page process runs. Stylesheet facts come from local
/// `<link rel="stylesheet">` files and media conditions remain symbolic model conditions.
pub fn extract_with_assets(project: &Path, entry: &Path) -> Result<Extraction, String> {
    extract_entries(project, Path::new("."), &[entry], true)
}

/// Extract only the schema-v1 model. Use [`extract_with_assets`] when writing an archive.
pub fn extract(project: &Path, entry: &Path) -> Result<m::SourceModel, String> {
    extract_with_assets(project, entry).map(|extraction| extraction.model)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn font_bytes() -> Vec<u8> {
        let mut bytes = b"wOF2".to_vec();
        bytes.extend(std::iter::repeat_n(7u8, 32));
        bytes
    }

    fn write_font_page(root: &Path, css: &str) {
        fs::write(root.join("style.css"), css).expect("css");
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"><title>font</title></head><body><main><p>Mark</p></main></body></html>"#,
        )
        .expect("html");
    }

    static REMOTE_ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn seed_remote(cache: &Path, url: &str, content_type: &str, body: &[u8]) {
        // A font fetch is CORS-mode, so a font URL seeds the response to a request
        // carrying the document origin; offline replay finds it under the CORS cache key.
        let font_url = [".ttf", ".otf", ".woff", ".woff2"]
            .iter()
            .any(|ext| url.ends_with(ext));
        dui_built_css::remote::store(
            cache,
            &dui_built_css::remote::RemoteResource {
                url: url.to_owned(),
                final_url: url.to_owned(),
                status: 200,
                content_type: Some(content_type.to_owned()),
                access_control_allow_origin: Some("*".into()),
                request_origin: font_url.then(|| dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
                sha256: sha256(body),
                bytes: body.to_vec(),
                fetched_at: "2026-12-08T00:00:00Z".into(),
                replayed: false,
            },
        )
        .expect("remote cache entry");
    }

    fn remote_page(root: &Path, url: &str) {
        fs::write(root.join("local.css"), ".card { color: #00ff00; }").expect("local css");
        fs::write(
            root.join("index.html"),
            format!(
                r#"<!doctype html><html><head><style>.inline{{color:#000000}}</style><link rel="stylesheet" href="{url}"><link rel="stylesheet" href="./local.css"></head><body><main class="card">Hello</main></body></html>"#
            ),
        )
        .expect("html");
    }

    fn remote_env(cache: &Path) {
        // SAFETY: guarded by REMOTE_ENV_LOCK in every static remote stylesheet test.
        unsafe {
            std::env::set_var("DUI_REMOTE_CACHE", cache);
            std::env::set_var("DUI_OFFLINE", "1");
        }
    }

    fn clear_remote_env() {
        // SAFETY: paired with remote_env under REMOTE_ENV_LOCK.
        unsafe {
            std::env::remove_var("DUI_REMOTE_CACHE");
            std::env::remove_var("DUI_OFFLINE");
        }
    }

    #[test]
    fn inline_inputs_of_a_composed_value_keep_their_own_declarations() {
        use m::StyleProperty as P;
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let read = |css: &str| inline_style_declarations(css, &location, &mut Vec::new());
        let texts = |css: &str, property: P| {
            let mut texts: Vec<_> = read(css)
                .0
                .into_iter()
                .filter(|declaration| declaration.property == property)
                .map(|declaration| declaration.from.text)
                .collect();
            texts.dedup();
            texts
        };
        // Expansion composes them with the rules, so each one stays, also `none`.
        assert_eq!(
            texts("transform: none; scale: 2; rotate: 10deg", P::Transform),
            ["transform: none;", "scale: 2;", "rotate: 10deg;"]
        );
        assert_eq!(
            texts(
                "border-image-slice: 10; border: 1px solid; border-image-width: 3px",
                P::BorderImage
            ),
            [
                "border-image-slice: 10;",
                "border: 1px solid;",
                "border-image-width: 3px;"
            ]
        );
        assert!(read("border-image-slice: 10").2.is_empty());
        // The offset shorthand sets five longhands. Four have no model property yet, so they
        // stay visible, and a later declaration replaces an earlier one.
        let (style, unresolved, unmodeled) = read(
            "offset-path: path('M0 0 L9 0'); offset-distance: 50%; offset: path('M0 0 L5 0') 10%",
        );
        assert!(matches!(
            style.iter().rfind(|d| d.property == P::OffsetDistance),
            Some(m::StyleDeclaration { value: m::StyleValue::Length { value, .. }, .. })
                if *value == 10.0
        ));
        let mut names: Vec<_> = unmodeled.iter().map(|e| e.css_property.as_str()).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "offset-anchor",
                "offset-path",
                "offset-position",
                "offset-rotate"
            ]
        );
        assert!(unmodeled.iter().all(|entry| entry.text.contains("L5 0")));
        assert_eq!(unresolved.len(), 4);
        // An important declaration keeps its place (Chrome 161).
        let kept = read("offset-path: path('M0 0 L9 0') !important; offset: none").2;
        assert!(
            kept.iter()
                .any(|entry| entry.css_property == "offset-path" && entry.text.contains("L9 0"))
        );
    }

    #[test]
    fn inline_grid_projection_depends_on_the_typed_value() {
        use m::StyleProperty as P;
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let read = |raw: &str| {
            inline_style_declarations(
                &format!("grid-template-columns:{raw}"),
                &location,
                &mut Vec::new(),
            )
            .0
        };
        let explicit = read("2.25rem repeat(24, minmax(0px, 1fr)) !important");
        assert_eq!(explicit.len(), 1);
        assert_eq!(explicit[0].property, P::GridTemplateColumns);
        assert_eq!(explicit[0].important, Some(true));
        assert!(matches!(&explicit[0].value, m::StyleValue::Tracks{tracks} if tracks.len()==25));
        let responsive = read("repeat(auto-fit,minmax(90px,1fr))");
        assert_eq!(responsive.len(), 1);
        assert_eq!(responsive[0].property, P::GridColumnMinimum);
        assert_eq!(responsive[0].important, Some(false));
        assert!(matches!(
            responsive[0].value,
            m::StyleValue::Length {
                value: 90.0,
                unit: m::LengthUnit::Px
            }
        ));
        let unresolved = read("var(--unknown)");
        assert_eq!(unresolved.len(), 2);
        for property in [P::GridColumnMinimum, P::GridTemplateColumns] {
            assert!(
                unresolved.iter().any(|s| s.property == property
                    && matches!(s.value, m::StyleValue::Unresolved { .. })),
                "{unresolved:?}"
            );
        }
    }

    #[test]
    fn inline_background_uses_shared_layered_fill_composition() {
        use m::StyleProperty as P;
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let declarations = inline_style_declarations(
            "background-color: rgb(17, 24, 39); background-image: radial-gradient(#cecece 0.8px, transparent 0.8px); background-size: 20px 20px",
            &location,
            &mut Vec::new(),
        )
        .0;
        let value = |property| {
            declarations
                .iter()
                .find(|declaration| declaration.property == property)
                .map(|declaration| &declaration.value)
        };
        assert!(
            matches!(
                value(P::Background),
                Some(m::StyleValue::Color { value, .. }) if value == "#111827"
            ),
            "background color: {declarations:?}"
        );
        let Some(m::StyleValue::FillLayers { layers }) = value(P::FillLayers) else {
            panic!("background shorthand must compose fill layers: {declarations:?}")
        };
        assert_eq!(layers.len(), 1);
        assert_eq!(
            layers[0].size,
            Some(m::FillSize::Explicit {
                width: Some(m::LengthSum::px(20.0)),
                height: Some(m::LengthSum::px(20.0)),
            })
        );
        assert!(matches!(
            value(P::DotColor),
            Some(m::StyleValue::Color { value, .. }) if value == "#cecece"
        ));
        assert!(matches!(
            value(P::TileWidth),
            Some(m::StyleValue::Length {
                value: 20.0,
                unit: m::LengthUnit::Px
            })
        ));
        assert!(
            !declarations.iter().any(|declaration| matches!(
                &declaration.value,
                m::StyleValue::Unresolved { reason, .. }
                    if reason == "CSS value has no neutral typed representation for this property"
            )),
            "composition must not emit cross-projection placeholders: {declarations:?}"
        );
    }

    #[test]
    fn an_inline_corner_has_both_of_its_radii() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><body><div class="two" style="border-radius:30px / 10px"></div><div class="one" style="border-top-left-radius:5px"></div></body></html>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let document = &extraction
            .model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        let radii = |class: &str| {
            let element = find_class(document, class).expect(class);
            [
                m::StyleProperty::BorderTopLeftRadius,
                m::StyleProperty::BorderTopLeftRadiusY,
            ]
            .map(|property| {
                let mut declarations = element.style.iter();
                declarations
                    .find(|declaration| declaration.property == property)
                    .map(|declaration| declaration.value.clone())
            })
        };
        let px = |value| {
            Some(m::StyleValue::Length {
                value,
                unit: m::LengthUnit::Px,
            })
        };
        assert_eq!(radii("two"), [px(30.0), px(10.0)]);
        // One radius takes back the vertical one a style sheet may have given.
        let auto = Some(m::StyleValue::Keyword {
            value: "auto".into(),
        });
        assert_eq!(radii("one"), [px(5.0), auto]);
    }

    #[test]
    fn empty_inline_declaration_values_keep_the_model_valid() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><body><div class="bar" style="width:;transform:translateX(0%);"></div><div class="thumb" style="height: !important;--gap:;margin:;color:red"></div></body></html>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        m::validate(&extraction.model).expect("empty inline values must not invalidate the model");
        let root_node = &extraction
            .model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        let unresolved_text = |class: &str, property: m::StyleProperty| {
            find_class(root_node, class)
                .expect(class)
                .style
                .iter()
                .find(|declaration| declaration.property == property)
                .map(|declaration| {
                    if let m::StyleValue::Unresolved { text, .. } = &declaration.value {
                        Some(text.clone())
                    } else {
                        None
                    }
                })
        };
        assert_eq!(
            unresolved_text("bar", m::StyleProperty::Width),
            Some(Some("width: ;".into()))
        );
        let thumb = find_class(root_node, "thumb").expect("thumb");
        assert!(
            thumb.style.iter().any(
                |declaration| declaration.property == m::StyleProperty::Color
                    && !matches!(declaration.value, m::StyleValue::Unresolved { .. })
            ),
            "a later supported declaration survives: {thumb:#?}"
        );
        assert!(
            thumb.style.iter().all(|declaration| {
                !matches!(&declaration.value, m::StyleValue::Unresolved { text, .. } if text.trim().is_empty())
            }),
            "{thumb:#?}"
        );
    }

    #[test]
    fn inline_transform_origin_gives_each_axis_its_own_value() {
        let (style, unresolved, unmodeled) = inline_style_declarations(
            "transform-origin: 0 25% 4px",
            &m::Location {
                file: "x.html".into(),
                start: 0,
                end: 0,
                line: 1,
                column: 1,
            },
            &mut Vec::new(),
        );
        assert!(unresolved.is_empty() && unmodeled.is_empty());
        let values: Vec<_> = style
            .iter()
            .map(|d| (d.property, d.value.clone()))
            .collect();
        let length = |value, unit| m::StyleValue::Length { value, unit };
        assert_eq!(
            values,
            [
                (
                    m::StyleProperty::TransformOriginX,
                    length(0.0, m::LengthUnit::Px)
                ),
                (
                    m::StyleProperty::TransformOriginY,
                    length(25.0, m::LengthUnit::Percent)
                ),
                (
                    m::StyleProperty::TransformOriginZ,
                    length(4.0, m::LengthUnit::Px)
                ),
            ]
        );
    }

    #[test]
    fn inline_reflections_and_mask_box_images_are_read() {
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let read = |inline: &str| inline_style_declarations(inline, &location, &mut Vec::new());
        let (style, unresolved, unmodeled) = read("-webkit-box-reflect: right 3px");
        assert!(
            unresolved.is_empty() && unmodeled.is_empty(),
            "{unmodeled:#?}"
        );
        assert!(matches!(
            style.as_slice(),
            [m::StyleDeclaration {
                property: m::StyleProperty::Reflection,
                value: m::StyleValue::Reflection {
                    direction: m::ReflectionDirection::Right,
                    ..
                },
                ..
            }]
        ));
        // The mask box image declarations wait for the cascade, which composes them with
        // the stylesheet's parts, one longhand at a time.
        let (style, unresolved, unmodeled) = read(
            "-webkit-mask-box-image: url(a.png) 10 / 4px; -webkit-mask-box-image-repeat: round",
        );
        assert!(
            unresolved.is_empty() && unmodeled.is_empty(),
            "{unmodeled:#?}"
        );
        assert!(
            style.iter().all(|declaration| {
                declaration.property == m::StyleProperty::MaskBorder
                    && matches!(&declaration.value, m::StyleValue::Unresolved { reason, .. }
                        if reason == dui_css::syntax::INLINE_COMPOSITION_REASON)
            }) && !style.is_empty(),
            "{style:#?}"
        );
    }

    #[test]
    fn inline_style_declarations_track_parsed_importance() {
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let (style, unresolved, _) = inline_style_declarations(
            "color: red !important; width: 10px; opacity: 0.5 !\\69 mportant",
            &location,
            &mut Vec::new(),
        );
        assert!(unresolved.is_empty(), "{unresolved:#?}");
        let importance = |property| {
            style
                .iter()
                .find(|declaration| declaration.property == property)
                .map(|declaration| declaration.important)
        };
        assert_eq!(importance(m::StyleProperty::Color), Some(Some(true)));
        assert_eq!(importance(m::StyleProperty::Width), Some(Some(false)));
        assert_eq!(importance(m::StyleProperty::Opacity), Some(Some(true)));
    }

    #[test]
    fn inline_font_writes_a_numeric_weight_and_resets_size_adjust_in_order() {
        let location = m::Location {
            file: "index.html".into(),
            line: 1,
            column: 1,
            start: 0,
            end: 1,
        };
        let last = |css: &str, property| {
            let (style, unresolved, _) = inline_style_declarations(css, &location, &mut Vec::new());
            assert!(unresolved.is_empty(), "{unresolved:#?}");
            style
                .iter()
                .rfind(|declaration| declaration.property == property)
                .map(|declaration| declaration.value.clone())
        };
        let none = m::StyleValue::Keyword {
            value: "none".into(),
        };
        let css = "font-size-adjust:.6;font:bold 20px Arial";
        assert_eq!(last(css, m::StyleProperty::FontSizeAdjust), Some(none));
        assert_eq!(
            last(css, m::StyleProperty::FontWeight),
            Some(m::StyleValue::Number { value: 700.0 })
        );
        let css = "font:20px Arial;font-size-adjust:.6";
        assert_eq!(
            last(css, m::StyleProperty::FontSizeAdjust),
            Some(m::StyleValue::Number { value: 0.6 })
        );
        assert_eq!(
            last(css, m::StyleProperty::FontWeight),
            Some(m::StyleValue::Number { value: 400.0 })
        );
        let keyword = |value: &str| {
            Some(m::StyleValue::Keyword {
                value: value.into(),
            })
        };
        assert_eq!(
            last("font:initial", m::StyleProperty::FontWeight),
            Some(m::StyleValue::Number { value: 400.0 })
        );
        assert_eq!(
            last("font:initial", m::StyleProperty::FontSize),
            keyword("medium")
        );
        assert_eq!(
            last("font-style:unset", m::StyleProperty::FontStyle),
            keyword("inherit")
        );
    }

    #[test]
    fn static_elements_keep_facts_without_materializing_stylesheet_declarations() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(
            dir.path().join("style.css"),
            ".card { width: 42px; color: #123456; }",
        )
        .expect("css");
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"></head><body><main class="card" data-kind="hero" style="margin-top: 4px"></main></body></html>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(dir.path(), Path::new("index.html")).expect("extract");
        assert!(
            extraction
                .model
                .built_css_cascade
                .as_ref()
                .is_some_and(|cascade| cascade.rules.iter().any(|rule| rule.selector == ".card")),
            "the shared cascade table keeps the compiled rule"
        );
        let root_node = &extraction
            .model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        let element = find_class(root_node, "card").expect("card");
        assert_eq!(class_list(element), ["card"]);
        assert!(element.props.get("data-kind").and_then(literal_str) == Some("hero"));
        assert!(
            element.style.iter().any(|declaration| declaration.property
                == m::StyleProperty::MarginTop
                && declaration.from.syntax == m::StyleSyntax::Inline),
            "inline style attributes stay as inline declarations: {element:#?}"
        );
        assert!(
            !element
                .style
                .iter()
                .any(|declaration| declaration.from.syntax == m::StyleSyntax::Stylesheet),
            "stylesheet winners must come from the shared cascade during expansion: {element:#?}"
        );
        let evidence = &extraction
            .model
            .document_style
            .as_ref()
            .expect("document style")
            .style_evidence;
        assert!(
            evidence.iter().any(|entry| entry.screen == "route:/"
                && entry
                    .observed
                    .contains(&m::StyleEvidenceKind::ClassAttribute)
                && entry
                    .observed
                    .contains(&m::StyleEvidenceKind::StyleAttribute)
                && entry
                    .observed
                    .contains(&m::StyleEvidenceKind::StylesheetLink)
                && entry.unreadable_stylesheets.is_empty()),
            "static extraction records the style-bearing input it read: {evidence:#?}"
        );
    }

    #[test]
    fn unreadable_linked_stylesheet_is_screen_level_incomplete_evidence() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        // SAFETY: this test restores the variable before returning.
        unsafe { std::env::set_var("DUI_OFFLINE", "1") };
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html><html><head><link rel="stylesheet" href="https://cdn.example.test/site.css"></head><body><main class="card">Hello</main></body></html>"#,
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        unsafe { std::env::remove_var("DUI_OFFLINE") };
        let evidence = &model
            .document_style
            .as_ref()
            .expect("document style")
            .style_evidence;
        let entry = evidence
            .iter()
            .find(|entry| entry.screen == "route:/")
            .expect("entry evidence");
        assert!(
            entry
                .observed
                .contains(&m::StyleEvidenceKind::StylesheetLink)
                && entry
                    .observed
                    .contains(&m::StyleEvidenceKind::ClassAttribute),
            "{entry:#?}"
        );
        assert_eq!(entry.unreadable_stylesheets.len(), 1);
        assert_eq!(
            entry.unreadable_stylesheets[0].href,
            "https://cdn.example.test/site.css"
        );
        assert!(
            entry.unreadable_stylesheets[0].reason.contains("offline"),
            "{entry:#?}"
        );
    }

    #[test]
    fn unreadable_linked_stylesheet_is_a_positioned_unknown_cascade_sheet() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        // SAFETY: this test restores the variable before returning.
        unsafe { std::env::set_var("DUI_OFFLINE", "1") };
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html><html><head><link rel="stylesheet" href="https://cdn.example.test/site.css"><link rel="stylesheet" href="./style.css"></head><body><main class="card">Hello</main></body></html>"#,
        )
        .expect("html");
        fs::write(dir.path().join("style.css"), ".card { width: 42px; }").expect("css");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        unsafe { std::env::remove_var("DUI_OFFLINE") };
        let cascade = model.built_css_cascade.as_ref().expect("cascade");
        assert_eq!(cascade.unknown_sheets.len(), 1, "{cascade:#?}");
        assert_eq!(cascade.unknown_sheets[0].position, 0);
        assert_eq!(
            cascade.unknown_sheets[0].href.as_deref(),
            Some("https://cdn.example.test/site.css")
        );
        assert!(
            cascade.unknown_sheets[0]
                .reason
                .contains("offline: the remote resource cache has no copy"),
            "{:#?}",
            cascade.unknown_sheets[0]
        );
    }

    #[test]
    fn cached_remote_stylesheet_enters_the_html_cascade_and_records_provenance() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        let cache = tempfile::tempdir().expect("cache");
        let url = "https://cdn.example.test/site.css";
        remote_page(dir.path(), url);
        seed_remote(cache.path(), url, "text/css", b".card { color: #0000ff; }");
        remote_env(cache.path());
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        clear_remote_env();
        let cascade = model.built_css_cascade.as_ref().expect("cascade");
        assert!(
            cascade.unknown_sheets.is_empty(),
            "{:#?}",
            cascade.unknown_sheets
        );
        assert!(
            cascade.rules.iter().any(|rule| {
                rule.declarations.iter().any(|declaration| {
                    declaration
                        .from
                        .location
                        .file
                        .starts_with("remote-stylesheet/")
                })
            }),
            "remote rules participate in the shared cascade"
        );
        let document = model.document_style.as_ref().expect("document");
        let resource = document
            .remote_resources
            .iter()
            .find(|resource| resource.url == url)
            .expect("stylesheet provenance");
        assert_eq!(resource.final_url, url);
        assert_eq!(resource.content_type.as_deref(), Some("text/css"));
        assert!(document.style_evidence.iter().any(|evidence| {
            evidence.readable_stylesheets.iter().any(|sheet| {
                sheet.href.as_deref() == Some(url)
                    && sheet
                        .cascade_file
                        .as_deref()
                        .is_some_and(|path| path.starts_with("remote-stylesheet/"))
            })
        }));
    }

    #[test]
    fn uncached_offline_remote_stylesheet_keeps_html_position_and_reason() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        let cache = tempfile::tempdir().expect("cache");
        let url = "https://cdn.example.test/missing.css";
        remote_page(dir.path(), url);
        remote_env(cache.path());
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        clear_remote_env();
        let cascade = model.built_css_cascade.as_ref().expect("cascade");
        let sheet = cascade
            .unknown_sheets
            .iter()
            .find(|sheet| sheet.href.as_deref() == Some(url))
            .expect("unknown remote sheet");
        assert_eq!(sheet.position, 1, "the inline style owner is position zero");
        assert!(
            sheet
                .reason
                .contains("offline: the remote resource cache has no copy")
        );
    }

    #[test]
    fn cached_non_css_remote_stylesheet_is_a_known_failed_html_load() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        let cache = tempfile::tempdir().expect("cache");
        let url = "https://cdn.example.test/not-css.css";
        remote_page(dir.path(), url);
        seed_remote(cache.path(), url, "text/plain", b"not css");
        remote_env(cache.path());
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        clear_remote_env();
        let cascade = model.built_css_cascade.as_ref().expect("cascade");
        assert!(
            cascade
                .unknown_sheets
                .iter()
                .all(|sheet| sheet.href.as_deref() != Some(url)),
            "a browser certainly refuses the sheet, so it adds no unknown rules"
        );
        assert!(
            model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "stylesheet-load-failed"
                    && diagnostic.message.contains(url)
                    && diagnostic.message.contains("not text/css: text/plain")
            }),
            "{:#?}",
            model.diagnostics
        );
        let document = model.document_style.as_ref().expect("document");
        assert_eq!(
            document
                .remote_resources
                .iter()
                .find(|resource| resource.url == url)
                .and_then(|resource| resource.content_type.as_deref()),
            Some("text/plain")
        );
    }

    #[test]
    fn cached_remote_import_with_rules_keeps_html_owner_unknown_and_provenance() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        let cache = tempfile::tempdir().expect("cache");
        let url = "https://cdn.example.test/owner.css";
        let import = "https://cdn.example.test/imported.css";
        remote_page(dir.path(), url);
        seed_remote(
            cache.path(),
            url,
            "text/css",
            format!("@import url(\"{import}\");\n.card{{color:#0000ff}}").as_bytes(),
        );
        seed_remote(
            cache.path(),
            import,
            "text/css",
            b".imported{color:#ff0000}",
        );
        remote_env(cache.path());
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        clear_remote_env();
        let cascade = model.built_css_cascade.as_ref().expect("cascade");
        let sheet = cascade
            .unknown_sheets
            .iter()
            .find(|sheet| sheet.href.as_deref() == Some(url))
            .expect("owner unknown sheet");
        assert_eq!(sheet.position, 1);
        assert!(sheet.reason.contains("remote @import") && sheet.reason.contains(import));
        let document = model.document_style.as_ref().expect("document");
        for wanted in [url, import] {
            assert!(
                document
                    .remote_resources
                    .iter()
                    .any(|resource| resource.url == wanted
                        && resource.final_url == wanted
                        && resource.sha256.len() == 64),
                "missing provenance for {wanted}: {:#?}",
                document.remote_resources
            );
        }
    }

    #[test]
    fn executable_scripts_keep_static_class_and_mount_evidence_closed() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html><html class="shell"><head><script>document.body.dataset.ready = "1";</script></head><body><main class="reveal base"></main></body></html>"#,
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.clone().expect("document style");
        assert!(
            document.mount_ancestors.iter().all(|facts| facts.closed),
            "executable document scripts do not open static mount ancestors: {document:#?}"
        );
        let root_node = &model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        let element = find_class(root_node, "reveal").expect("reveal element");
        assert!(
            element.class_evidence.is_none(),
            "static class attributes are closed authored evidence: {element:#?}"
        );
        assert!(
            element.prop_sources.is_empty(),
            "script presence alone must not open static attributes: {element:#?}"
        );
    }

    #[test]
    fn script_free_static_documents_keep_closed_evidence() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html><html><body><main class="card"></main></body></html>"#,
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.clone().expect("document style");
        assert!(
            document.mount_ancestors.iter().all(|facts| facts.closed),
            "script-free mount ancestors stay closed: {document:#?}"
        );
        let root_node = &model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        let element = find_class(root_node, "card").expect("card element");
        assert!(element.class_evidence.is_none());
        assert!(element.prop_sources.is_empty());
    }

    #[test]
    fn directory_documents_keep_their_linked_and_inline_font_faces() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(dir.path().join("brand.woff2"), font_bytes()).expect("font");
        fs::write(
            dir.path().join("style.css"),
            r#"@font-face { font-family: "Linked"; src: url(brand.woff2) format("woff2"); }"#,
        )
        .expect("css");
        fs::write(
            dir.path().join("index.html"),
            r#"<!doctype html><html><head><title>t</title><link rel="stylesheet" href="style.css"><style>@font-face { font-family: Inline; src: url(brand.woff2); }</style></head><body><p>Mark</p></body></html>"#,
        )
        .expect("html");
        let model = extract_directory(dir.path(), Path::new("."))
            .expect("extract")
            .model;
        let document = model.document_style.expect("document");
        let families: Vec<_> = document
            .font_faces
            .iter()
            .map(|face| face.family.as_str())
            .collect();
        assert_eq!(families, ["Inline", "Linked"], "{:#?}", document.font_faces);
    }

    #[test]
    fn font_face_settings_sources_and_palettes_are_recorded_in_cascade_order() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(dir.path().join("brand.woff2"), font_bytes()).expect("font");
        write_font_page(
            dir.path(),
            r#"@font-face { font-family: Late; src: url(brand.woff2); }
@font-face { font-family: Brand; src: local("Brand Sans Regular"), url(brand.woff2) format("woff2") tech(color-COLRv1); size-adjust: 110%; ascent-override: 90%; descent-override: 20%; line-gap-override: 0%; font-feature-settings: "ss01"; font-variation-settings: "wght" 650; }
@font-palette-values --Ink { font-family: Brand; base-palette: 1; override-colors: 0 red; }
"#,
        );
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        m::validate(&model).expect("valid model");
        let document = model.document_style.expect("document");
        let brand = document
            .font_faces
            .iter()
            .find(|face| face.family == "Brand")
            .expect("brand");
        assert_eq!(brand.order, Some(1));
        assert_eq!(brand.settings.size_adjust.as_deref(), Some("110%"));
        assert_eq!(brand.settings.ascent_override.as_deref(), Some("90%"));
        assert_eq!(brand.settings.descent_override.as_deref(), Some("20%"));
        assert_eq!(brand.settings.line_gap_override.as_deref(), Some("0%"));
        assert_eq!(brand.settings.feature_settings.as_deref(), Some("\"ss01\""));
        assert_eq!(
            brand.settings.variation_settings.as_deref(),
            Some("\"wght\" 650")
        );
        assert!(matches!(
            &brand.sources[0],
            m::FontSource::Local { name } if name == "Brand Sans Regular"
        ));
        assert!(matches!(
            &brand.sources[1],
            m::FontSource::Asset { tech, .. } if tech == &["color-colrv1"]
        ));
        let palette = &document.font_palette_values[0];
        assert_eq!(palette.name, "--Ink");
        assert_eq!(palette.family.as_deref(), Some("Brand"));
        assert_eq!(palette.base_palette.as_deref(), Some("1"));
        assert_eq!(palette.override_colors.as_deref(), Some("0 red"));
    }

    #[test]
    fn local_font_face_records_descriptors_and_archive_source() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        let cache = tempfile::tempdir().expect("cache");
        remote_env(cache.path());
        fs::write(dir.path().join("fixture-sans.woff2"), font_bytes()).expect("font");
        write_font_page(
            dir.path(),
            r#"@font-face { font-family: "Fixture Sans"; src: url("./fixture-sans.woff2") format("woff2"), url("https://fonts.example.com/demo.woff2") format("woff2"); font-weight: 400; font-style: normal; unicode-range: U+0000-00FF; }
html, body { background: #112233; color: #abcdef; font-family: "Fixture Sans", sans-serif; font-size: 16px; }
"#,
        );
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.clone().expect("document");
        assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
        let face = &document.font_faces[0];
        assert_eq!(face.family, "Fixture Sans");
        assert_eq!(face.weight.as_deref(), Some("400"));
        assert_eq!(face.style.as_deref(), Some("normal"));
        assert_eq!(face.unicode_range.as_deref(), Some("U+0000-00FF"));
        assert_eq!(face.stylesheet.as_deref(), Some("style.css"));
        assert_eq!(face.sources.len(), 2);
        match &face.sources[0] {
            m::FontSource::Asset {
                path,
                asset,
                sha256,
                bytes,
                format,
                license,
                ..
            } => {
                assert_eq!(path, "fixture-sans.woff2");
                assert_eq!(asset, &format!("asset-{sha256}.woff2"));
                assert_eq!(*bytes, 36);
                assert_eq!(format.as_deref(), Some("woff2"));
                assert!(license.is_none());
            }
            other => panic!("local source first: {other:?}"),
        }
        assert!(matches!(
            &face.sources[1],
            m::FontSource::External { url, asset: None, .. } if url == "https://fonts.example.com/demo.woff2"
        ));
        assert!(
            model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "unsupported-font-resource"
                    && diagnostic
                        .message
                        .contains("offline: the remote resource cache has no copy")
            }),
            "{:#?}",
            model.diagnostics
        );
        let again = extract(dir.path(), Path::new("index.html")).expect("fresh");
        clear_remote_env();
        assert_eq!(model, again);
    }

    #[test]
    fn initial_linked_stylesheets_do_not_consume_the_imported_sheet_bound() {
        let dir = tempfile::tempdir().expect("temp");
        let mut head = String::new();
        for index in 0..33 {
            let name = format!("sheet-{index}.css");
            fs::write(dir.path().join(&name), ".card{color:#0000ff}").expect("css");
            head.push_str(&format!(r#"<link rel="stylesheet" href="./{name}">"#));
        }
        fs::write(
            dir.path().join("index.html"),
            format!(
                r#"<!doctype html><html><head>{head}</head><body><main class="card">Mark</main></body></html>"#
            ),
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        assert!(
            !model.diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains("stylesheet nesting exceeds the bounded font scan")),
            "initial linked sheets must not hit the imported-sheet bound: {:?}",
            model.diagnostics
        );
    }

    #[test]
    fn static_font_face_screen_evidence_comes_from_owner_facts() {
        let css = r#"@font-face{font-family:"Evidence Sans";src:url("./fixture-sans.woff2") format("woff2")}"#;
        let case = |head: &str| {
            let dir = tempfile::tempdir().expect("temp");
            fs::write(dir.path().join("fixture-sans.woff2"), font_bytes()).expect("font");
            fs::write(dir.path().join("style.css"), css).expect("css");
            fs::write(
                dir.path().join("index.html"),
                format!(
                    r#"<!doctype html><html><head>{head}</head><body><p>Evidence text</p></body></html>"#
                ),
            )
            .expect("html");
            let model = extract(dir.path(), Path::new("index.html")).expect("extract");
            let face = model
                .document_style
                .as_ref()
                .and_then(|document| document.font_faces.first())
                .expect("font face")
                .clone();
            (face, model)
        };

        let (inline, _) = case(&format!("<style>{css}</style>"));
        assert_eq!(
            inline.screen_evidence.as_ref().map(|e| e.status),
            Some(m::FontFaceScreenApplicability::Applies),
            "{inline:#?}"
        );
        assert_eq!(
            inline
                .screen_evidence
                .as_ref()
                .and_then(|e| e.owner_has_event_handler),
            Some(false)
        );

        let (print, _) = case(r#"<link rel="stylesheet" href="./style.css" media="print">"#);
        assert_eq!(
            print.screen_evidence.as_ref().map(|e| e.status),
            Some(m::FontFaceScreenApplicability::DoesNotApply),
            "{print:#?}"
        );
        assert!(
            print
                .screen_evidence
                .as_ref()
                .and_then(|e| e.reason.as_deref())
                .is_some_and(|reason| reason.contains("screen medium"))
        );

        let (gated, model) = case(
            r#"<link rel="stylesheet" href="./style.css" media="print" onload="this.removeAttribute('media')">"#,
        );
        let evidence = gated.screen_evidence.as_ref().expect("screen evidence");
        assert_eq!(
            evidence.status,
            m::FontFaceScreenApplicability::Unknown,
            "{gated:#?}"
        );
        assert_eq!(evidence.owner_has_event_handler, Some(true));
        assert!(
            evidence
                .reason
                .as_deref()
                .is_some_and(|reason| reason.contains("event handler")),
            "{evidence:#?}"
        );
        assert!(
            !model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("event handler")),
            "the owner fact is carried on the face, not guessed as a diagnostic: {model:#?}"
        );
    }

    #[test]
    fn remote_import_without_a_cache_copy_stays_external_evidence() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        let cache = tempfile::tempdir().expect("cache");
        remote_env(cache.path());
        write_font_page(
            dir.path(),
            r#"@import url("https://cdn.example.test/example/fonts.css");
html, body { background: #112233; }
"#,
        );
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        clear_remote_env();
        let document = model.document_style.clone().expect("document");
        assert!(document.font_faces.is_empty());
        assert_eq!(
            document.external_stylesheets,
            vec!["https://cdn.example.test/example/fonts.css".to_owned()]
        );
        assert!(
            model.diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "unsupported-font-resource"
                    && diagnostic.message.contains("cdn.example.test")
                    && diagnostic
                        .message
                        .contains("offline: the remote resource cache has no copy")
            }),
            "{:#?}",
            model.diagnostics
        );
    }

    #[test]
    fn cached_remote_font_faces_bind_with_provenance_offline() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        let cache = tempfile::tempdir().expect("cache");
        let sheet_url = "https://cdn.example.test/fonts/sheet.css";
        let font_url = "https://cdn.example.test/fonts/face.woff2";
        let sheet = r#"@font-face { font-family: "Remote Sans"; src: url("./face.woff2") format("woff2"); font-weight: 400; }"#;
        seed_remote(cache.path(), sheet_url, "text/css", sheet.as_bytes());
        seed_remote(cache.path(), font_url, "font/woff2", &font_bytes());
        remote_env(cache.path());
        fs::write(
            dir.path().join("index.html"),
            format!(
                r#"<!doctype html><html><head><link rel="stylesheet" href="{sheet_url}"><style>
@font-face {{ font-family: "Inline Remote"; src: url("{font_url}") format("woff2"); }}
</style></head><body><main><p>Mark</p></main></body></html>"#
            ),
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let again = extract(dir.path(), Path::new("index.html")).expect("fresh");
        clear_remote_env();
        assert_eq!(model, again, "cache replay is deterministic");
        let document = model.document_style.clone().expect("document");
        assert_eq!(document.font_faces.len(), 2, "{:#?}", document.font_faces);
        let font_sha = sha256(&font_bytes());
        for family in ["Remote Sans", "Inline Remote"] {
            let face = document
                .font_faces
                .iter()
                .find(|face| face.family == family)
                .expect("face");
            let m::FontSource::External {
                url,
                asset,
                sha256: source_sha,
                bytes,
                retrieved_url,
                ..
            } = &face.sources[0]
            else {
                panic!("materialized external source: {face:#?}")
            };
            assert_eq!(url, font_url);
            assert_eq!(
                asset.as_deref(),
                Some(format!("asset-{font_sha}.woff2").as_str())
            );
            assert_eq!(source_sha.as_deref(), Some(font_sha.as_str()));
            assert_eq!(*bytes, Some(font_bytes().len() as u64));
            assert_eq!(retrieved_url.as_deref(), Some(font_url));
            assert_eq!(
                face.screen_evidence.as_ref().map(|e| e.status),
                Some(m::FontFaceScreenApplicability::Applies),
                "{face:#?}"
            );
        }
        let linked = document
            .font_faces
            .iter()
            .find(|face| face.family == "Remote Sans")
            .expect("linked face");
        assert_eq!(linked.stylesheet.as_deref(), Some(sheet_url));
        assert_eq!(
            linked.stylesheet_sha256.as_deref(),
            Some(sha256(sheet.as_bytes()).as_str())
        );
        for (url, kind) in [
            (sheet_url, m::RemoteResourceKind::Stylesheet),
            (font_url, m::RemoteResourceKind::Font),
        ] {
            assert!(
                document
                    .remote_resources
                    .iter()
                    .any(|record| record.url == url && record.kind == kind),
                "missing {kind:?} provenance for {url}: {:#?}",
                document.remote_resources
            );
        }
        assert!(
            !model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "unsupported-font-resource"),
            "{:#?}",
            model.diagnostics
        );
    }

    #[test]
    fn remote_font_failures_stay_evidence_with_their_reasons() {
        let _guard = REMOTE_ENV_LOCK.lock().expect("remote env lock");
        let dir = tempfile::tempdir().expect("temp");
        let cache = tempfile::tempdir().expect("cache");
        // One response is a successful fetch whose bytes do not match their container;
        // the other URL has no cache copy at all. Both stay evidence, each with its reason.
        let bad_url = "https://cdn.example.test/fonts/not-a-font.woff2";
        seed_remote(cache.path(), bad_url, "font/woff2", b"not-a-font");
        remote_env(cache.path());
        write_font_page(
            dir.path(),
            r#"@font-face { font-family: "Bad"; src: url("https://cdn.example.test/fonts/not-a-font.woff2") format("woff2"); }
@font-face { font-family: "Missing"; src: url("https://cdn.example.test/fonts/missing.woff2") format("woff2"); }
@font-face { font-family: "Plain"; src: url("http://cdn.example.test/fonts/http.woff2") format("woff2"); }
html { color: black; }
"#,
        );
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        clear_remote_env();
        let document = model.document_style.clone().expect("document");
        for face in &document.font_faces {
            assert!(
                face.sources
                    .iter()
                    .all(|source| matches!(source, m::FontSource::External { asset: None, .. })),
                "failures never materialize: {face:#?}"
            );
        }
        let messages: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "unsupported-font-resource")
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        for needle in [
            "font bytes are empty or do not match their content type",
            "offline: the remote resource cache has no copy",
            "only public HTTPS font resources are materialized",
        ] {
            assert!(
                messages.iter().any(|message| message.contains(needle)),
                "missing {needle}: {messages:#?}"
            );
        }
        // The successful-but-invalid response is still provenance; the cache miss is not.
        let document_style = model.document_style.as_ref().expect("document");
        assert!(
            document_style
                .remote_resources
                .iter()
                .any(|record| record.url == bad_url && record.kind == m::RemoteResourceKind::Font),
            "{:#?}",
            document_style.remote_resources
        );
        assert!(
            !document_style
                .remote_resources
                .iter()
                .any(|record| record.url.contains("missing.woff2")),
            "{:#?}",
            document_style.remote_resources
        );
    }

    #[test]
    fn missing_escaped_bad_type_remote_and_local_sources_stay_negative() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(dir.path().join("broken.woff2"), b"not-a-font").expect("bad");
        fs::write(dir.path().join("fixture-sans.woff2"), font_bytes()).expect("font");
        write_font_page(
            dir.path(),
            r#"@font-face { font-family: "Missing"; src: url("./missing.woff2") format("woff2"); }
@font-face { font-family: "Broken"; src: url("./broken.woff2"); }
@font-face { font-family: "Outside"; src: url("../secret.woff2"); }
@font-face { font-family: "Legacy"; src: url("./mark.eot"); }
/* @font-face { font-family: "Hidden"; src: url("./missing.woff2"); } */
@font-face { font-family: "Noted"; src: local("Noted Sans"), url("./fixture-sans.woff2") format("woff2"); }
html { color: black; }
"#,
        );
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.clone().expect("document");
        assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
        assert_eq!(document.font_faces[0].family, "Noted");
        // A local() name is a source of its own; the archive holds no bytes for it.
        assert!(matches!(
            &document.font_faces[0].sources[0],
            m::FontSource::Local { name } if name == "Noted Sans"
        ));
        let messages: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "unsupported-font-resource")
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        for needle in [
            "missing.woff2",
            "broken.woff2",
            "../secret.woff2",
            "mark.eot",
        ] {
            assert!(
                messages.iter().any(|message| message.contains(needle)),
                "missing {needle}: {messages:#?}"
            );
        }
        assert!(!messages.iter().any(|message| message.contains("Hidden")));
    }

    #[test]
    fn local_imports_are_scanned_and_recorded_deterministically() {
        let dir = tempfile::tempdir().expect("temp");
        fs::create_dir(dir.path().join("fonts")).expect("dir");
        fs::write(dir.path().join("fonts/a.woff2"), font_bytes()).expect("a");
        let mut other = font_bytes();
        other.push(9);
        fs::write(dir.path().join("fonts/b.woff2"), other).expect("b");
        fs::write(
            dir.path().join("extra.css"),
            r#"@font-face { font-family: "Second"; src: url("./fonts/b.woff2") format("woff2"); font-style: italic; }"#,
        )
        .expect("extra");
        write_font_page(
            dir.path(),
            r#"@import "./extra.css";
@font-face { font-family: "First"; src: url("./fonts/a.woff2") format("woff2"); font-weight: 700; }
html { color: black; }
"#,
        );
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        let document = model.document_style.clone().expect("document");
        let mut families: Vec<_> = document
            .font_faces
            .iter()
            .map(|face| face.family.as_str())
            .collect();
        families.sort();
        assert_eq!(families, ["First", "Second"]);
        let style = model
            .files
            .iter()
            .find(|file| file.path == "style.css")
            .expect("style");
        assert_eq!(style.imports, vec!["extra.css"]);
        assert!(model.files.iter().any(|file| file.path == "extra.css"));
        let again = extract(dir.path(), Path::new("index.html")).expect("fresh");
        assert_eq!(model, again);
    }

    #[test]
    fn font_units_fixture_parses_every_font_relative_unit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/font-units");
        let extraction = extract_with_assets(&root, Path::new("index.html")).expect("extract");
        let cascade = extraction
            .model
            .built_css_cascade
            .as_ref()
            .expect("built CSS cascade");
        let mut seen = Vec::new();
        for rule in &cascade.rules {
            for declaration in &rule.declarations {
                for longhand in &declaration.longhands {
                    if let m::StyleValue::Length { unit, .. } = longhand.value {
                        seen.push(unit);
                    }
                }
            }
        }
        for unit in [
            m::LengthUnit::Ch,
            m::LengthUnit::Ex,
            m::LengthUnit::Cap,
            m::LengthUnit::Ic,
            m::LengthUnit::Lh,
            m::LengthUnit::Rlh,
        ] {
            assert!(seen.contains(&unit), "missing {unit:?} in {seen:?}");
        }
    }

    #[test]
    fn preserves_entities_and_inline_boundaries() {
        let dom = parse_html(
            "index.html",
            "<td>CLI &amp; <b>MCP</b> <i>Reference</i>&copy;&#x21; &amp;lt;</td>".into(),
        )
        .expect("parse");
        let text: String = dom
            .nodes
            .iter()
            .filter_map(|node| node.text.as_deref())
            .collect();
        assert_eq!(text, "CLI & MCP Reference©! &lt;");
    }

    #[test]
    fn extracts_links_tables_images_and_dialogs() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::create_dir_all(root.join("assets")).expect("assets");
        fs::write(
            root.join("assets/pixel.png"),
            b"\x89PNG\r\n\x1a\n0123456789",
        )
        .expect("png");
        fs::write(
            root.join("style.css"),
            ":root{--bg:#000}body{margin:0;background-color:var(--bg)}table{border-collapse:collapse}.card{display:flex;gap:8px}@media (max-width: 600px){.card{flex-direction:column}}",
        )
        .expect("css");
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html data-theme="dark"><head><link rel="stylesheet" href="./style.css"><title>Home</title></head><body><nav><a href="./about.html">About</a></nav><main class="card"><h1>Hello</h1><img src="./assets/pixel.png" alt="Pixel"><table><thead><tr><th>Name</th></tr></thead><tbody><tr><td>One</td></tr></tbody></table><button aria-controls="info">Open</button><dialog id="info" aria-label="Info"><p>Details</p></dialog></main></body></html>"#,
        )
        .expect("html");
        fs::write(
            root.join("about.html"),
            "<!doctype html><title>About</title><body><a href=\"./\">Home</a></body>",
        )
        .expect("about");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        assert!(
            extraction
                .model
                .screens
                .iter()
                .any(|s| s.route.as_deref() == Some("/"))
        );
        assert!(
            extraction
                .model
                .screens
                .iter()
                .any(|s| s.route.as_deref() == Some("/about.html"))
        );
        assert!(
            extraction
                .model
                .screens
                .iter()
                .any(|s| s.route.as_deref() == Some("/#overlay:info"))
        );
        assert!(
            extraction
                .model
                .edges
                .iter()
                .any(|e| e.kind == m::EdgeKind::Present)
        );
        assert_eq!(extraction.assets.len(), 1);
        let json = extraction.model.to_json().expect("json");
        assert!(json.contains("\"table\""));
        assert!(json.contains("assetSrc"));
    }

    #[test]
    fn an_open_dialog_is_shown_on_its_page_and_a_closed_one_is_a_screen_of_its_own() {
        let temp = tempfile::tempdir().expect("tempdir");
        fs::write(
            temp.path().join("index.html"),
            r#"<!doctype html><title>Home</title><body><dialog id="shown" open>One</dialog><dialog id="hidden">Two</dialog></body>"#,
        )
        .expect("html");
        let extraction =
            extract_with_assets(temp.path(), Path::new("index.html")).expect("extract");
        let model = &extraction.model;
        let routes = model.screens.iter().filter_map(|s| s.route.as_deref());
        assert_eq!(routes.collect::<Vec<_>>(), ["/", "/#overlay:hidden"]);
        let page = model
            .components
            .iter()
            .find(|c| c.id.ends_with("#document"));
        let page = serde_json::to_string(page.expect("page")).expect("json");
        assert!(page.contains("One"));
        assert!(!page.contains("Two"));
    }

    #[test]
    fn mount_ancestors_keep_static_facts_closed_when_script_values_are_unproven() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::write(root.join("style.css"), ".font-app{font-family:serif}").expect("css");
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html class="dark" data-theme="dark"><head><link rel="stylesheet" href="./style.css"><script>document.documentElement.setAttribute("class", window.theme);</script></head><body class="font-app"><main>Hello</main></body></html>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let document = extraction.model.document_style.expect("document style");
        let html = document
            .mount_ancestors
            .iter()
            .find(|facts| facts.tag == "html")
            .expect("html facts");
        assert_eq!(html.classes, vec!["dark".to_owned()]);
        assert_eq!(html.attributes.get("data-theme"), Some(&"dark".to_owned()));
        assert!(html.closed);
        let body = document
            .mount_ancestors
            .iter()
            .find(|facts| facts.tag == "body")
            .expect("body facts");
        assert_eq!(body.classes, vec!["font-app".to_owned()]);
        assert!(body.closed);

        let component = extraction
            .model
            .components
            .iter()
            .find(|component| component.id == "index.html#document")
            .expect("document component");
        let m::Node::Element(root_element) = &component.root else {
            panic!("document root must be the html element");
        };
        assert!(
            matches!(
                root_element.props.get("class"),
                Some(m::Expr::Opaque { .. })
            ),
            "test requires unproven runtime script evidence: {:?}",
            root_element.props.get("class")
        );
    }

    #[test]
    fn compiles_an_independent_layered_stylesheet() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::write(
            root.join("style.css"),
            r#"@layer base, theme;
@layer theme {
  :root { --pad: 0.5rem; --ink: oklch(40% 0.08 250); --canvas: oklch(62% 0.12 150); }
  .docs-canvas { background-color: var(--canvas); color: var(--ink); min-height: 100dvh; letter-spacing: 9px; }
  .cluster { place-items: center; }
}
@layer base {
  :root { --pad: 9rem; --ink: #ffffff; --canvas: #ff00aa; }
  .docs-canvas { background-color: #ffffff; color: #000000; letter-spacing: 3px !important; }
}
.docs-canvas { color: #abcdef; letter-spacing: 1px !important; }
.measure { padding-inline: calc(var(--pad) * 3) 22px; border-style: dashed; }
.inset-\(--pad\) { min-height: var(--pad); border-top-style: solid; }
"#,
        )
        .expect("css");
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"></head><body><main class="docs-canvas cluster"><div class="measure"></div><div class="inset-(--pad)"></div></main></body>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let cascade = extraction
            .model
            .built_css_cascade
            .as_ref()
            .expect("shared cascade");
        assert!(
            cascade
                .rules
                .iter()
                .any(|rule| rule.selector == ".docs-canvas")
        );
        assert!(cascade.rules.iter().any(|rule| {
            rule.declarations
                .iter()
                .any(|declaration| declaration.css_property == "--pad")
        }));
        let root_node = &extraction
            .model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        for (selector, properties) in [
            (
                ".docs-canvas",
                vec!["background-color", "color", "min-height"],
            ),
            (".cluster", vec!["place-items"]),
            (
                ".measure",
                vec![
                    "padding-inline-start",
                    "padding-inline-end",
                    "border-top-style",
                ],
            ),
            (".inset-\\(--pad\\)", vec!["min-height", "border-top-style"]),
        ] {
            for property in properties {
                assert!(
                    cascade_has_css_property(cascade, selector, property),
                    "missing shared cascade evidence for {selector} {property}"
                );
            }
        }
        for class in ["docs-canvas", "measure", "inset-(--pad)"] {
            let element = find_class(root_node, class).expect(class);
            assert!(
                !element
                    .style
                    .iter()
                    .any(|declaration| declaration.from.syntax == m::StyleSyntax::Stylesheet),
                "{class} must not materialize per-element stylesheet declarations: {element:#?}"
            );
        }
        m::validate(&extraction.model).expect("synthetic model");
    }

    #[test]
    fn preserves_link_order_across_two_public_stylesheets() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::write(
            root.join("z-notes.css"),
            r#"@layer ink { .note { color: #111111; } }
@layer tools { .chip { background-color: #111111; } }
.banner { background-color: #111111; }
"#,
        )
        .expect("first sheet");
        fs::write(
            root.join("a-notes.css"),
            r#"@layer ink { .note { color: #2255aa; } }
@layer base { .chip { background-color: #2255aa; } }
.banner { background-color: #2255aa; }
"#,
        )
        .expect("second sheet");
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><head>
<link rel="stylesheet" href="./z-notes.css">
<style>.inline-order { color: #111111; }</style>
<link rel="stylesheet" href="./a-notes.css">
<style>.inline-order { color: #2255aa; }</style>
</head><body><p class="note"></p><p class="chip"></p><p class="banner"></p><p class="inline-order"></p></body>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let cascade = extraction
            .model
            .built_css_cascade
            .as_ref()
            .expect("shared cascade");
        let order_of = |selector: &str, raw: &str| {
            cascade
                .rules
                .iter()
                .filter(|rule| rule.selector == selector)
                .find(|rule| {
                    rule.declarations.iter().any(|declaration| {
                        declaration
                            .longhands
                            .iter()
                            .any(|longhand| longhand_text(&longhand.value) == raw)
                    })
                })
                .map(|rule| rule.source_order)
                .unwrap_or_else(|| panic!("missing {selector} {raw}"))
        };
        assert!(order_of(".note", "#111111") < order_of(".note", "#2255aa"));
        assert!(order_of(".inline-order", "#111111") < order_of(".inline-order", "#2255aa"));
        let root_node = &extraction
            .model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        for (selector, property) in [
            (".note", "color"),
            (".chip", "background-color"),
            (".banner", "background-color"),
            (".inline-order", "color"),
        ] {
            assert!(
                cascade_has_css_property(cascade, selector, property),
                "missing shared cascade evidence for {selector} {property}"
            );
        }
        for class in ["note", "chip", "banner", "inline-order"] {
            let element = find_class(root_node, class).expect(class);
            assert!(
                !element
                    .style
                    .iter()
                    .any(|declaration| declaration.from.syntax == m::StyleSyntax::Stylesheet),
                "{class} must not materialize per-element stylesheet declarations: {element:#?}"
            );
        }
        m::validate(&extraction.model).expect("model");
    }

    #[test]
    fn records_shared_evidence_for_modern_css_inline_styles_and_images() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        fs::create_dir_all(root.join("assets")).expect("assets");
        fs::write(
            root.join("assets/pixel.png"),
            b"\x89PNG\r\n\x1a\n0123456789",
        )
        .expect("png");
        fs::write(
            root.join("style.css"),
            r#":root { --pad: clamp(8px, 2vw, 24px); --mix: color-mix(in srgb, #ff0000 50%, transparent); }
.evidence { display: grid; gap: min(8px, 1rem); grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); grid-template-rows: minmax(20px, 1fr); grid-auto-flow: column; grid-auto-columns: 24px 1fr; grid-auto-rows: auto; padding-inline-start: var(--pad); margin-block: 4px; background: var(--mix); }
"#,
        )
        .expect("css");
        fs::write(
            root.join("index.html"),
            r#"<!doctype html><html><head><link rel="stylesheet" href="./style.css"><style>.evidence { border-width: calc(1px + 1px); }</style></head><body><main class="evidence" style="width: calc(100% - 2rem); color: var(--mix)"><img src="./assets/pixel.png" alt="Pixel"></main></body></html>"#,
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let root_node = &extraction
            .model
            .components
            .iter()
            .find(|component| component.id.ends_with("#document"))
            .expect("document")
            .root;
        let element = find_class(root_node, "evidence").expect("evidence");
        let cascade = extraction
            .model
            .built_css_cascade
            .as_ref()
            .expect("shared cascade");
        for property in [
            "display",
            "row-gap",
            "column-gap",
            "grid-template-columns",
            "grid-auto-flow",
            "grid-auto-columns",
            "grid-auto-rows",
            "padding-inline-start",
            "margin-top",
            "margin-bottom",
            "border-top-width",
        ] {
            assert!(
                cascade_has_css_property(cascade, ".evidence", property),
                "missing shared cascade evidence for .evidence {property}"
            );
        }
        assert!(
            !element
                .style
                .iter()
                .any(|declaration| declaration.from.syntax == m::StyleSyntax::Stylesheet),
            "evidence must not materialize per-element stylesheet declarations: {element:#?}"
        );
        assert!(element.style.iter().any(|declaration| {
            declaration.property == m::StyleProperty::Width
                && declaration.from.syntax == m::StyleSyntax::Inline
        }));
        assert!(element.style.iter().any(|declaration| {
            declaration.property == m::StyleProperty::Color
                && declaration.from.syntax == m::StyleSyntax::Inline
        }));
        assert_eq!(extraction.assets.len(), 1);
        assert!(cascade.rules.iter().any(|rule| {
            rule.declarations.iter().any(|declaration| {
                declaration
                    .longhands
                    .iter()
                    .any(|longhand| matches!(longhand.value, m::StyleValue::Tracks { .. }))
            })
        }));
        m::validate(&extraction.model).expect("model");
    }

    #[test]
    fn extracts_subdir_site_root_with_reciprocal_leading_slash_links_and_project_relative_paths() {
        let temp = tempfile::tempdir().expect("tempdir");
        let project = temp.path();
        let renderer = project.join("out/renderer");
        fs::create_dir_all(renderer.join("assets")).expect("renderer dirs");
        fs::write(
            renderer.join("assets/pixel.png"),
            b"\x89PNG\r\n\x1a\n0123456789",
        )
        .expect("png");
        fs::write(
            renderer.join("index.html"),
            r#"<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Electron Desktop</title></head>
  <body>
    <h1>Workspace Studio</h1>
    <img src="/assets/pixel.png" alt="Logo" />
    <nav>
      <a href="/preferences.html">Preferences</a>
      <a href="/missing.html">Missing</a>
    </nav>
    <script>
      const link = document.createElement("a");
      link.href = "/script-only.html";
      document.body.append(link);
    </script>
  </body>
</html>"#,
        )
        .expect("index");
        fs::write(
            renderer.join("preferences.html"),
            r#"<!doctype html>
<html lang="en">
  <head><meta charset="utf-8" /><title>Preferences</title></head>
  <body>
    <h1>Desktop Preferences</h1>
    <a href="/">Back to Workspace</a>
  </body>
</html>"#,
        )
        .expect("preferences");
        fs::write(
            renderer.join("script-only.html"),
            "<!doctype html><html><body><h1>Runtime Only</h1></body></html>",
        )
        .expect("script-only");

        let extraction = extract_with_assets_in_root(
            project,
            Path::new("out/renderer"),
            Path::new("index.html"),
        )
        .expect("extract in renderer root");
        let routes: Vec<Option<&str>> = extraction
            .model
            .screens
            .iter()
            .map(|screen| screen.route.as_deref())
            .collect();
        assert_eq!(routes, vec![Some("/"), Some("/preferences.html")]);
        let files: Vec<&str> = extraction
            .model
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect();
        assert_eq!(
            files,
            vec!["out/renderer/index.html", "out/renderer/preferences.html"]
        );
        assert_eq!(extraction.assets.len(), 1);
        assert_eq!(extraction.assets[0].path, "out/renderer/assets/pixel.png");

        let by_id: BTreeMap<_, _> = extraction
            .model
            .edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect();
        let mut resolved = Vec::new();
        let mut unresolved = Vec::new();
        for relation in extraction.model.screen_edges() {
            let edge = by_id[relation.edge.as_str()];
            match &edge.to {
                m::EdgeTarget::Screen { screen } => {
                    resolved.push((relation.from, screen.clone()));
                }
                m::EdgeTarget::Route { route } => {
                    unresolved.push((relation.from, route.clone()));
                }
                m::EdgeTarget::Opaque { .. } => {}
            }
        }
        resolved.sort();
        assert_eq!(
            resolved,
            vec![
                ("route:/".into(), "route:/preferences.html".into()),
                ("route:/preferences.html".into(), "route:/".into()),
            ]
        );
        assert_eq!(unresolved, vec![("route:/".into(), "/missing.html".into())]);

        let outside = tempfile::tempdir().expect("outside");
        fs::write(outside.path().join("index.html"), "<h1>Outside</h1>").expect("outside index");
        assert!(
            extract_with_assets_in_root(project, outside.path(), Path::new("index.html")).is_err()
        );
    }

    fn find_element_by_id<'a>(node: &'a m::Node, id: &str) -> Option<&'a m::Element> {
        let m::Node::Element(element) = node else {
            return None;
        };
        if element.props.get("id").is_some_and(
            |expr| matches!(expr, m::Expr::Literal { value } if value.as_str() == Some(id)),
        ) {
            return Some(element);
        }
        element
            .children
            .iter()
            .find_map(|child| find_element_by_id(child, id))
    }

    fn find_tag<'a>(node: &'a m::Node, tag: &str) -> Option<&'a m::Element> {
        let m::Node::Element(element) = node else {
            return None;
        };
        if element.tag == tag {
            return Some(element);
        }
        element
            .children
            .iter()
            .find_map(|child| find_tag(child, tag))
    }

    fn element_text(element: &m::Element) -> String {
        element
            .children
            .iter()
            .filter_map(|child| match child {
                m::Node::Text(text) => Some(text),
                _ => None,
            })
            .flat_map(|text| text.parts.iter())
            .filter_map(|part| match part {
                m::Expr::Literal { value } => value.as_str().map(str::to_owned),
                _ => None,
            })
            .collect()
    }

    fn script_fixture(script: Option<&str>, script_after_button: bool) -> m::Element {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        let button = r#"<button id="tab" class="tab-btn" aria-selected="false">Original</button>"#;
        let script_tag = script
            .map(|_| r#"<script src="./fixture.js"></script>"#)
            .unwrap_or("");
        if let Some(source) = script {
            fs::write(root.join("fixture.js"), source).expect("script");
        }
        let (before, after) = if script_after_button {
            (button, script_tag)
        } else {
            (script_tag, button)
        };
        fs::write(
            root.join("index.html"),
            format!("<!doctype html><html><body>{before}{after}</body></html>"),
        )
        .expect("html");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let component = extraction
            .model
            .components
            .iter()
            .find(|component| component.id == "index.html#document")
            .expect("document");
        find_element_by_id(&component.root, "tab")
            .or_else(|| find_tag(&component.root, "button"))
            .expect("tab")
            .clone()
    }

    #[test]
    fn proves_listener_only_script_mutations_are_not_first_visit() {
        let element = script_fixture(
            Some(
                r##"const tab = document.querySelector("#tab");
tab.addEventListener("click", () => {
  tab.setAttribute("aria-selected", "true");
  tab.textContent = "Clicked";
});"##,
            ),
            true,
        );
        assert_eq!(
            element.props.get("aria-selected"),
            Some(&literal(&Value::String("false".into())))
        );
        assert_eq!(element_text(&element), "Original");
    }

    #[test]
    fn evaluates_bounded_domcontentloaded_mutations() {
        let element = script_fixture(
            Some(
                r##"document.addEventListener("DOMContentLoaded", () => {
  const tab = document.querySelector("#tab");
  tab.setAttribute("aria-selected", "true");
  tab.textContent = "Ready";
});"##,
            ),
            false,
        );
        assert_eq!(
            element.props.get("aria-selected"),
            Some(&literal(&Value::String("true".into())))
        );
        assert_eq!(element_text(&element), "Ready");
    }

    #[test]
    fn keeps_unbounded_load_time_mutations_unknown() {
        let element = script_fixture(
            Some(
                r##"const tab = document.querySelector("#tab");
while (true) {
  tab.setAttribute("aria-selected", "true");
}"##,
            ),
            true,
        );
        assert!(matches!(
            element.props.get("aria-selected"),
            Some(m::Expr::Opaque { .. })
        ));
    }

    #[test]
    fn keeps_unparsed_scripts_unknown() {
        let element = script_fixture(
            Some(
                r##"const tab = document.querySelector("#tab");
tab.setAttribute("aria-selected", "true");
if ({"##,
            ),
            true,
        );
        assert!(matches!(
            element.props.get("aria-selected"),
            Some(m::Expr::Opaque { .. })
        ));
    }

    #[test]
    fn keeps_static_attributes_proven_when_there_is_no_script() {
        let element = script_fixture(None, true);
        assert_eq!(
            element.props.get("aria-selected"),
            Some(&literal(&Value::String("false".into())))
        );
        assert_eq!(element_text(&element), "Original");
    }

    #[test]
    fn parses_bare_gt_ampersand_and_inline_svg_sprites_completely() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(dir.path().join("style.css"), "body { line-height: 24px; }").expect("css");
        fs::write(
            dir.path().join("index.html"),
            concat!(
                "<!doctype html><html lang=\"en\"><head>",
                "<meta charset=\"UTF-8\" />",
                "<title>Docs & Reference</title>",
                "<link rel=\"preload\" href=\"/data.json\" as=\"fetch\" crossorigin=\"\">",
                "<link rel=\"stylesheet\" crossorigin href=\"./style.css\">",
                "</head><body class=\"shell\">",
                "<svg xmlns=\"http://www.w3.org/2000/svg\" style=\"display: none;\">",
                "<defs><symbol id=\"glyph\" viewBox=\"0 0 24 24\"><path d=\"M0 0\" fill=\"#fff\"/></symbol></defs>",
                "</svg>",
                "<pre><code><span>&lt;div</span><span>></span><span>/></span></code></pre>",
                "<p>Free & open source</p>",
                "<template><div class=\"inert\">template</div></template>",
                "</body></html>"
            ),
        )
        .expect("html");
        let extraction = extract_with_assets(dir.path(), Path::new("index.html")).expect("extract");
        assert!(
            !extraction
                .model
                .diagnostics
                .iter()
                .any(|d| d.code == "html-parse-recovered"),
            "valid HTML constructs must parse cleanly: {:#?}",
            extraction.model.diagnostics
        );
        assert_eq!(extraction.model.screens[0].name, "Docs & Reference");
        assert!(
            extraction
                .model
                .built_css_cascade
                .as_ref()
                .is_some_and(|c| !c.rules.is_empty()),
            "stylesheet link must be extracted into the shared cascade"
        );
        let evidence = &extraction
            .model
            .document_style
            .as_ref()
            .expect("document style")
            .style_evidence;
        assert!(
            evidence.iter().all(|entry| !entry
                .observed
                .contains(&m::StyleEvidenceKind::IncompleteDocument)),
            "clean parse must not mark document incomplete: {evidence:#?}"
        );
    }

    #[test]
    fn static_model_preserves_svg_foreign_attribute_case() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/html-svg-attrs")
            .canonicalize()
            .expect("fixture directory");
        let extraction = extract_with_assets(&fixture, Path::new("index.html")).expect("extract");
        assert!(
            !extraction
                .model
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "html-parse-recovered"),
            "neutral SVG fixture must parse cleanly: {:#?}",
            extraction.model.diagnostics
        );
        let component = extraction
            .model
            .components
            .iter()
            .find(|component| component.id == "index.html#document")
            .expect("document");
        let svg = find_tag(&component.root, "svg").expect("svg");
        assert_eq!(
            svg.props.get("viewBox").and_then(literal_str),
            Some("0 0 24 24")
        );
        assert_eq!(
            svg.props.get("preserveAspectRatio").and_then(literal_str),
            Some("xMidYMid meet")
        );
        assert!(!svg.props.contains_key("viewbox"));
        assert_eq!(
            svg.props.get("xmlns").and_then(literal_str),
            Some("http://www.w3.org/2000/svg")
        );
        assert_eq!(
            svg.props.get("xmlns:xlink").and_then(literal_str),
            Some("http://www.w3.org/1999/xlink")
        );
        let gradient = find_tag(&component.root, "linearGradient").expect("linear gradient");
        assert_eq!(
            gradient.props.get("gradientUnits").and_then(literal_str),
            Some("userSpaceOnUse")
        );
        assert_eq!(
            gradient.props.get("xlink:href").and_then(literal_str),
            Some("#base")
        );
        assert_eq!(
            gradient.props.get("xml:space").and_then(literal_str),
            Some("preserve")
        );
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

    #[test]
    fn recovered_attributes_keep_diagnostics_and_independent_script_uncertainty() {
        let dir = tempfile::tempdir().expect("temp");
        for (attrs, incomplete) in [
            ("data-x data-x", false),
            ("data-x=1 data-x=2", true),
            ("class=first class=second", false),
            ("class=a class=b id=a id=b", true),
        ] {
            fs::write(
                dir.path().join("index.html"),
                format!("<!doctype html><main {attrs}></main><script type=module src='./entry.js'></script>"),
            ).expect("html");
            let model = extract(dir.path(), Path::new("index.html")).expect("extract");
            assert!(
                model
                    .diagnostics
                    .iter()
                    .any(|d| d.code == "html-parse-recovered")
            );
            let evidence = &model.document_style.as_ref().expect("style").style_evidence;
            let observed = &evidence
                .iter()
                .find(|e| e.screen == "route:/")
                .expect("screen")
                .observed;
            assert_eq!(
                observed.contains(&m::StyleEvidenceKind::IncompleteDocument),
                incomplete
            );
            assert!(observed.contains(&m::StyleEvidenceKind::UnprovenScript));
        }
    }

    #[test]
    fn incomplete_html_tail_marks_style_evidence_incomplete_document() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(dir.path().join("style.css"), "body { line-height: 24px; }").expect("css");
        fs::write(
            dir.path().join("index.html"),
            concat!(
                "<!doctype html><html><head><link rel=\"stylesheet\" href=\"./style.css\"></head>",
                "<body><div id=\"app\">ok</div><section class=\"truncated"
            ),
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|d| d.code == "html-parse-recovered"),
            "truncated tail must emit html-parse-recovered diagnostic: {:#?}",
            model.diagnostics
        );
        let evidence = &model
            .document_style
            .as_ref()
            .expect("document style")
            .style_evidence;
        assert!(
            evidence.iter().any(|entry| entry.screen == "route:/"
                && entry
                    .observed
                    .contains(&m::StyleEvidenceKind::IncompleteDocument)),
            "unparseable tail must mark document style evidence incomplete: {evidence:#?}"
        );
    }

    #[test]
    fn unproven_module_script_without_stylesheet_records_unproven_script_evidence() {
        let dir = tempfile::tempdir().expect("temp");
        fs::write(dir.path().join("entry.js"), "import './app.css';").expect("js");
        fs::write(
            dir.path().join("index.html"),
            concat!(
                "<!doctype html><html lang=\"en\"><head><title>App & UI</title></head>",
                "<body><div id=\"app\"></div><script type=\"module\" src=\"./entry.js\"></script></body></html>"
            ),
        )
        .expect("html");
        let model = extract(dir.path(), Path::new("index.html")).expect("extract");
        assert!(
            !model
                .diagnostics
                .iter()
                .any(|d| d.code == "html-parse-recovered"),
            "{:#?}",
            model.diagnostics
        );
        let evidence = &model
            .document_style
            .as_ref()
            .expect("document style")
            .style_evidence;
        assert!(
            evidence.iter().any(|entry| entry.screen == "route:/"
                && entry
                    .observed
                    .contains(&m::StyleEvidenceKind::UnprovenScript)),
            "unproven module script must be recorded in styleEvidence: {evidence:#?}"
        );
    }

    fn find_class<'a>(node: &'a m::Node, class_name: &str) -> Option<&'a m::Element> {
        let m::Node::Element(element) = node else {
            return None;
        };
        if class_list(element).iter().any(|class| class == class_name) {
            return Some(element);
        }
        element
            .children
            .iter()
            .find_map(|child| find_class(child, class_name))
    }

    fn class_list(element: &m::Element) -> Vec<String> {
        let Some(m::Expr::Literal { value }) = element.props.get("class") else {
            return Vec::new();
        };
        value
            .as_str()
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    }

    fn literal_str(expr: &m::Expr) -> Option<&str> {
        let m::Expr::Literal { value } = expr else {
            return None;
        };
        value.as_str()
    }

    fn cascade_has_css_property(
        cascade: &m::BuiltCssCascade,
        selector: &str,
        css_property: &str,
    ) -> bool {
        cascade.rules.iter().any(|rule| {
            rule.selector == selector
                && rule.declarations.iter().any(|declaration| {
                    declaration.css_property == css_property
                        || declaration
                            .longhands
                            .iter()
                            .chain(declaration.omitted_longhand_resets.iter())
                            .any(|longhand| longhand.css_property == css_property)
                })
        })
    }

    #[test]
    fn first_visit_scripts_prove_entries_destructuring_tabindex_url_and_match_media_without_tainting_dom()
     {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        fs::write(
            root.join("app.js"),
            r##"
const tabs = Array.from(document.querySelectorAll(".tab"));
for (const [index, tab] of tabs.entries()) {
  tab.id = "tab-" + index;
  tab.tabIndex = index === 0 ? 0 : -1;
}
const [firstTab, secondTab] = tabs;
firstTab.setAttribute("aria-selected", "true");
secondTab.setAttribute("aria-selected", "false");

const compare = document.querySelector("#compare");
const key = new URL(compare.href).searchParams.get("run");
if (key) {
  compare.href = "https://example.com/fixtures/" + encodeURIComponent(key);
}

const guide = document.querySelector("#guide");
guide.href = new URL("README.ko.md" + guide.hash, guide.href).href;

const phone = matchMedia("(max-width: 768px)");
const responsive = document.querySelector("#responsive");
const original = responsive.getAttribute("href");
const mobile = new URL(original, document.baseURI);
mobile.searchParams.set("width", responsive.dataset.phoneWidth);
const update = () => {
  responsive.setAttribute("href", phone.matches ? mobile.href : original);
};
update();
phone.addEventListener("change", update);
"##,
        )
        .expect("app.js");
        fs::write(
            root.join("index.html"),
            concat!(
                "<!doctype html><html><head><title>App</title><script src=\"./app.js\" defer></script></head>",
                "<body><main class=\"wrap\">",
                "<button class=\"tab\">One</button><button class=\"tab\">Two</button>",
                "<a id=\"compare\" class=\"link\" href=\"./demo/?run=coreui%20charts&view=compare\">Compare</a>",
                "<a id=\"guide\" class=\"link\" href=\"https://example.com/repo/README.md#start\">Guide</a>",
                "<a id=\"responsive\" class=\"btn\" href=\"./demo/?run=excalidraw\" data-phone-width=\"390\">Open</a>",
                "</main></body></html>"
            ),
        )
        .expect("index.html");

        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        m::validate(&extraction.model).expect("valid model");
        assert!(
            extraction.model.diagnostics.is_empty(),
            "clean script must produce no diagnostics: {:#?}",
            extraction.model.diagnostics
        );
        let evidence = &extraction
            .model
            .document_style
            .as_ref()
            .expect("document style")
            .style_evidence;
        assert!(
            evidence.iter().all(|entry| !entry
                .observed
                .contains(&m::StyleEvidenceKind::UnprovenScript)),
            "supported first-visit APIs must not mark the whole document unproven: {evidence:#?}"
        );
        let component = extraction
            .model
            .components
            .iter()
            .find(|component| component.id == "index.html#document")
            .expect("document");
        let main = find_class(&component.root, "wrap").expect("main.wrap class preserved");
        assert_eq!(main.tag, "main");
        let tab0 = find_element_by_id(&component.root, "tab-0").expect("tab-0");
        assert_eq!(tab0.props.get("tabindex").and_then(literal_str), Some("0"));
        assert_eq!(
            tab0.props.get("aria-selected").and_then(literal_str),
            Some("true")
        );
        let tab1 = find_element_by_id(&component.root, "tab-1").expect("tab-1");
        assert_eq!(tab1.props.get("tabindex").and_then(literal_str), Some("-1"));
        assert_eq!(
            tab1.props.get("aria-selected").and_then(literal_str),
            Some("false")
        );
        let compare = find_element_by_id(&component.root, "compare").expect("compare");
        assert_eq!(
            compare.props.get("href").and_then(literal_str),
            Some("https://example.com/fixtures/coreui%20charts")
        );
        let guide = find_element_by_id(&component.root, "guide").expect("guide");
        assert_eq!(
            guide.props.get("href").and_then(literal_str),
            Some("https://example.com/repo/README.ko.md#start")
        );
        let responsive = find_element_by_id(&component.root, "responsive").expect("responsive");
        assert_eq!(
            responsive.props.get("class").and_then(literal_str),
            Some("btn")
        );
        assert!(
            matches!(responsive.props.get("href"), Some(m::Expr::Opaque { .. })),
            "matchMedia().matches-dependent href must stay explicitly opaque: {:#?}",
            responsive.props.get("href")
        );

        let negative = script_fixture(
            Some(
                "const [head, ...rest] = [1, 2, 3]; document.querySelector('#tab').id = String(head);",
            ),
            true,
        );
        assert!(
            matches!(negative.props.get("class"), Some(m::Expr::Opaque { .. })),
            "unsupported rest destructuring must remain conservatively unproven"
        );
    }

    #[test]
    fn local_image_assets_resolve_positive_and_keep_missing_external_corrupt_and_unproven_honest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        fs::create_dir_all(root.join("assets")).expect("assets");
        fs::write(root.join("assets/logo.png"), b"\x89PNG\r\n\x1a\nlogo-bytes").expect("logo.png");
        fs::write(
            root.join("assets/swapped.png"),
            b"\x89PNG\r\n\x1a\nswapped-bytes",
        )
        .expect("swapped.png");
        fs::write(root.join("assets/corrupt.png"), b"not a png file").expect("corrupt.png");
        fs::write(
            root.join("swap.js"),
            concat!(
                "document.querySelector('#swapped').src = './assets/swapped.png';",
                "document.querySelector('#removed').removeAttribute('src');",
                "document.querySelector('#unproven').src = location.href;"
            ),
        )
        .expect("swap.js");
        fs::write(
            root.join("index.html"),
            concat!(
                "<!doctype html><html><head><title>Images</title><script src=\"./swap.js\" defer></script></head><body>",
                "<img id=\"rel\" src=\"assets/logo.png\" alt=\"Relative\">",
                "<img id=\"dot\" src=\"./assets/logo.png\" alt=\"DotRelative\">",
                "<img id=\"swapped\" src=\"./assets/logo.png\" alt=\"Swapped\">",
                "<img id=\"missing\" src=\"./assets/missing.png\" alt=\"Missing\">",
                "<img id=\"escape\" src=\"../outside.png\" alt=\"Escape\">",
                "<img id=\"external\" src=\"https://example.com/pic.png\" alt=\"External\">",
                "<img id=\"data\" src=\"data:image/png;base64,AAAA\" alt=\"Data\">",
                "<img id=\"corrupt\" src=\"./assets/corrupt.png\" alt=\"Corrupt\">",
                "<img id=\"removed\" src=\"./assets/logo.png\" alt=\"Removed\">",
                "<img id=\"unproven\" src=\"./assets/logo.png\" alt=\"Unproven\">",
                "</body></html>"
            ),
        )
        .expect("index.html");

        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        m::validate(&extraction.model).expect("valid model");
        let component = extraction
            .model
            .components
            .iter()
            .find(|component| component.id == "index.html#document")
            .expect("document");

        let rel = find_element_by_id(&component.root, "rel").expect("rel");
        let dot = find_element_by_id(&component.root, "dot").expect("dot");
        let swapped = find_element_by_id(&component.root, "swapped").expect("swapped");
        let rel_asset = rel
            .props
            .get("assetSrc")
            .and_then(literal_str)
            .expect("rel assetSrc");
        assert!(rel_asset.starts_with("asset-") && rel_asset.ends_with(".png"));
        assert_eq!(
            dot.props.get("assetSrc").and_then(literal_str),
            Some(rel_asset)
        );
        let swapped_asset = swapped
            .props
            .get("assetSrc")
            .and_then(literal_str)
            .expect("swapped assetSrc");
        assert_ne!(swapped_asset, rel_asset);
        let asset_paths: Vec<&str> = extraction
            .assets
            .iter()
            .map(|asset| asset.path.as_str())
            .collect();
        assert_eq!(asset_paths, vec!["assets/logo.png", "assets/swapped.png"]);

        for id in [
            "missing", "escape", "external", "data", "corrupt", "removed", "unproven",
        ] {
            let img = find_element_by_id(&component.root, id).expect(id);
            assert!(
                !img.props.contains_key("assetSrc"),
                "image `{id}` must not fabricate assetSrc: {:#?}",
                img.props
            );
        }
        assert!(
            extraction
                .model
                .diagnostics
                .iter()
                .any(|d| d.code == "missing-image")
        );
        assert!(
            extraction
                .model
                .diagnostics
                .iter()
                .any(|d| d.code == "invalid-image")
        );
    }

    #[test]
    fn search_params_filter_duplicate_keys_by_optional_value() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        fs::write(
            root.join("index.html"),
            r#"<script defer src="./test.js"></script><img id="probe">"#,
        )
        .expect("html");
        fs::write(
            root.join("test.js"),
            r#"
            const p = new URLSearchParams('a=1&a=2&a=1&b=3');
            const x = document.querySelector('#probe');
            x.setAttribute('data-has', p.has('a','3') ? 'yes' : 'no');
            p.delete('a','1');
            x.setAttribute('data-left', p.toString());
            x.setAttribute('data-any', p.has('a', undefined) ? 'yes' : 'no');
            p.delete('a', undefined);
            x.setAttribute('data-rest', p.toString());
            x.setAttribute('data-unknown', p.has('b', location.href));
            p.delete('b', location.href);
            x.setAttribute('data-final', p.toString());
        "#,
        )
        .expect("script");
        let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
        let img = find_element_by_id(&extraction.model.components[0].root, "probe").expect("img");
        for (name, value) in [
            ("data-has", "no"),
            ("data-left", "a=2&b=3"),
            ("data-any", "yes"),
            ("data-rest", "b=3"),
        ] {
            assert_eq!(
                img.props.get(name).and_then(literal_str),
                Some(value),
                "{name}"
            );
        }
        for name in ["data-unknown", "data-final"] {
            assert!(
                matches!(img.props.get(name), Some(m::Expr::Opaque { .. })),
                "{name}"
            );
        }
    }

    #[test]
    fn global_unknown_effects_do_not_restore_stale_image_assets() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        fs::write(root.join("a.png"), b"\x89PNG\r\n\x1a\nlogo-bytes").expect("png");
        fs::write(
            root.join("index.html"),
            r#"<script defer src="./test.js"></script><img id="probe" src="./a.png">"#,
        )
        .expect("html");
        for mutation in ["removeAttribute('src')", "src = location.href"] {
            fs::write(
                root.join("test.js"),
                format!("document.querySelector('#probe').{mutation}; unknownCall();"),
            )
            .expect("script");
            let extraction = extract_with_assets(root, Path::new("index.html")).expect("extract");
            let json = extraction.model.to_json().expect("json");
            assert!(!json.contains("assetSrc"), "{mutation}");
            assert!(extraction.assets.is_empty());
        }
    }

    #[test]
    fn static_site_extracts_modern_css_local_assets_and_proven_classes_deterministically() {
        let site = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../site")
            .canonicalize()
            .expect("site directory");
        let first = extract_with_assets(&site, Path::new("index.html")).expect("first extract");
        let second = extract_with_assets(&site, Path::new("index.html")).expect("second extract");
        m::validate(&first.model).expect("valid site source model");
        assert_eq!(
            serde_json::to_vec(&first.model).expect("first json"),
            serde_json::to_vec(&second.model).expect("second json"),
            "site extraction must be deterministic"
        );
        assert!(
            first.model.diagnostics.is_empty(),
            "site extraction must have zero diagnostics: {:#?}",
            first.model.diagnostics
        );
        let evidence = &first
            .model
            .document_style
            .as_ref()
            .expect("document style")
            .style_evidence;
        assert!(
            evidence.iter().all(|entry| !entry
                .observed
                .contains(&m::StyleEvidenceKind::UnprovenScript)),
            "site scripts must not mark static screens unproven: {evidence:#?}"
        );
        let cascade = first
            .model
            .built_css_cascade
            .as_ref()
            .expect("site built css cascade");
        assert!(cascade_has_css_property(cascade, ".wrap", "max-width"));
        assert!(cascade_has_css_property(cascade, ".wrap", "padding-inline"));
        assert!(cascade_has_css_property(
            cascade,
            ".grid-3",
            "grid-template-columns"
        ));
        assert!(cascade_has_css_property(cascade, ".grid-3", "gap"));
        assert!(cascade_has_css_property(cascade, ".eyebrow", "width"));
        assert!(cascade_has_css_property(
            cascade,
            ".site-header",
            "background"
        ));

        let index = first
            .model
            .components
            .iter()
            .find(|component| component.id == "index.html#document")
            .expect("index document");
        fn collect_stats(
            node: &m::Node,
            lit_classes: &mut usize,
            opaque_classes: &mut usize,
            imgs: &mut usize,
            asset_imgs: &mut usize,
            opaque_hrefs: &mut usize,
        ) {
            let m::Node::Element(element) = node else {
                return;
            };
            match element.props.get("class") {
                Some(m::Expr::Literal { .. }) => *lit_classes += 1,
                Some(m::Expr::Opaque { .. }) => *opaque_classes += 1,
                _ => {}
            }
            if element.tag == "img" {
                *imgs += 1;
                if element
                    .props
                    .get("assetSrc")
                    .and_then(literal_str)
                    .is_some_and(|asset| asset.starts_with("asset-"))
                {
                    *asset_imgs += 1;
                }
            }
            if element.tag == "a"
                && matches!(element.props.get("href"), Some(m::Expr::Opaque { .. }))
            {
                *opaque_hrefs += 1;
            }
            for child in &element.children {
                collect_stats(
                    child,
                    lit_classes,
                    opaque_classes,
                    imgs,
                    asset_imgs,
                    opaque_hrefs,
                );
            }
        }
        let (mut lit_classes, mut opaque_classes, mut imgs, mut asset_imgs, mut opaque_hrefs) =
            (0, 0, 0, 0, 0);
        collect_stats(
            &index.root,
            &mut lit_classes,
            &mut opaque_classes,
            &mut imgs,
            &mut asset_imgs,
            &mut opaque_hrefs,
        );
        assert!(
            lit_classes >= 150,
            "expected proven classes on site/index.html, got {lit_classes}"
        );
        assert_eq!(
            opaque_classes, 0,
            "no class on site/index.html should be falsely tainted"
        );
        assert!(
            imgs >= 6,
            "expected local showcase images on site/index.html, got {imgs}"
        );
        assert_eq!(
            asset_imgs, imgs,
            "every local <img> on site/index.html must resolve assetSrc"
        );
        assert_eq!(
            first.assets.len(),
            imgs,
            "every resolved <img> on site/index.html must be recorded in extraction.assets"
        );
        assert_eq!(
            opaque_hrefs, 2,
            "only the two matchMedia-dependent demo links should keep opaque href"
        );
    }
}
