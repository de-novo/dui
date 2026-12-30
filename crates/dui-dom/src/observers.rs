//! Mutation observers (DOM standard, section 4.3). The worker's own rules match the registrations.
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, free::Names, host, illegal};
use std::collections::{BTreeMap, BTreeSet};

// The rest of the worker's file is its protocol with a DOM in JavaScript.
#[path = "../../../adapters/browserless-execute/rules/observers/registrations.rs"]
mod registrations;
use registrations::{Options, Registrations};

type Id = u32;
const ATTRIBUTES: u32 = 1;
const CHILD_LIST: u32 = 2;
const CHARACTER_DATA: u32 = 4;
const SUBTREE: u32 = 8;
const ATTRIBUTE_FILTER: u32 = 16;
const ATTRIBUTE_OLD: u32 = 32;
const CHARACTER_OLD: u32 = 64;
const NAMESPACED: u32 = 128;
const FLAGS: [(&str, u32); 6] = [
    ("attributeOldValue", ATTRIBUTE_OLD),
    ("attributes", ATTRIBUTES),
    ("characterData", CHARACTER_DATA),
    ("characterDataOldValue", CHARACTER_OLD),
    ("childList", CHILD_LIST),
    ("subtree", SUBTREE),
];

/// What one mutation asks of an observer. The strongest request wins.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Effect {
    #[default]
    Cleanup,
    Record,
    IncludeOld,
}

pub struct Observer {
    callback: u32,
    records: Vec<u32>,
    /// It belongs to the worker. The page cannot see when it hears of a mutation.
    is_own: bool,
}
#[derive(Default)]
pub struct Record {
    kind: &'static str,
    target: Id,
    added: Vec<Id>,
    removed: Vec<Id>,
    previous: Option<Id>,
    next: Option<Id>,
    name: Option<String>,
    namespace: Option<String>,
    old: Option<String>,
    lists: Option<[u32; 2]>,
}
impl Observer {
    pub fn names(&self, names: &mut Names) {
        let Self {
            callback,
            records,
            is_own: _,
        } = self;
        names.held.push(*callback);
        names.objects.extend(records);
    }
}
impl Record {
    pub fn names(&self, names: &mut Names) {
        let Self {
            target,
            added,
            removed,
            previous,
            next,
            lists,
            kind: _,
            name: _,
            namespace: _,
            old: _,
        } = self;
        names.objects.push(*target);
        names.objects.extend(added.iter().chain(removed));
        names.objects.extend(previous.iter().chain(next));
        names.objects.extend(lists.iter().flatten());
    }
}
/// One mutation, before anyone observes it.
pub struct Change(Record);
impl Change {
    pub fn tree(
        target: Id,
        added: Vec<Id>,
        removed: Vec<Id>,
        previous: Option<Id>,
        next: Option<Id>,
    ) -> Self {
        Self(Record {
            kind: "childList",
            target,
            added,
            removed,
            previous,
            next,
            ..Record::default()
        })
    }
    pub fn data(target: Id, old: String) -> Self {
        Self(Record {
            kind: "characterData",
            target,
            old: Some(old),
            ..Record::default()
        })
    }
    pub fn attribute(
        target: Id,
        name: String,
        namespace: Option<String>,
        old: Option<String>,
    ) -> Self {
        Self(Record {
            kind: "attributes",
            target,
            name: Some(name),
            namespace,
            old,
            ..Record::default()
        })
    }
}

#[derive(Default)]
pub struct Agent {
    registrations: Registrations,
    /// The observers of the page that wait, and those of the worker.
    pending: [BTreeSet<Id>; 2],
    /// Without an observer no mutation needs a record.
    active: BTreeSet<Id>,
    /// The nodes that a page asked an observer to watch, each with the observer.
    targets: BTreeSet<(Id, Id)>,
    silent: bool,
}
impl Agent {
    /// Those that have something to hear.
    pub fn names(&self, names: &mut Names) {
        names.objects.extend(self.pending.iter().flatten());
    }
    /// The observers of a node. It keeps them, and they do not keep it.
    pub fn of(&self, node: Id) -> impl Iterator<Item = Id> {
        let own = self.targets.range((node, 0)..=(node, Id::MAX));
        own.map(|(_, observer)| *observer)
    }
    pub fn forget(&mut self, id: Id) {
        self.registrations.forget(id);
        self.registrations.disconnect(id);
        self.active.remove(&id);
        self.targets
            .retain(|(node, observer)| *node != id && *observer != id);
    }
}

