//! Checks the separate stylesheets of the documents of one model.

use super::check::Check;
use crate::source_model::document_style::DocumentStyle;
use crate::source_model::page_styles::{PageStyleGroup, PageStyleSource, PageStyles};
use crate::source_model::source::Language;
use std::collections::{BTreeMap, BTreeSet};

type FileLanguages<'a> = BTreeMap<&'a str, &'a Language>;

const PATH: &str = "/documentStyle/pageStyles";

impl<'a> Check<'a> {
    pub(super) fn page_styles(&mut self, document: &DocumentStyle, pages: &PageStyles) {
        if self.model.built_css_cascade.is_some()
            || !document.font_faces.is_empty()
            || !document.external_stylesheets.is_empty()
            || pages.groups.is_empty()
        {
            self.error(
                PATH,
                "page styles require separate document groups without shared styles",
            );
        }
        let mut bytes = 0usize;
        let mut owners = BTreeSet::new();
        let files: FileLanguages<'_> = self
            .model
            .files
            .iter()
            .map(|file| (file.path.as_str(), &file.language))
            .collect();
        for source in &pages.sources {
            bytes = bytes.saturating_add(source.css.len());
            self.page_style_source(source, files.get(source.file.as_str()).copied());
        }
        if bytes > PageStyles::MAX_BYTES {
            self.error(PATH, "page styles exceed the archive limit");
        }
        for (index, group) in pages.groups.iter().enumerate() {
            if group.documents.is_empty()
                || group.documents.iter().any(|file| {
                    !matches!(files.get(file.as_str()), Some(Language::Html))
                        || !owners.insert(file.as_str())
                })
            {
                self.error(
                    PATH,
                    "expected unique HTML owners for every page style group",
                );
            }
            self.page_style_order(pages, group, &files);
            self.sorted(
                &format!("{PATH}/groups/{index}/fontFaces"),
                &group.font_faces,
                |face| &face.id,
            );
        }
    }

    fn page_style_source(&mut self, source: &PageStyleSource, language: Option<&Language>) {
        if !matches!(language, Some(Language::Css | Language::Html)) {
            self.error(PATH, "expected an archived CSS or HTML source");
        } else if let Some(offset) = source.offset
            && (!matches!(language, Some(Language::Html))
                || offset.line == 0
                || offset.column == 0
                || u32::try_from(source.css.len())
                    .ok()
                    .and_then(|len| offset.byte.checked_add(len))
                    .is_none())
        {
            self.error(PATH, "invalid inline page stylesheet offset");
        }
    }

    fn page_style_order(
        &mut self,
        pages: &PageStyles,
        group: &PageStyleGroup,
        files: &FileLanguages<'_>,
    ) {
        let mut group_bytes = 0usize;
        let mut bad_order = group.order.len() > PageStyles::MAX_SHEETS;
        for id in &group.order {
            match pages.sources.get(*id) {
                Some(source) => {
                    group_bytes = group_bytes.saturating_add(source.css.len());
                    if matches!(files.get(source.file.as_str()), Some(Language::Html))
                        && group.documents.as_slice() != std::slice::from_ref(&source.file)
                    {
                        bad_order = true;
                    }
                }
                None => bad_order = true,
            }
        }
        if bad_order {
            self.error(PATH, "invalid page stylesheet reference or inline owner");
        }
        if group_bytes > PageStyles::MAX_BYTES {
            self.error(PATH, "ordered page styles exceed the archive limit");
        }
    }
}
