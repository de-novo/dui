//! A card that is being laid out. Laying out a large screen takes much longer than a frame, so
//! a viewer does it in parts and shows what comes in between.

use super::{ArchiveFiles, Card};
use crate::RenderEnv;
use dui_layout::{FinishedLayout, turns};
use gpui::WindowTextSystem;
use serde_json::Value;
use std::{borrow::Cow, pin::Pin, rc::Rc};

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
        sent: Option<Rc<FinishedLayout>>,
    ) -> Self {
        Self(Box::pin(async move {
            let files = files.as_ref();
            match Rc::try_unwrap(model) {
                Ok(model) => {
                    Card::lay_out_in_turns(Cow::Owned(model), &env, files, text, sent).await
                }
                Err(shared) => {
                    Card::lay_out_in_turns(Cow::Borrowed(&shared), &env, files, text, sent).await
                }
            }
        }))
    }

    /// Goes on until the card is finished or, after a step, it is `late`. The card is the same
    /// one, however often the layout rested.
    pub fn go_on(&mut self, late: impl FnMut() -> bool) -> Option<Result<Card, String>> {
        crate::stages::work(|| turns::go_on(self.0.as_mut(), late))
    }
}
