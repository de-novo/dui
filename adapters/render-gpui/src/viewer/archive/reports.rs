//! Reports of what the pictures do not show, made for the screens that somebody asks about.

use super::{Archive, card::Frame};
use crate::UnfinishedReport;
use std::rc::Rc;

/// The report that is being made. The picture tells whether it is still the wanted one.
#[derive(Default)]
pub(super) struct Reports(Option<(Rc<Frame>, UnfinishedReport)>);

impl Archive {
    /// Whether the picture of `card` is drawn and nobody has made its report yet.
    fn lacks_report(&self, card: usize) -> bool {
        self.cards.get(card).is_some_and(|card| {
            !card.waits
                && card
                    .frame
                    .as_ref()
                    .is_ok_and(|frame| frame.known_report().is_none())
        })
    }

    /// Goes on with the report of the first of `cards` that has none until it is `late`.
    /// Whether anything is left to do.
    pub fn go_on_with_reports(&mut self, cards: &[usize], late: impl FnMut() -> bool) -> bool {
        let Some(&next) = cards.iter().find(|&&card| self.lacks_report(card)) else {
            self.reports = Reports::default();
            return false;
        };
        let card = &self.cards[next];
        let Ok(frame) = &card.frame else {
            return false;
        };
        let begun = (self.reports.0.take()).filter(|(of, _)| Rc::ptr_eq(of, frame));
        let mut begun = match begun {
            Some(begun) => begun,
            None => match card.projected(&frame.env) {
                Ok(model) => (frame.clone(), UnfinishedReport::new(frame.clone(), model)),
                // The picture was drawn from this model, so it can be read.
                Err(_) => return false,
            },
        };
        if begun.1.go_on(late).is_none() {
            self.reports.0 = Some(begun);
        }
        true
    }
}
