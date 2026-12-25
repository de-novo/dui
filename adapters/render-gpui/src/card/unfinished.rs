//! A card that is being laid out. Laying out a large screen takes much longer than a frame, so
//! a viewer does it in parts and shows what comes in between.

use super::{ArchiveFiles, Card};
use crate::{RenderEnv, model_in_turns::free};
use dui_layout::turns;
use gpui::WindowTextSystem;
use serde_json::Value;
use std::{pin::Pin, rc::Rc};

/// The layout of a card up to a rest. It holds all it reads, and dropping it ends it.
pub struct Unfinished(Pin<Box<dyn Future<Output = Result<Card, String>>>>);

impl Unfinished {
    /// Begins to lay out what [`Card::lay_out`] does at once. Nothing is done before
    /// [`Self::go_on`].
    pub fn new(
        model: Rc<Value>,
        env: RenderEnv,
        files: Option<ArchiveFiles>,
        text: Rc<WindowTextSystem>,
    ) -> Self {
        Self(Box::pin(async move {
            let card = Card::lay_out_in_turns(&model, &env, files.as_ref(), text).await;
            if let Ok(model) = Rc::try_unwrap(model) {
                free(model).await;
            }
            card
        }))
    }

    /// Goes on until the card is finished or, after a step, it is `late`. The card is the same
    /// one, however often the layout rested.
    pub fn go_on(&mut self, late: impl FnMut() -> bool) -> Option<Result<Card, String>> {
        turns::go_on(self.0.as_mut(), late)
    }
}