impl Dom {
    /// Runs several mutations that observers see as one.
    pub fn silent(&mut self, run: impl FnOnce(&mut Self) -> Answer<Change>) -> Answer<()> {
        let before = std::mem::replace(&mut self.observers.silent, true);
        let change = run(self);
        self.observers.silent = before;
        self.record(change?)
    }
    pub fn record(&mut self, change: Change) -> Answer<()> {
        let Change(record) = change;
        self.focus_changed(record.target, &record.added, &record.removed);
        if self.observers.silent || self.observers.active.is_empty() {
            return Ok(());
        }
        // DOM standard, "replace all": no record for a node that was and stays empty.
        if record.kind == "childList" && record.added.is_empty() && record.removed.is_empty() {
            return Ok(());
        }
        let ancestors: Vec<_> = self.ancestors(record.target).collect();
        let kind = match record.kind {
            "attributes" if record.namespace.is_some() => NAMESPACED,
            "attributes" => ATTRIBUTES,
            "characterData" => CHARACTER_DATA,
            _ => CHILD_LIST,
        };
        let name: Vec<_> = record.name.iter().flat_map(|n| n.encode_utf16()).collect();
        let mut recipients = BTreeMap::new();
        self.observers.registrations.collect(
            record.target,
            &ancestors,
            kind,
            &name,
            &record.removed,
            &mut recipients,
        );
        if recipients.is_empty() {
            return Ok(());
        }
        // The observers of the worker share a record. No page can see that.
        let mut shared = [None; 2];
        for (&observer, effect) in &recipients {
            let is_own = self.observer(observer)?.is_own;
            let pending = &mut self.observers.pending[usize::from(is_own)];
            if pending.is_empty() {
                host()?.microtask(is_own);
            }
            pending.insert(observer);
            if *effect == Effect::Cleanup {
                continue;
            }
            let has_old = *effect == Effect::IncludeOld;
            let known = shared[usize::from(has_old)].filter(|_| is_own);
            let record = known.unwrap_or_else(|| {
                self.add(Object::Record(Record {
                    kind: record.kind,
                    target: record.target,
                    added: record.added.clone(),
                    removed: record.removed.clone(),
                    previous: record.previous,
                    next: record.next,
                    name: record.name.clone(),
                    namespace: record.namespace.clone(),
                    old: record.old.clone().filter(|_| has_old),
                    lists: None,
                }))
            });
            if is_own {
                shared[usize::from(has_old)] = Some(record);
            }
            self.observer(observer)?.records.push(record);
        }
        Ok(())
    }
    fn observer(&mut self, id: Id) -> Answer<&mut Observer> {
        match self.objects.get_mut(id as usize) {
            Some(Object::Observer(observer)) => Ok(observer),
            _ => illegal(),
        }
    }
}

/// Delivers what was recorded, to the observers in the order of their creation.
pub fn notify(own: bool) -> Answer<()> {
    let mut waiting = dom(|dom| std::mem::take(&mut dom.observers.pending[usize::from(own)]));
    while let Some(id) = waiting.pop_first() {
        let (records, callback) = dom(|dom| {
            dom.observers.registrations.clear_transients(id, None);
            let observer = dom.observer(id)?;
            Ok::<_, String>((std::mem::take(&mut observer.records), observer.callback))
        })?;
        if records.is_empty() {
            continue;
        }
        let this = Value::Object(id);
        let arguments = [Value::Objects(records), this.clone()];
        if host()?.call(callback, this, &arguments).is_err() {
            host()?.report();
        }
    }
    Ok(())
}

