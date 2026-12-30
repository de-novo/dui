//! What a page is good for after it was loaded once and closed.

use super::page::TakeStep;
use crate::{
    browserless_expand::StaysOpen,
    restyle::{Restyle, SheetSwaps},
};
use dui_ports::FollowEnd;
use serde_json::Value;
use std::sync::{Arc, atomic::AtomicBool};

/// A page that was loaded once, to be drawn again with other stylesheets or to be opened again.
pub(super) trait Restylable: Send + Sync {
    /// Whether a change can reach an element of the page.
    fn reached_by(&self, restyle: &Restyle) -> bool;

    /// Whether the last picture has another size of something than the page was told: its
    /// scripts may do something else.
    fn is_refuted(&self) -> bool;

    /// Reads the document again, for a server that is not to be asked for it at another time.
    fn renew(&self, cancel: &AtomicBool) -> Result<(), String>;

    /// Opens the page again and keeps it open. A picture that `is_drawn` of it needs no other one
    /// while the server has nothing else.
    fn follow(
        &self,
        stays: StaysOpen,
        is_drawn: bool,
        take: TakeStep<'_>,
    ) -> Result<FollowEnd, String>;

    fn restyled(&self, swaps: &SheetSwaps) -> Result<(Arc<[u8]>, Value), String>;
}

/// How a waiting screen gets its next picture.
pub(super) enum Job {
    /// Its page runs afresh.
    Load,
    /// Only stylesheets changed since its page was loaded.
    Restyle(Arc<dyn Restylable>, SheetSwaps),
}
