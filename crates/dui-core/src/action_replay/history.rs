//! Session history records entry identity and changed components. Paths,
//! query values, fragments and state objects never enter this format.
mod order;

use super::{ActionKind, ReplayStep};
pub(super) use order::MAX_MOVES;
use order::{Change, Order};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoryPosition {
    pub document: u32,
    pub entry: u32,
    pub index: u32,
    pub length: u32,
}

impl HistoryPosition {
    pub(crate) fn initial() -> Self {
        Self {
            document: 1,
            entry: 1,
            index: 0,
            length: 1,
        }
    }
    fn start(self) -> Option<Order> {
        // The execution runtime observes exactly one live document per path.
        if self.document != 1 {
            return None;
        }
        Order::start(self.entry, self.index, self.length)
    }
    pub fn valid(self) -> bool {
        self.start().is_some()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NavigationKind {
    Push,
    Replace,
    Fragment,
    Back,
    Forward,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Navigation {
    pub kind: NavigationKind,
    pub from: HistoryPosition,
    pub to: HistoryPosition,
    pub path_changed: bool,
    pub query_changed: bool,
    pub fragment_changed: bool,
}

pub(super) fn target(kind: ActionKind, id: &str, scoped: bool) -> bool {
    !matches!(kind, ActionKind::Back | ActionKind::Forward) || (!scoped && id == "history")
}

impl Navigation {
    fn accept(&self, order: &mut Order) -> bool {
        let change = match self.kind {
            NavigationKind::Push => Change::Push,
            NavigationKind::Replace => Change::Replace,
            NavigationKind::Fragment => {
                if self.path_changed || self.query_changed || !self.fragment_changed {
                    return false;
                }
                Change::Fragment
            }
            NavigationKind::Back => Change::Back,
            NavigationKind::Forward => Change::Forward,
        };
        self.from.document == self.to.document
            && order.position() == (self.from.entry, self.from.index, self.from.length)
            && order.accept(change, self.to.entry, self.to.index, self.to.length)
    }
}

pub(super) fn validate_sequence(steps: &[ReplayStep]) -> Result<(), &'static str> {
    let mut order = None;
    for step in steps {
        if step.navigation.len() > MAX_MOVES
            || (step.effects.is_none() && !step.navigation.is_empty())
        {
            return Err("invalid navigation count");
        }
        if step.effects.is_some() && matches!(step.kind, ActionKind::Back | ActionKind::Forward) {
            let first = step
                .navigation
                .first()
                .ok_or("unobserved history traversal")?;
            let expected = if step.kind == ActionKind::Back {
                NavigationKind::Back
            } else {
                NavigationKind::Forward
            };
            if first.kind != expected || first.to.index.abs_diff(first.from.index) != 1 {
                return Err("unexpected history destination");
            }
        }
        for event in &step.navigation {
            if order.is_none() {
                order = event.from.start();
            }
            if !order
                .as_mut()
                .is_some_and(|ledger| event.from.document == 1 && event.accept(ledger))
            {
                return Err("invalid session history");
            }
        }
    }
    Ok(())
}
