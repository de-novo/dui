//! Equal values of all cards, kept once. The screens of an application have most of their
//! styles in common. A value is found by a number that equal ones share and then compared
//! itself; it goes with the last card that holds it.

use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

/// How many numbers are known before the ones without a value are looked for.
const FEW: usize = 4_096;

pub(super) struct Alike<T> {
    known: HashMap<u64, Vec<Weak<T>>>,
    /// The size of `known` at which it is cleared of values that no card holds.
    full: usize,
}

impl<T> Default for Alike<T> {
    fn default() -> Self {
        Self {
            known: HashMap::new(),
            full: FEW,
        }
    }
}

impl<T: PartialEq> Alike<T> {
    /// The copy of `value` that some card holds.
    pub(super) fn get(&self, key: u64, value: &T) -> Option<Arc<T>> {
        let mut held = self.known.get(&key)?.iter().filter_map(Weak::upgrade);
        held.find(|known| **known == *value)
    }

    /// The one copy of `value`, whose number is `key`.
    pub(super) fn share(&mut self, key: u64, value: T) -> Arc<T> {
        if self.known.len() >= self.full {
            self.clear_out();
        }
        let alike = self.known.entry(key).or_default();
        alike.retain(|known| known.strong_count() > 0);
        let mut held = alike.iter().filter_map(Weak::upgrade);
        if let Some(known) = held.find(|known| **known == value) {
            return known;
        }
        let value = Arc::new(value);
        alike.push(Arc::downgrade(&value));
        value
    }

    fn clear_out(&mut self) {
        self.known.retain(|_, alike| {
            alike.retain(|known| known.strong_count() > 0);
            !alike.is_empty()
        });
        self.full = (2 * self.known.len()).max(FEW);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_values_are_one_and_others_with_their_number_are_not() {
        let mut alike = Alike::default();
        let (a, b, c) = (
            alike.share(1, "a"),
            alike.share(1, "b"),
            alike.share(1, "a"),
        );
        assert!(Arc::ptr_eq(&a, &c));
        assert_eq!((*a, *b), ("a", "b"));
        assert!(
            alike
                .get(1, &"b")
                .is_some_and(|known| Arc::ptr_eq(&known, &b))
        );
        assert!(alike.get(1, &"c").is_none() && alike.get(2, &"a").is_none());
    }

    #[test]
    fn what_no_card_holds_is_forgotten() {
        let mut alike = Alike::default();
        let held = alike.share(0, 0);
        for number in 1..=FEW {
            drop(alike.share(number as u64, number));
        }
        assert_eq!(alike.known.len(), 2, "the held value and the last one");
        assert!(Arc::ptr_eq(&held, &alike.share(0, 0)));
    }

    #[test]
    fn a_changed_copy_leaves_the_shared_value_alone() {
        let mut alike = Alike::default();
        let mut changed = alike.share(0, 1);
        *Arc::make_mut(&mut changed) = 2;
        assert_eq!((*changed, *alike.share(0, 1)), (2, 1));
    }
}
