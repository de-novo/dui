//! The layout of an expanded page, kept for the next question about the same page.

use crate::archive_text::{ArchiveText, FontSession, PageTexts};
use dui_core::source_model::SourceModel;
use dui_layout::{BoxTree, LayoutFacts, LayoutInput, layout_model_with_inline_containment};
use std::collections::BTreeSet;

pub(crate) struct PageLayout {
    input: LayoutInput,
    contained: BTreeSet<String>,
    pub(super) tree: BoxTree,
    pub(super) facts: LayoutFacts,
    pub(super) texts: PageTexts,
}

impl PageLayout {
    /// `contained` names the elements with inline containment.
    pub(super) fn of(
        fonts: &mut FontSession<'_>,
        model: &SourceModel,
        input: LayoutInput,
        contained: BTreeSet<String>,
    ) -> Result<Self, String> {
        let mut measurer = ArchiveText::new(model, fonts);
        let (tree, facts) =
            layout_model_with_inline_containment(model, &input, &mut measurer, &contained)
                .map_err(|error| format!("layout-unavailable: {error}"))?;
        Ok(Self {
            input,
            contained,
            tree,
            facts,
            texts: measurer.into_texts(),
        })
    }

    /// Whether a layout of the same model for `input` would be this one.
    pub(super) fn answers(&self, input: &LayoutInput, contained: &BTreeSet<String>) -> bool {
        self.input == *input && self.contained == *contained
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::measurement_feedback::{MeasurementViewport, measurement_feedback},
        *,
    };
    use serde_json::json;

    fn page() -> SourceModel {
        let location = json!({"file":"a.html","line":1,"column":1,"start":0,"end":1});
        let text = json!({"kind":"text","id":"text@0","location":location,
            "parts":[{"kind":"literal","value":"a text of several words that wraps in its box"}]});
        let root = json!({"kind":"element","id":"root@0","tag":"div","location":location,
            "props":{"data-dui-execution-xpath":{"kind":"literal","value":"/html[1]"}},
            "children":[text]});
        serde_json::from_value(json!({
            "schemaVersion":1,
            "extractor":{"name":"test","version":"0"},
            "files":[],
            "components":[{"id":"page","name":"page","location":location,"root":root}]
        }))
        .expect("model")
    }

    #[test]
    fn a_kept_layout_gives_the_same_answers_as_a_new_one() {
        let model = page();
        let mut fonts = FontSession::new(std::path::Path::new("model.json"));
        let mut answers = |known| {
            measurement_feedback(
                &mut fonts,
                &mut json!({"reads":[]}),
                &model,
                "page",
                MeasurementViewport {
                    width: 120.0,
                    height: 400.0,
                    root_font_size: Some(16.0),
                    empty_cascade_complete: true,
                },
                None,
                known,
            )
            .expect("answers")
            .answers
        };
        let new = answers(None);
        let input = |width| LayoutInput {
            component: "page".to_owned(),
            width,
            height: 400.0,
            root_font_size: Some(16.0),
            font_scale: None,
            zoom: None,
            color_scheme: None,
        };
        let layout = |width| {
            let mut fonts = FontSession::new(std::path::Path::new("model.json"));
            PageLayout::of(&mut fonts, &model, input(width), BTreeSet::new()).expect("layout")
        };
        assert!(layout(120.0).answers(&input(120.0), &BTreeSet::new()));
        assert_eq!(answers(Some(layout(120.0))), new);
        // The layout of another width is not taken for this one.
        assert!(!layout(600.0).answers(&input(120.0), &BTreeSet::new()));
        assert_eq!(answers(Some(layout(600.0))), new);
    }
}

#[cfg(test)]
mod compare;
