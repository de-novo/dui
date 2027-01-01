//! Walks a model and marks the features it needs.

use crate::source_model::built_css::cascade::BuiltCssCascade;
use crate::source_model::document_style::DocumentStyle;
use crate::source_model::edge::EdgeTarget;
use crate::source_model::model::SourceModel;
use crate::source_model::property::StyleProperty;
use crate::source_model::reader::ReaderFeature;
use crate::source_model::value::StyleValue;
use std::collections::BTreeMap;

/// The reader feature of a keyword that joined a property after the first v1 readers.
pub(super) fn added_keyword(
    property: StyleProperty,
    mut value: &StyleValue,
) -> Option<ReaderFeature> {
    while let StyleValue::Token {
        resolved: Some(nested),
        ..
    }
    | StyleValue::Unresolved {
        refinement: Some(nested),
        ..
    } = value
    {
        value = nested;
    }
    let StyleValue::Keyword { value } = value else {
        return None;
    };
    [
        (
            StyleProperty::JustifyContent,
            "stretch",
            ReaderFeature::JustifyContentStretch,
        ),
        (
            StyleProperty::TableLayout,
            "grow",
            ReaderFeature::TableLayoutGrow,
        ),
        (
            StyleProperty::ReplacedContentFit,
            "fit-width",
            ReaderFeature::NativeStyleKeyword,
        ),
        (
            StyleProperty::ReplacedContentFit,
            "fit-height",
            ReaderFeature::NativeStyleKeyword,
        ),
        (
            StyleProperty::VerticalAlign,
            "text-middle",
            ReaderFeature::NativeStyleKeyword,
        ),
        (
            StyleProperty::VerticalAlign,
            "line-middle",
            ReaderFeature::NativeStyleKeyword,
        ),
        (
            StyleProperty::WordBreak,
            "auto-phrase",
            ReaderFeature::NativeStyleKeyword,
        ),
        (
            StyleProperty::GridAutoFlow,
            "row-lanes",
            ReaderFeature::NativeStyleKeyword,
        ),
        (
            StyleProperty::GridAutoFlow,
            "column-lanes",
            ReaderFeature::NativeStyleKeyword,
        ),
        (
            StyleProperty::Wrap,
            "wrap-reverse",
            ReaderFeature::FlexWrapReverse,
        ),
        (
            StyleProperty::Wrap,
            "balance",
            ReaderFeature::FlexWrapBalance,
        ),
        (
            StyleProperty::Wrap,
            "balance-reverse",
            ReaderFeature::FlexWrapBalance,
        ),
    ]
    .into_iter()
    .find(|(owner, keyword, _)| *owner == property && keyword == value)
    .map(|(_, _, feature)| feature)
}

#[derive(Default)]
pub(in crate::source_model::validate) struct FeatureScan {
    pub(super) uses: BTreeMap<ReaderFeature, String>,
}

impl FeatureScan {
    pub(in crate::source_model::validate) fn mark(
        &mut self,
        feature: ReaderFeature,
        pointer: &str,
    ) {
        self.uses
            .entry(feature)
            .or_insert_with(|| pointer.to_owned());
    }

