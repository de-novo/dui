//! Owns which fonts the picture of a followed page is drawn with: each one that its text needs,
//! named by its content, and a note for each that nobody could read.

use super::request::PrepareModelRequest;
use crate::{
    archive_text::{ArchiveText, FontSession, unread_faces},
    served_fonts::FontServer,
};
use dui_core::source_model::{Diagnostic, FONT_MISSING, FontFace, FontSource, SourceModel};
use dui_layout::{BoxTree, LayoutInput, layout_model};
use std::collections::{BTreeMap, BTreeSet};

/// Reads the fonts that the text of `model` needs in its `layout`, from the project or from
/// `server`, and names them in the model.
pub(super) fn read(
    model: &mut SourceModel,
    request: &PrepareModelRequest<'_>,
    server: &FontServer,
    runtime_fonts: BTreeMap<String, Vec<u8>>,
    layout: Option<&BoxTree>,
) {
    if faces_of(model).next().is_none() {
        return;
    }
    let mut session = FontSession::executing(request.model_path).asking(Some(server.clone()));
    session.set_runtime_fonts(runtime_fonts);
    let own_layout = match layout {
        Some(_) => None,
        None => laid_out(model, request, &mut session),
    };
    let Some(layout) = layout.or(own_layout.as_ref()) else {
        return;
    };
    let unread = unread_faces(model, &mut session, &layout.root);
    let notes = notes(model, server, &unread);
    name_served(model, server);
    model.diagnostics.extend(notes);
}

/// Gives each font that `server` answered with already its content instead of its address.
pub(super) fn name_served(model: &mut SourceModel, server: &FontServer) {
    let faces = model.document_style.iter_mut();
    for source in faces
        .flat_map(|style| &mut style.font_faces)
        .flat_map(|face| &mut face.sources)
    {
        if let Some(Ok(font)) = server.known_font(source)
            && let FontSource::External { format, tech, .. } = source
        {
            *source = font.source(format.take(), std::mem::take(tech));
        }
    }
}

fn faces_of(model: &SourceModel) -> impl Iterator<Item = &FontFace> {
    let styles = model.document_style.iter();
    styles.flat_map(|style| &style.font_faces)
}

fn laid_out(
    model: &SourceModel,
    request: &PrepareModelRequest<'_>,
    session: &mut FontSession<'_>,
) -> Option<BoxTree> {
    let options = request.expand_options?;
    let viewport = options.viewport?;
    let input = LayoutInput {
        component: options.component.clone(),
        width: viewport.width,
        height: viewport.height?,
        root_font_size: options.root_font_size,
        font_scale: None,
        zoom: None,
        color_scheme: None,
    };
    layout_model(model, &input, &mut ArchiveText::new(model, session)).ok()
}

/// A note for each family with a face in `unread`: a browser shows its text otherwise.
fn notes(model: &SourceModel, server: &FontServer, unread: &BTreeSet<usize>) -> Vec<Diagnostic> {
    let mut reasons = BTreeMap::<&str, BTreeSet<String>>::new();
    for (_, face) in (faces_of(model).enumerate()).filter(|(index, _)| unread.contains(index)) {
        let found = face
            .sources
            .iter()
            .filter_map(|source| reason(source, server));
        reasons.entry(&face.family).or_default().extend(found);
    }
    let note = |(family, reasons): (&str, BTreeSet<String>)| {
        let reasons = reasons.into_iter().collect::<Vec<_>>().join("; ");
        Diagnostic {
            code: FONT_MISSING.to_owned(),
            message: format!("Font \"{family}\" is missing: {reasons}"),
            location: None,
        }
    };
    reasons.into_iter().map(note).collect()
}

fn reason(source: &FontSource, server: &FontServer) -> Option<String> {
    match source {
        FontSource::Local { .. } => None,
        FontSource::Asset { path, .. } | FontSource::Unavailable { path, .. } => {
            Some(format!("{path} cannot be read"))
        }
        FontSource::External { url, .. } => Some(match server.known_font(source) {
            Some(Err(reason)) => reason,
            Some(Ok(_)) => format!("{url} cannot be read"),
            None => format!("{url} has no answer"),
        }),
    }
}