fn observe(this: Id, arguments: &[Value]) -> Answer {
    let target = arguments[0].object().unwrap_or_default();
    dom(|dom| dom.node(target).map(drop))?;
    let mut options = Options::default();
    let (mut present, mut flags) = (0, 0);
    if let Value::Held(given) = arguments[1] {
        if let Value::Texts(names) = host()?.property(given, "attributeFilter", 'L')? {
            options.filter = names.iter().map(|n| n.encode_utf16().collect()).collect();
            present |= ATTRIBUTE_FILTER;
        }
        for (name, flag) in FLAGS {
            let value = host()?.property(given, name, 'B')?;
            if value != Value::Undefined {
                present |= flag;
            }
            if value.is_true() {
                flags |= flag;
            }
        }
    }
    if !options.configure(present, flags | (present & ATTRIBUTE_FILTER)) {
        return Err("TypeError: The options of the observer say nothing to observe.".into());
    }
    dom(|dom| {
        dom.observers.registrations.observe(this, target, options);
        dom.observers.active.insert(this);
        dom.observers.targets.insert((target, this));
    });
    Ok(Value::Undefined)
}
fn disconnect(this: Id, _: &[Value]) -> Answer {
    dom(|dom| {
        dom.observers.registrations.disconnect(this);
        dom.observers.active.remove(&this);
        dom.observers.targets.retain(|(_, own)| *own != this);
        dom.observer(this)?.records.clear();
        Ok(Value::Undefined)
    })
}
fn take(this: Id, _: &[Value]) -> Answer {
    dom(|dom| {
        Ok(Value::Objects(std::mem::take(
            &mut dom.observer(this)?.records,
        )))
    })
}
fn new(_: Id, arguments: &[Value]) -> Answer {
    let Value::Held(callback) = arguments[0] else {
        return illegal();
    };
    let records = Vec::new();
    Ok(Value::Object(dom(|dom| {
        dom.add(Object::Observer(Observer {
            callback,
            records,
            is_own: false,
        }))
    })))
}
/// Makes an observer one of the worker.
pub fn own(this: Id) -> Answer {
    dom(|dom| {
        dom.observer(this)?.is_own = true;
        Ok(Value::Undefined)
    })
}
fn read(this: Id, read: fn(&Record) -> Value) -> Answer {
    dom(|dom| match dom.object(this) {
        Some(Object::Record(record)) => Ok(read(record)),
        _ => illegal(),
    })
}
/// The page gets the same list each time.
fn nodes(this: Id, at: usize) -> Answer {
    dom(|dom| {
        let Some(Object::Record(record)) = dom.objects.get(this as usize) else {
            return illegal();
        };
        if let Some(lists) = record.lists {
            return Ok(Value::Object(lists[at]));
        }
        let (added, removed) = (record.added.clone(), record.removed.clone());
        let lists = [dom.nodes(added), dom.nodes(removed)];
        if let Some(Object::Record(record)) = dom.objects.get_mut(this as usize) {
            record.lists = Some(lists);
        }
        Ok(Value::Object(lists[at]))
    })
}

#[rustfmt::skip]
pub const MEMBERS: &[Member] = &[
    Member("MutationObserver", "", "f", New, new),
    Member("MutationObserver", "observe", "oD", Call, observe),
    Member("MutationObserver", "disconnect", "", Call, disconnect),
    Member("MutationObserver", "takeRecords", "", Call, take),
    Member("MutationRecord", "type", "", Get, |this, _| read(this, |r| r.kind.into())),
    Member("MutationRecord", "target", "", Get, |this, _| read(this, |r| Value::Object(r.target))),
    Member("MutationRecord", "addedNodes", "", Get, |this, _| nodes(this, 0)),
    Member("MutationRecord", "removedNodes", "", Get, |this, _| nodes(this, 1)),
    Member("MutationRecord", "previousSibling", "", Get, |this, _| read(this, |r| r.previous.into())),
    Member("MutationRecord", "nextSibling", "", Get, |this, _| read(this, |r| r.next.into())),
    Member("MutationRecord", "attributeName", "", Get, |this, _| read(this, |r| r.name.clone().into())),
    Member("MutationRecord", "attributeNamespace", "", Get, |this, _| read(this, |r| r.namespace.clone().into())),
    Member("MutationRecord", "oldValue", "", Get, |this, _| read(this, |r| r.old.clone().into())),
];
