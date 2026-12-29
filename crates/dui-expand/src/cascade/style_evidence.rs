//! Styles left open because a stylesheet of the screen is missing or time-dependent.

use super::inline_evidence::literal;
use dui_core::source_model as sm;
use std::collections::BTreeSet;

pub(crate) fn web_document_input(model: &sm::SourceModel) -> bool {
    matches!(
        model.extractor.name.as_str(),
        "dui-lang-html" | "dui-lang-typescript"
    ) || model.document_style.as_ref().is_some_and(|document| {
        document.root.is_some()
            || document.body.is_some()
            || !document.mount_ancestors.is_empty()
            || !document.style_evidence.is_empty()
    }) || model.built_css_cascade.as_ref().is_some_and(|cascade| {
        cascade
            .support_baseline
            .as_ref()
            .is_some_and(|baseline| baseline.engine == sm::BuiltCssSupportEngine::Chromium)
    })
}

fn node_has_modeled_style_values(node: &sm::Node) -> bool {
    if node
        .children()
        .iter()
        .any(|child| node_has_modeled_style_values(child))
    {
        return true;
    }
    let sm::Node::Element(element) = node else {
        return false;
    };
    element
        .style
        .iter()
        .any(|declaration| declaration.from.syntax != sm::StyleSyntax::UserAgent)
        || !element.unresolved_style.is_empty()
}

fn node_has_non_inline_style_values(node: &sm::Node) -> bool {
    if node
        .children()
        .iter()
        .any(|child| node_has_non_inline_style_values(child))
    {
        return true;
    }
    let sm::Node::Element(element) = node else {
        return false;
    };
    element.style.iter().any(|declaration| {
        !matches!(
            declaration.from.syntax,
            sm::StyleSyntax::UserAgent | sm::StyleSyntax::Inline
        )
    }) || element
        .unresolved_style
        .iter()
        .any(|unresolved| unresolved.syntax != sm::StyleSyntax::Inline)
}

pub(super) fn screen_style_evidence_missing(
    root: &sm::Node,
    source_model: &sm::SourceModel,
    component: &str,
) -> bool {
    let Some(document) = &source_model.document_style else {
        return false;
    };
    // Static input and ambiguous URLs keep all candidate screens. A live
    // document can narrow both the file and the hint checks to its own route.
    let selected = source_model
        .executed_document
        .as_ref()
        .and_then(|document| {
            crate::document_route::unique_document_screen(
                &source_model.screens,
                component,
                &document.url,
            )
        });
    let target_screens: BTreeSet<_> = match selected {
        Some(screen) => BTreeSet::from([screen.id.as_str()]),
        None => source_model
            .screens
            .iter()
            .filter(|screen| screen.component == component)
            .map(|screen| screen.id.as_str())
            .collect(),
    };
    if screen_stylesheet_evidence_missing(source_model, document, &target_screens) {
        return true;
    }
    let empty_runtime_table = selected.is_some()
        && source_model
            .built_css_cascade
            .as_ref()
            .is_some_and(|table| {
                table.rules.is_empty()
                    && table.unknown_sheets.is_empty()
                    && table.match_limits.is_empty()
            });
    let mut observed_any = false;
    let mut observed_incomplete_document = false;
    let mut observed_stylesheet = false;
    let mut observed_unproven_script = false;
    let mut observed_class = false;
    let mut has_unreadable_sheet = false;
    for evidence in &document.style_evidence {
        if !target_screens.contains(evidence.screen.as_str()) {
            continue;
        }
        // A complete runtime inventory can account for script and class hints even
        // when it yielded no style rules. Readable files are checked independently.
        if empty_runtime_table
            && evidence
                .observed
                .contains(&sm::StyleEvidenceKind::NoAuthorStyleRules)
            && !evidence
                .observed
                .contains(&sm::StyleEvidenceKind::IncompleteDocument)
            && !evidence
                .observed
                .contains(&sm::StyleEvidenceKind::StylesheetImport)
            && evidence.unreadable_stylesheets.is_empty()
        {
            continue;
        }
        has_unreadable_sheet |= !evidence.unreadable_stylesheets.is_empty();
        observed_any |= !evidence.observed.is_empty();
        for kind in &evidence.observed {
            match kind {
                sm::StyleEvidenceKind::IncompleteDocument => observed_incomplete_document = true,
                sm::StyleEvidenceKind::StylesheetLink
                | sm::StyleEvidenceKind::StyleElement
                | sm::StyleEvidenceKind::StylesheetImport => observed_stylesheet = true,
                sm::StyleEvidenceKind::UnprovenScript => observed_unproven_script = true,
                sm::StyleEvidenceKind::ClassAttribute => observed_class = true,
                sm::StyleEvidenceKind::StyleAttribute
                | sm::StyleEvidenceKind::NoAuthorStyleRules => {}
            }
        }
    }
    if observed_incomplete_document {
        return true;
    }
    if !observed_any || has_unreadable_sheet {
        return false;
    }
    let cascade_rules = source_model
        .built_css_cascade
        .as_ref()
        .is_some_and(|cascade| !cascade.rules.is_empty());
    let document_rules = !document.display_classes.is_empty()
        || document
            .root
            .as_ref()
            .is_some_and(|part| !part.style.is_empty())
        || document
            .body
            .as_ref()
            .is_some_and(|part| !part.style.is_empty());
    if observed_stylesheet || observed_unproven_script {
        return !(cascade_rules || document_rules);
    }
    if observed_class {
        return !(cascade_rules || document_rules || node_has_non_inline_style_values(root));
    }
    !(cascade_rules || document_rules || node_has_modeled_style_values(root))
}