    pub(in crate::source_model::validate) fn model(&mut self, model: &SourceModel) {
        if model.environment.is_some() {
            self.mark(ReaderFeature::ExpansionEnvironment, "/environment");
        }
        if model.text_selection.is_some() {
            self.mark(ReaderFeature::TextSelection, "/textSelection");
        }
        if !model.redirect_edges.is_empty() {
            self.mark(ReaderFeature::RedirectEdge, "/redirectEdges");
        }
        if !model.document_ancestry.is_empty() {
            self.mark(ReaderFeature::DocumentAncestry, "/documentAncestry");
        }
        if model
            .document_style
            .as_ref()
            .is_some_and(|d| d.page_styles.is_some())
        {
            self.mark(ReaderFeature::BuiltCssCascade, "/documentStyle/pageStyles");
        }
        if let Some(cascade) = &model.built_css_cascade {
            self.mark(ReaderFeature::BuiltCssCascade, "/builtCssCascade");
            self.added_keywords(cascade);
        }
        if model
            .executed_document
            .as_ref()
            .and_then(|document| document.replay.as_ref())
            .is_some_and(|replay| replay.departure.is_some())
        {
            self.mark(
                ReaderFeature::ReplayDeparture,
                "/executedDocument/replay/departure",
            );
        }
        for (index, screen) in model.screens.iter().enumerate() {
            if !screen.layout_chain.is_empty() {
                self.mark(
                    ReaderFeature::ScreenLayoutChain,
                    &format!("/screens/{index}/layoutChain"),
                );
            }
            if screen.ends_at.is_some() {
                self.mark(
                    ReaderFeature::ScreenEnd,
                    &format!("/screens/{index}/endsAt"),
                );
            }
            if screen.shown_state.is_some() {
                self.mark(
                    ReaderFeature::ScreenShownState,
                    &format!("/screens/{index}/shownState"),
                );
            }
            if !screen.departures.is_empty() {
                self.mark(
                    ReaderFeature::ScreenDepartures,
                    &format!("/screens/{index}/departures"),
                );
            }
        }
        for (index, component) in model.components.iter().enumerate() {
            let pointer = format!("/components/{index}");
            for (slot_index, slot) in component.slots.iter().enumerate() {
                if let Some(initial) = &slot.initial {
                    self.expr(&format!("{pointer}/slots/{slot_index}/initial"), initial);
                }
                if let Some(first_visit) = &slot.first_visit {
                    self.expr(
                        &format!("{pointer}/slots/{slot_index}/firstVisit"),
                        first_visit,
                    );
                }
            }
            self.node(&format!("{pointer}/root"), &component.root);
        }
        if let Some(document) = &model.document_style {
            self.document_style(document);
        }
        for (index, token) in model.tokens.iter().enumerate() {
            self.style_value(&format!("/tokens/{index}/value"), &token.value);
            for (mode, value) in &token.modes {
                self.style_value(&format!("/tokens/{index}/modes/{mode}"), value);
            }
        }
        for (index, edge) in model.edges.iter().enumerate() {
            if edge.address.is_some() {
                self.mark(
                    ReaderFeature::EdgeAddress,
                    &format!("/edges/{index}/address"),
                );
            }
            if let EdgeTarget::Opaque { expr } = &edge.to {
                self.expr(&format!("/edges/{index}/to/expr"), expr);
            }
        }
        for (index, motion) in model.motion.iter().enumerate() {
            self.motion(&format!("/motion/{index}"), motion);
        }
        for (index, animation) in model.animations.iter().enumerate() {
            self.animation(&format!("/animations/{index}"), animation);
        }
    }

    fn added_keywords(&mut self, cascade: &BuiltCssCascade) {
        for longhand in cascade
            .rules
            .iter()
            .flat_map(|rule| &rule.declarations)
            .flat_map(|declaration| {
                declaration
                    .longhands
                    .iter()
                    .chain(&declaration.omitted_longhand_resets)
            })
        {
            let property = match longhand.css_property.as_str() {
                "justify-content" => StyleProperty::JustifyContent,
                "flex-wrap" => StyleProperty::Wrap,
                _ => continue,
            };
            if let Some(feature) = added_keyword(property, &longhand.value) {
                self.mark(feature, "/builtCssCascade/rules");
            }
        }
    }

    fn document_style(&mut self, document: &DocumentStyle) {
        for (component, classes) in &document.display_classes {
            for (index, class) in classes.iter().enumerate() {
                self.declaration(
                    &format!("/documentStyle/displayClasses/{component}/{index}/declaration"),
                    &class.declaration,
                );
            }
        }
        for (name, part) in [("root", &document.root), ("body", &document.body)] {
            if let Some(part) = part {
                for (index, declaration) in part.style.iter().enumerate() {
                    self.declaration(&format!("/documentStyle/{name}/style/{index}"), declaration);
                }
            }
        }
    }
}
