//! Finds the faces that the shown text needs, by the characters in its lines. A browser loads
//! those and no other one.

use super::{ArchiveText, Asked, FontSession, face_choice::matching_faces, font_data::FontData};
use dui_core::source_model::{FontFace, FontSource, SourceModel};
use dui_layout::{
    BoxNode, TextStyle,
    font_matching::{WebFamily, web_families},
};
use std::collections::{BTreeMap, BTreeSet};

/// Reads each face that the text below `root` needs, and gives the places of those that could not
/// be read among the faces of `model`.
pub(crate) fn unread_faces(
    model: &SourceModel,
    session: &mut FontSession<'_>,
    root: &BoxNode,
) -> BTreeSet<usize> {
    let mut faces = NeededFaces {
        text: ArchiveText::new(model, session),
        fonts: BTreeMap::new(),
        seen: BTreeSet::new(),
        unread: BTreeSet::new(),
    };
    let mut waiting = vec![root];
    while let Some(node) = waiting.pop() {
        for line in &node.text_lines {
            faces.read_for(&line.text, &line.style);
        }
        waiting.extend(&node.children);
    }
    faces.unread
}

struct NeededFaces<'a, 's> {
    text: ArchiveText<'a, 's>,
    fonts: BTreeMap<usize, Option<FontData>>,
    seen: BTreeSet<(String, Asked, char)>,
    unread: BTreeSet<usize>,
}

impl NeededFaces<'_, '_> {
    fn read_for(&mut self, text: &str, style: &TextStyle) {
        let Ok(asked) = self.text.asked(style) else {
            return;
        };
        let family = &style.font.family;
        let Some(names) = dui_css::value::font_family_parts(family) else {
            return;
        };
        for ch in text.chars().filter(|ch| !ch.is_control()) {
            if self.seen.insert((family.clone(), asked, ch)) {
                self.read_for_character(&names, asked, ch);
            }
        }
    }

    /// Goes through the families until a face draws `ch`, as a browser does. A family without a
    /// rule can be an installed one, which dui does not know.
    fn read_for_character(&mut self, names: &[String], asked: Asked, ch: char) {
        for family in web_families(names.iter().map(String::as_str)) {
            let WebFamily::Named(name) = family else {
                return;
            };
            let Some(candidates) = self.text.families.get(&name.to_ascii_lowercase()) else {
                continue;
            };
            let Ok(faces) = matching_faces(candidates, asked.wanted(), ch) else {
                continue;
            };
            let faces: Vec<_> = (faces.into_iter())
                .map(|candidate| (candidate.index, candidate.face))
                .collect();
            for (index, face) in faces {
                let font = self.fonts.entry(index).or_insert_with(|| {
                    let ArchiveText {
                        session, records, ..
                    } = &mut self.text;
                    session.read(face, records)
                });
                match font {
                    Some(font) if font.maps_character(ch) != Ok(false) => return,
                    Some(_) => {}
                    // A space has the width of the face, but nobody sees another one.
                    None if ch.is_whitespace() || !names_a_file(face) => {}
                    None => {
                        self.unread.insert(index);
                    }
                }
            }
        }
    }
}

/// A rule can also only rename a font that is installed.
pub(super) fn names_a_file(face: &FontFace) -> bool {
    let is_file = |source: &FontSource| match source {
        FontSource::Local { .. } => false,
        FontSource::Asset { .. } | FontSource::Unavailable { .. } | FontSource::External { .. } => {
            true
        }
    };
    face.sources.iter().any(is_file)
}