fn stylesheet_range_matches(sheet: &sm::ReadableStylesheet, location: &sm::Location) -> bool {
    match (sheet.source_start, sheet.source_end) {
        (Some(start), Some(end)) => location.start < end && start < location.end,
        _ => true,
    }
}

/// Whether a rule declaration is exact source evidence for a readable sheet.
/// Paths are already resolved project-relative model paths; no suffix or seed
/// matching is used because identical tails are not identity evidence. Inline
/// sheets additionally require overlap with their byte range in the HTML file.
fn declaration_matches_stylesheet(sheet: &sm::ReadableStylesheet, location: &sm::Location) -> bool {
    sheet
        .file
        .as_ref()
        .is_some_and(|file| file == &location.file && stylesheet_range_matches(sheet, location))
        || sheet
            .cascade_file
            .as_ref()
            .is_some_and(|file| file == &location.file)
        || sheet
            .href
            .as_ref()
            .is_some_and(|href| href == &location.file)
}

fn nonzero_sha256(hash: &str) -> bool {
    hash.len() == 64
        && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        && hash.bytes().any(|byte| byte != b'0')
}

/// Extraction can retain two project files for one served asset (for example an
/// installed document root and its `dist` copy) while cascade discovery keeps
/// only one copy. Equal nonzero content hashes are exact rule identity, unlike
/// a path suffix; use them only for a whole file-backed sheet, never for an
/// inline byte range.
fn stylesheet_hash_matches_location(
    sheet: &sm::ReadableStylesheet,
    location: &sm::Location,
    source_model: &sm::SourceModel,
) -> bool {
    if sheet.source_start.is_some() || sheet.source_end.is_some() {
        return false;
    }
    let Some(file) = &sheet.file else {
        return false;
    };
    let Some(sheet_hash) = source_model
        .files
        .iter()
        .find(|source| &source.path == file)
        .map(|source| &source.sha256)
    else {
        return false;
    };
    if !nonzero_sha256(sheet_hash) {
        return false;
    }
    source_model
        .files
        .iter()
        .any(|source| source.path == location.file && &source.sha256 == sheet_hash)
}

/// A sheet is represented when a cascade declaration comes from it, or when the cascade
/// was built from the sheet's own serialized text (`cascadeFile`, a model file). The
/// latter covers a sheet with no style rules, such as one holding only `@font-face`:
/// it contributes nothing to any cell, which is a fact, not missing evidence.
fn stylesheet_represented_in_cascade(
    sheet: &sm::ReadableStylesheet,
    source_model: &sm::SourceModel,
) -> bool {
    let built_from_sheet = sheet.cascade_file.as_ref().is_some_and(|cascade_file| {
        source_model.built_css_cascade.is_some()
            && source_model
                .files
                .iter()
                .any(|file| &file.path == cascade_file)
    });
    built_from_sheet
        || source_model
            .built_css_cascade
            .as_ref()
            .is_some_and(|cascade| {
                cascade.rules.iter().any(|rule| {
                    rule.declarations.iter().any(|declaration| {
                        declaration_matches_stylesheet(sheet, &declaration.from.location)
                            || stylesheet_hash_matches_location(
                                sheet,
                                &declaration.from.location,
                                source_model,
                            )
                    })
                })
            })
}

