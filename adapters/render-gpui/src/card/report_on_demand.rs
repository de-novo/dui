//! What a card could not draw, made when somebody asks. The report takes about as long as a
//! quarter of the layout and no picture needs it, so a map of many screens does without.

use super::Card;
use crate::{
    RenderReport, model_in_turns::free_later, report::report_in_turns, report_layout,
    shared::embedded_document,
};
use dui_layout::turns::{self, finish, turn};
use serde_json::Value;
use std::{pin::Pin, rc::Rc};

impl Card {
    /// What the picture does not show. `model` is the one the card was laid out from. The first
    /// call makes the report, every other one gives the same.
    pub fn report(&self, model: &Value) -> Rc<RenderReport> {
        finish(self.report_in_turns(model))
    }

    /// The report, if somebody has asked for it already.
    pub fn known_report(&self) -> Option<Rc<RenderReport>> {
        self.report.borrow().clone()
    }

    async fn report_in_turns(&self, model: &Value) -> Rc<RenderReport> {
        if let Some(known) = self.known_report() {
            return known;
        }
        let env = &self.env;
        let mut report = report_in_turns(
            model,
            env,
            self.layout.settles,
            Some((&self.layout.tree, &self.layout.resolved_insets)),
        )
        .await;
        turn().await;
        report_layout(&mut report, &self.layout.tree);
        turn().await;
        crate::glyph_smoothing::report_in_shared_window(model, &mut report);
        turn().await;
        // Images whose bytes the painter cannot draw are known once the context loaded them.
        self.context.report_unloaded_images(env, &mut report);
        self.layout.report_fonts(&mut report, Some(&self.context));
        turn().await;
        embedded_document::report(&self.context, &self.layout.tree.root, &mut report);
        let report = Rc::new(report);
        self.report.replace(Some(report.clone()));
        report
    }
}

/// The report of a card up to a rest. It holds all it reads, and dropping it ends it.
pub struct UnfinishedReport(Pin<Box<dyn Future<Output = Rc<RenderReport>>>>);

impl UnfinishedReport {
    /// Begins to make what [`Card::report`] makes at once. Nothing is done before
    /// [`Self::go_on`].
    pub fn new(card: Rc<Card>, model: Value) -> Self {
        Self(Box::pin(async move {
            let report = card.report_in_turns(&model).await;
            free_later(model);
            report
        }))
    }

    /// Goes on until the report is made or, after a step, it is `late`.
    pub fn go_on(&mut self, late: impl FnMut() -> bool) -> Option<Rc<RenderReport>> {
        turns::go_on(self.0.as_mut(), late)
    }
}
