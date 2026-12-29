//! The registrations of each `FinalizationRegistry` of a page. V8 clears the targets in an
//! order that its marking threads decide, and also at moments of its own. So the worker looks
//! for them itself, only at a checkpoint that has just collected, and calls back in a fixed order.
//! JavaScript keeps the live objects, each under the number that is given here.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct Registry {
    /// The token of each registration that is neither removed nor called back. 0 is no token.
    entries: BTreeMap<u32, u32>,
    tokens: BTreeMap<u32, BTreeSet<u32>>,
    gone: BTreeSet<u32>,
}

impl Registry {
    fn remove(&mut self, entry: u32) {
        let Some(token) = self.entries.remove(&entry) else {
            return;
        };
        self.gone.remove(&entry);
        if let Some(entries) = self.tokens.get_mut(&token) {
            entries.remove(&entry);
            if entries.is_empty() {
                self.tokens.remove(&token);
            }
        }
    }
}

#[derive(Default)]
struct Registries {
    last: u32,
    open: BTreeMap<u32, Registry>,
}

impl Registries {
    /// Registries, registrations and tokens share one count, which begins with 1.
    fn number(&mut self) -> u32 {
        self.last += 1;
        self.last
    }
}

thread_local! {
    static REGISTRIES: RefCell<Registries> = RefCell::default();
}

fn with<T: Default>(registry: u32, run: impl FnOnce(&mut Registry) -> T) -> T {
    REGISTRIES.with_borrow_mut(|all| all.open.get_mut(&registry).map(run).unwrap_or_default())
}

/// Whether this turn of a checkpoint calls back. Only the last one always collects.
#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_due(remaining: u32, fixed: bool) -> bool {
    fixed && remaining == 1
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_open() -> u32 {
    REGISTRIES.with_borrow_mut(|all| {
        let registry = all.number();
        all.open.insert(registry, Registry::default());
        registry
    })
}

/// The registry that was made after this one, or the first one for 0. The answer after the last
/// one is 0.
#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_after(registry: u32) -> u32 {
    REGISTRIES.with_borrow(|all| {
        all.open
            .range(registry + 1..)
            .next()
            .map_or(0, |(&id, _)| id)
    })
}

/// A registry that is garbage itself never calls back.
#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_close(registry: u32) {
    REGISTRIES.with_borrow_mut(|all| all.open.remove(&registry));
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_token() -> u32 {
    REGISTRIES.with_borrow_mut(Registries::number)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_register(registry: u32, token: u32) -> u32 {
    let entry = REGISTRIES.with_borrow_mut(Registries::number);
    with(registry, |it| {
        it.entries.insert(entry, token);
        if token != 0 {
            it.tokens.entry(token).or_default().insert(entry);
        }
    });
    entry
}

/// Removes one registration with this token and answers it, or 0 if none is left.
#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_unregister(registry: u32, token: u32) -> u32 {
    with(registry, |it| {
        let found = it.tokens.get(&token).and_then(BTreeSet::first).copied();
        if let Some(entry) = found {
            it.remove(entry);
        }
        found.unwrap_or(0)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_gone(registry: u32, entry: u32) {
    with(registry, |it| {
        if it.entries.contains_key(&entry) {
            it.gone.insert(entry);
        }
    });
}

/// Hands out the newest registration whose target is gone, or 0. An earlier callback can have
/// removed one, which then is not called back.
#[unsafe(no_mangle)]
pub extern "C" fn dui_cleanup_next(registry: u32) -> u32 {
    with(registry, |it| {
        let next = it.gone.last().copied();
        if let Some(entry) = next {
            it.remove(entry);
        }
        next.unwrap_or(0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn called_back(registry: u32) -> Vec<u32> {
        std::iter::from_fn(|| Some(dui_cleanup_next(registry)).filter(|&entry| entry != 0))
            .collect()
    }

    #[test]
    fn only_the_last_turn_of_a_fixed_checkpoint_calls_back() {
        assert!(dui_cleanup_due(1, true));
        assert!(!dui_cleanup_due(2, true));
        assert!(!dui_cleanup_due(1, false));
    }

    #[test]
    fn the_newest_registration_comes_first_however_the_targets_were_found() {
        for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
            let registry = dui_cleanup_open();
            let entries = [0; 3].map(|token| dui_cleanup_register(registry, token));
            let kept = dui_cleanup_register(registry, 0);
            for at in order {
                dui_cleanup_gone(registry, entries[at]);
            }
            assert_eq!(called_back(registry), [entries[2], entries[1], entries[0]]);
            // Each one is called back once.
            dui_cleanup_gone(registry, entries[0]);
            assert_eq!(called_back(registry), [0; 0]);
            dui_cleanup_gone(registry, kept);
            assert_eq!(called_back(registry), [kept]);
            dui_cleanup_close(registry);
        }
    }

    #[test]
    fn a_token_removes_its_registrations_in_one_registry_also_between_callbacks() {
        let [one, other] = [dui_cleanup_open(), dui_cleanup_open()];
        let token = dui_cleanup_token();
        let entries = [token, 0, token].map(|token| dui_cleanup_register(one, token));
        let elsewhere = dui_cleanup_register(other, token);
        for entry in entries {
            dui_cleanup_gone(one, entry);
        }
        assert_eq!(dui_cleanup_next(one), entries[2]);
        assert_eq!(dui_cleanup_unregister(one, token), entries[0]);
        assert_eq!(dui_cleanup_unregister(one, token), 0);
        assert_eq!(called_back(one), [entries[1]]);
        dui_cleanup_gone(other, elsewhere);
        assert_eq!(called_back(other), [elsewhere]);
        dui_cleanup_close(one);
        dui_cleanup_close(other);
    }

    #[test]
    fn registries_are_visited_from_the_oldest_and_a_closed_one_is_left_out() {
        let all = [0; 3].map(|_| dui_cleanup_open());
        dui_cleanup_close(all[1]);
        assert_eq!(dui_cleanup_after(0), all[0]);
        assert_eq!(dui_cleanup_after(all[0]), all[2]);
        assert_eq!(dui_cleanup_after(all[2]), 0);
        assert_eq!(dui_cleanup_register(all[1], 0), all[2] + 1);
        assert_eq!(called_back(all[1]), [0; 0]);
    }
}