fn readable_sheet_is_marked_unreadable(
    sheet: &sm::ReadableStylesheet,
    unreadable: &[sm::UnreadableStylesheet],
) -> bool {
    unreadable.iter().any(|entry| {
        sheet.href.as_ref() == Some(&entry.href)
            || sheet.file.as_ref() == Some(&entry.href)
            || sheet.cascade_file.as_ref() == Some(&entry.href)
    })
}

/// A readable initial sheet whose rules do not appear in the author cascade is
/// missing evidence. Its unknown selectors and importance could affect every
/// element, independent of whether other sheets are represented.
fn screen_stylesheet_evidence_missing(
    source_model: &sm::SourceModel,
    document: &sm::DocumentStyle,
    target_screens: &BTreeSet<&str>,
) -> bool {
    for evidence in &document.style_evidence {
        if !target_screens.contains(evidence.screen.as_str()) {
            continue;
        }
        for sheet in &evidence.readable_stylesheets {
            if readable_sheet_is_marked_unreadable(sheet, &evidence.unreadable_stylesheets) {
                continue;
            }
            if !stylesheet_represented_in_cascade(sheet, source_model) {
                return true;
            }
        }
    }
    false
}

const STYLE_EVIDENCE_MISSING_REASON: &str = "style evidence missing";

const TIME_DEPENDENT_PROP: &str = "data-dui-time-dependent";

const TIME_DEPENDENT_REASON: &str = "time-dependent: a timer or animation frame changed this element after time advanced, so its settled state depends on when the screen is read";

/// Execution records elements that a timer or animation-frame callback changed after
/// virtual time advanced (`data-dui-time-dependent`). Their settled values describe one
/// moment, not the screen, so every cascaded value on them becomes unresolved.
pub(super) fn mark_time_dependent(node: &mut sm::Node) -> u64 {
    let mut count = node
        .children_mut()
        .iter_mut()
        .map(|child| mark_time_dependent(child))
        .sum();
    if let sm::Node::Element(element) = node
        && element
            .props
            .get(TIME_DEPENDENT_PROP)
            .and_then(literal)
            .is_some_and(|value| value.as_str() == Some("timer"))
    {
        element.generated_text = None;
        element.marker = None;
        for declaration in &mut element.style {
            if declaration.when.is_some()
                || matches!(&declaration.value, sm::StyleValue::Unresolved { reason, .. } if reason == TIME_DEPENDENT_REASON)
            {
                continue;
            }
            let text = match &declaration.value {
                sm::StyleValue::Unresolved { text, .. } => text.clone(),
                _ => declaration.from.text.clone(),
            };
            declaration.value = sm::StyleValue::Unresolved {
                text,
                reason: TIME_DEPENDENT_REASON.into(),
                refinement: None,
            };
            count += 1;
        }
    }
    count
}

pub(super) fn mark_style_evidence_missing(node: &mut sm::Node) -> u64 {
    let mut count = node
        .children_mut()
        .iter_mut()
        .map(|child| mark_style_evidence_missing(child))
        .sum();
    if let sm::Node::Element(element) = node {
        for declaration in &mut element.style {
            if declaration.when.is_none()
                && matches!(
                    declaration.from.syntax,
                    sm::StyleSyntax::Class
                        | sm::StyleSyntax::Inline
                        | sm::StyleSyntax::Modifier
                        | sm::StyleSyntax::Stylesheet
                        | sm::StyleSyntax::Theme
                        | sm::StyleSyntax::UserAgent
                )
            {
                let text = match &declaration.value {
                    sm::StyleValue::Unresolved { text, .. } => text.clone(),
                    _ => declaration.from.text.clone(),
                };
                declaration.value = sm::StyleValue::Unresolved {
                    text,
                    reason: STYLE_EVIDENCE_MISSING_REASON.into(),
                    refinement: None,
                };
                count += 1;
            }
        }
    }
    count
}
