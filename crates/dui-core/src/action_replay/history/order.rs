//! Check the history entries of one live document. IDs identify the host's
//! actual session entries in observation order. They carry no URL or state.
//! The worker and the model reader use the same bounded ordering rule.

pub const MAX_ENTRIES: u32 = 256;
pub const MAX_MOVES: usize = 16;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Change {
    Push,
    Replace,
    Fragment,
    Back,
    Forward,
}

#[derive(Debug)]
pub struct Order {
    // Earlier entries may have been created while the client booted. A
    // previously unseen slot is bound when an actual traversal reaches it.
    entries: Vec<u32>,
    index: usize,
    highest: u32,
}

impl Order {
    pub fn start(entry: u32, index: u32, length: u32) -> Option<Self> {
        if length > MAX_ENTRIES
            || index >= length
            || !(1..=MAX_ENTRIES).contains(&entry)
            || (index == 0) != (entry == 1)
            || entry <= index
        {
            return None;
        }
        let mut entries = vec![0; length as usize];
        entries[0] = 1;
        entries[index as usize] = entry;
        Some(Self {
            entries,
            index: index as usize,
            highest: entry,
        })
    }

    pub fn position(&self) -> (u32, u32, u32) {
        (
            self.entries[self.index],
            self.index as u32,
            self.entries.len() as u32,
        )
    }

    pub fn locate(&self, entry: u32) -> Option<u32> {
        self.entries
            .iter()
            .position(|&known| known == entry)
            .map(|slot| slot as u32)
    }

    /// Accept a transition only if it agrees with the observed entry, cursor
    /// and length. An appended entry discards any forward entries.
    pub fn accept(&mut self, change: Change, entry: u32, index: u32, length: u32) -> bool {
        if !(1..=MAX_ENTRIES).contains(&entry) || index >= length || length > MAX_ENTRIES {
            return false;
        }
        let slot = index as usize;
        match change {
            Change::Replace => self.position() == (entry, index, length),
            Change::Push | Change::Fragment => {
                if entry <= self.highest || slot != self.index + 1 || length != index + 1 {
                    return false;
                }
                self.entries.truncate(slot);
                self.entries.push(entry);
                self.highest = entry;
                self.index = slot;
                true
            }
            Change::Back | Change::Forward => {
                if self.entries.len() != length as usize
                    || slot == self.index
                    || (slot < self.index) != (change == Change::Back)
                    || entry <= index
                    || self.locate(entry).is_some_and(|known| known != index)
                    || (self.entries[slot] != 0 && self.entries[slot] != entry)
                    || self.entries.iter().enumerate().any(|(at, known)| {
                        *known != 0
                            && (at < slot && *known >= entry || at > slot && *known <= entry)
                    })
                {
                    return false;
                }
                self.entries[slot] = entry;
                self.index = slot;
                self.highest = self.highest.max(entry);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fork_discards_forward_entries_and_never_recycles_a_slot_id() {
        let mut history = Order::start(1, 0, 1).expect("initial");
        assert!(history.accept(Change::Push, 2, 1, 2));
        assert!(history.accept(Change::Replace, 2, 1, 2));
        assert!(history.accept(Change::Fragment, 3, 2, 3));
        assert!(history.accept(Change::Back, 2, 1, 3));
        assert!(!history.accept(Change::Push, 3, 2, 3));
        assert!(history.accept(Change::Push, 4, 2, 3));
        assert!(history.accept(Change::Back, 1, 0, 3));
        assert!(!history.accept(Change::Forward, 3, 2, 3));
        assert!(history.accept(Change::Forward, 4, 2, 3));
        assert_eq!(history.position(), (4, 2, 3));
    }

    #[test]
    fn reject_impossible_positions_and_inconsistent_bootstrap_history() {
        assert!(Order::start(0, 0, 1).is_none());
        assert!(Order::start(1, 0, MAX_ENTRIES + 1).is_none());
        assert!(Order::start(1, 1, 2).is_none());
        let mut history = Order::start(5, 2, 3).expect("preexisting entries");
        assert!(!history.accept(Change::Forward, 3, 1, 3));
        assert!(!history.accept(Change::Back, 1, 1, 3));
        assert!(history.accept(Change::Back, 4, 1, 3));
        assert!(!history.accept(Change::Replace, 2, 1, 3));
        assert!(!history.accept(Change::Forward, 5, 2, 4));
        assert_eq!(history.position(), (4, 1, 3));
    }
}
