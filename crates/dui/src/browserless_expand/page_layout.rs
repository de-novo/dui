//! The layout of an expanded page, kept for the next question about the same page.

use crate::archive_text::{ArchiveText, FontSession, PageTexts};
use dui_core::source_model::{self as sm, SourceModel};
use dui_layout::{
    BoxTree, LayoutFacts, LayoutInput, layout_model_with_inline_containment,
    layout_model_without_open_bars,
};
use std::{borrow::Cow, collections::BTreeSet};

/// A borrowed evidence tree is the page root itself. Only a tree with
/// pending styles converted to unmodeled declarations needs to travel along.
struct PageEvidence {
    pending: Option<sm::Node>,
    proofs: dui_layout_reads::LayoutProofs,
}

/// What a layout does with a vertical scrollbar that waits for the contents of its box.
#[derive(Clone, Copy)]
pub(super) enum OpenBars {
    /// Every width that it could change stays unproven.
    Open,
    /// It is taken as absent, which is a guess.
    Absent,
}

pub(crate) struct PageLayout {
    evidence: Option<Box<PageEvidence>>,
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
        bars: OpenBars,
    ) -> Result<Self, String> {
        let mut measurer = ArchiveText::new(model, fonts);
        let lay_out = match bars {
            OpenBars::Open => layout_model_with_inline_containment,
            OpenBars::Absent => layout_model_without_open_bars,
        };
        let (tree, facts) = lay_out(model, &input, &mut measurer, &contained)
            .map_err(|error| format!("layout-unavailable: {error}"))?;
        Ok(Self {
            evidence: None,
            input,
            contained,
            tree,
            facts,
            texts: measurer.into_texts(),
        })
    }

    /// The index borrows the evidence, so move it here only after the
    /// container proof has consumed the index.
    pub(super) fn keep_evidence(
        &mut self,
        evidence: Cow<'_, sm::Node>,
        proofs: dui_layout_reads::LayoutProofs,
    ) {
        let pending = match evidence {
            Cow::Borrowed(_) => None,
            Cow::Owned(tree) => Some(tree),
        };
        self.evidence = Some(Box::new(PageEvidence { pending, proofs }));
    }

    pub(super) fn take_evidence<'a>(
        &mut self,
        input: &LayoutInput,
        root: &'a sm::Node,
    ) -> Option<(Cow<'a, sm::Node>, dui_layout_reads::LayoutProofs)> {
        if self.input != *input {
            return None;
        }
        let page = self.evidence.take()?;
        Some((
            page.pending.map_or(Cow::Borrowed(root), Cow::Owned),
            page.proofs,
        ))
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
        check_page(page(), false);
        let mut model = page();
        let sm::Node::Element(root) = &mut model.components[0].root else {
            panic!("missing root")
        };
        root.style.push(
            serde_json::from_value(json!({
                "property":"hyphenation", "value":{"kind":"keyword","value":"auto"},
                "from":{"text":"hyphens: auto","syntax":"stylesheet","location":root.location}
            }))
            .expect("pending style"),
        );
        check_page(model, true);
    }

    fn check_page(model: SourceModel, pending: bool) {
        let mut fonts = FontSession::new(std::path::Path::new("model.json"));
        let report = dui_expand::BuiltCssCascadeReport::default();
        let mut answers = |known| {
            let result = measurement_feedback(
                &mut fonts,
                &mut json!({"reads":[{
                    "api":"getBoundingClientRect","status":"unknown","xpath":"/html[1]"
                }]}),
                &model,
                "page",
                MeasurementViewport {
                    width: 120.0,
                    height: 400.0,
                    root_font_size: Some(16.0),
                    empty_cascade_complete: true,
                },
                Some(&report),
                known,
            )
            .expect("answers");
            assert!(result.layout.expect("layout").evidence.is_none());
            result.answers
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
            let (_, page) = super::super::container_fixed_point::layout_proven_container_sizes(
                &mut fonts,
                &model,
                LayoutInput {
                    component: "page".to_owned(),
                    width,
                    height: 400.0,
                    root_font_size: Some(16.0),
                    font_scale: None,
                    zoom: None,
                    color_scheme: None,
                },
                Some(&report),
                OpenBars::Open,
            )
            .expect("container layout");
            assert_eq!(
                page.evidence.as_ref().expect("proofs").pending.is_some(),
                pending
            );
            page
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
