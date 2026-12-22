//! Compiles the stylesheets of a document, in order, into one cascade.

use super::{
    dom::Dom,
    external_styles::{RemoteCssState, external_stylesheet_url},
    paths::{normalize_relative, project_relative, safe_project_path},
};
use dui_core::{served_content::stylesheet_response_decision, source_model as m};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
use tree_sitter::Parser;

#[derive(Clone, Debug)]
pub(super) enum OrderedCssInput {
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

pub(super) fn ordered_css_inputs(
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

pub(super) fn mask_except_range(src: &str, start: usize, end: usize) -> String {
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

pub(crate) struct SharedCascade {
    pub(crate) table: m::BuiltCssCascade,
    pub(crate) candidate_set_id: String,
}

pub(super) fn build_shared_cascade(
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
