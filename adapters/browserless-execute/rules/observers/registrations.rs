//! DOM §4.3.1 and §4.3.2. Keys denote live hosts, never JS pointers.
//! https://dom.spec.whatwg.org/#queue-a-mutation-record

use super::{
    ATTRIBUTE_FILTER, ATTRIBUTE_OLD, ATTRIBUTES, CHARACTER_DATA, CHARACTER_OLD, CHILD_LIST, Effect,
    Id, NAMESPACED, SUBTREE,
};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Options {
    flags: u32,
    // Keep DOMStrings losslessly, including lone surrogates. An absent
    // filter and a present, empty filter are different observations.
    pub filter: BTreeSet<Vec<u16>>,
}

impl Options {
    pub fn configure(&mut self, present: u32, mut flags: u32) -> bool {
        if present & ATTRIBUTES == 0 && present & (ATTRIBUTE_OLD | ATTRIBUTE_FILTER) != 0 {
            flags |= ATTRIBUTES;
        }
        if present & CHARACTER_DATA == 0 && present & CHARACTER_OLD != 0 {
            flags |= CHARACTER_DATA;
        }
        self.flags = flags;
        flags & (ATTRIBUTES | CHARACTER_DATA | CHILD_LIST) != 0
            && (flags & ATTRIBUTES != 0 || flags & (ATTRIBUTE_OLD | ATTRIBUTE_FILTER) == 0)
            && (flags & CHARACTER_DATA != 0 || flags & CHARACTER_OLD == 0)
    }

    fn subtree(&self) -> bool {
        self.flags & SUBTREE != 0
    }

    // A match with no old-value request still reserves a notification.
    fn interested(&self, kind: u32, name: &[u16], direct: bool) -> Option<Effect> {
        if !direct && !self.subtree() {
            return None;
        }
        let old = match kind {
            ATTRIBUTES | NAMESPACED if self.flags & ATTRIBUTES != 0 => {
                if self.flags & ATTRIBUTE_FILTER != 0
                    && (kind == NAMESPACED || !self.filter.contains(name))
                {
                    return None;
                }
                self.flags & ATTRIBUTE_OLD != 0
            }
            CHARACTER_DATA if self.flags & CHARACTER_DATA != 0 => self.flags & CHARACTER_OLD != 0,
            CHILD_LIST if self.flags & CHILD_LIST != 0 => false,
            _ => return None,
        };
        Some(if old {
            Effect::IncludeOld
        } else {
            Effect::Record
        })
    }
}

struct Watch {
    observer: Id,
    // A direct registration is distinct from any transients on the same
    // node. Transients keep their original source through nested removals.
    source: Option<Id>,
    options: Rc<Options>,
}

#[derive(Default)]
pub(super) struct Registrations {
    nodes: BTreeMap<Id, Vec<Watch>>,
    direct: BTreeMap<Id, BTreeSet<Id>>,
    transient: BTreeMap<Id, BTreeSet<Id>>,
}

impl Registrations {
    pub fn observe(&mut self, observer: Id, node: Id, options: Options) {
        if !self.direct.entry(observer).or_default().insert(node) {
            self.clear_transients(observer, Some(node));
            if let Some(list) = self.nodes.get_mut(&node) {
                list.retain(|watch| watch.observer != observer || watch.source.is_some());
            }
        }
        self.nodes.entry(node).or_default().push(Watch {
            observer,
            source: None,
            options: Rc::new(options),
        });
    }

    // A collected target no longer owns registrations. Already queued
    // observers and the options of surviving transients remain valid.
    pub fn forget(&mut self, node: Id) {
        if let Some(list) = self.nodes.remove(&node) {
            for watch in list {
                let index = if watch.source.is_some() {
                    &mut self.transient
                } else {
                    &mut self.direct
                };
                if let Some(roots) = index.get_mut(&watch.observer) {
                    roots.remove(&node);
                    if roots.is_empty() {
                        index.remove(&watch.observer);
                    }
                }
            }
        }
    }

    pub fn clear_transients(&mut self, observer: Id, source: Option<Id>) {
        let Some(mut roots) = self.transient.remove(&observer) else {
            return;
        };
        roots.retain(|node| {
            let Some(watches) = self.nodes.get_mut(node) else {
                return false;
            };
            let mut remaining = false;
            watches.retain(|watch| {
                if watch.observer != observer || watch.source.is_none() {
                    return true;
                }
                if source.is_some() && source != watch.source {
                    remaining = true;
                    return true;
                }
                false
            });
            if watches.is_empty() {
                self.nodes.remove(node);
            }
            remaining
        });
        if !roots.is_empty() {
            self.transient.insert(observer, roots);
        }
    }

    pub fn disconnect(&mut self, observer: Id) -> BTreeSet<Id> {
        self.clear_transients(observer, None);
        let roots = self.direct.remove(&observer).unwrap_or_default();
        for node in &roots {
            if let Some(watches) = self.nodes.get_mut(node) {
                watches.retain(|watch| watch.observer != observer);
                if watches.is_empty() {
                    self.nodes.remove(node);
                }
            }
        }
        roots
    }

    pub fn collect(
        &mut self,
        target: Id,
        ancestors: &[Id],
        kind: u32,
        name: &[u16],
        removed: &[Id],
        recipients: &mut BTreeMap<Id, Effect>,
    ) {
        let mut inherited = BTreeMap::new();
        for &node in ancestors {
            let Some(list) = self.nodes.get(&node) else {
                continue;
            };
            for watch in list {
                if let Some(effect) = watch.options.interested(kind, name, target == node) {
                    let entry = recipients.entry(watch.observer).or_default();
                    *entry = (*entry).max(effect);
                }
                if !removed.is_empty() && watch.options.subtree() {
                    let source = watch.source.unwrap_or(node);
                    inherited
                        .entry((watch.observer, source))
                        .or_insert_with(|| Rc::clone(&watch.options));
                }
            }
        }
        for (&(observer, source), options) in &inherited {
            for &child in removed {
                let list = self.nodes.entry(child).or_default();
                if list
                    .iter()
                    .any(|w| w.observer == observer && w.source == Some(source))
                {
                    continue;
                }
                list.push(Watch {
                    observer,
                    source: Some(source),
                    options: Rc::clone(options),
                });
                self.transient.entry(observer).or_default().insert(child);
                // Even a subtree observer with childList false needs cleanup.
                recipients.entry(observer).or_default();
            }
        }
    }
}
