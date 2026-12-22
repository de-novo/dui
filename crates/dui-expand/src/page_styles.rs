//! The page styles that apply to one screen.

use crate::options::{ExpandError, error};
use dui_core::source_model as sm;

/// Resolve ordered CSS input only for the selected HTML file. Executed stylesheets
/// may subsequently replace this table. No path is opened during expansion.
pub fn select_page_styles(model: &mut sm::SourceModel, component: &str) -> Result<(), ExpandError> {
    let Some(document) = &mut model.document_style else {
        return Ok(());
    };
    let Some(pages) = document.page_styles.take() else {
        return Ok(());
    };
    if model.built_css_cascade.is_some() {
        return Err(error("page styles conflict with a shared cascade"));
    }
    let file = &model
        .components
        .iter()
        .find(|c| c.id == component)
        .ok_or_else(|| error("page style target is missing"))?
        .location
        .file;
    let mut groups = pages
        .groups
        .into_iter()
        .filter(|g| g.documents.contains(file));
    let group = groups
        .next()
        .ok_or_else(|| error("document stylesheet ownership is missing"))?;
    if groups.next().is_some() || group.order.len() > sm::PageStyles::MAX_SHEETS {
        return Err(error("ambiguous or oversized document stylesheet sequence"));
    }
    let mut remaining = sm::PageStyles::MAX_BYTES;
    let mut sheets = Vec::new();
    for index in group.order {
        let source = pages
            .sources
            .get(index)
            .ok_or_else(|| error("unknown page stylesheet"))?;
        remaining = remaining
            .checked_sub(source.css.len())
            .ok_or_else(|| error("page stylesheet budget exceeded"))?;
        let parsed =
            dui_css::StylesheetFile::parse(&source.file, source.css.clone()).map_err(error)?;
        let sheet = match source.offset {
            Some(offset) => {
                if offset.line == 0
                    || offset.column == 0
                    || u32::try_from(source.css.len())
                        .ok()
                        .and_then(|len| offset.byte.checked_add(len))
                        .is_none()
                {
                    return Err(error("invalid page stylesheet offset"));
                }
                dui_css::OffsetStylesheetFile::new(parsed, offset.byte, offset.line, offset.column)
            }
            None => dui_css::OffsetStylesheetFile::unshifted(parsed),
        };
        sheets.push(sheet);
    }
    let inputs = sheets
        .iter()
        .enumerate()
        .map(|(i, file)| dui_css::IndependentStylesheet {
            file,
            order_tied: false,
            order_group: i as u32,
        })
        .collect::<Vec<_>>();
    let parsed_table = dui_css::parse_independent_files(&inputs);
    // Parse-time drops are correct per CSS Syntax but never silent: expansion input
    // diagnostics are carried into the expansion output unchanged.
    model.diagnostics.extend(parsed_table.drops.iter().cloned());
    let mut table = parsed_table.model;
    table.unknown_sheets = group.unknown_sheets;
    if !sheets.is_empty() || !table.unknown_sheets.is_empty() {
        model.built_css_cascade = Some(table);
    }
    document.font_faces = group.font_faces;
    document.font_palette_values = group.font_palette_values;
    document.external_stylesheets = group.external_stylesheets;
    if *document == sm::DocumentStyle::default() {
        model.document_style = None;
    }
    Ok(())
}
