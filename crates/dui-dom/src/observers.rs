//! Mutation observers (DOM standard, section 4.3). The worker's own rules match the registrations.
use super::members::{Kind::*, Member};
use super::value::{Answer, Value};
use super::{Dom, Object, dom, events, free::Names, host, illegal};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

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
    /// What it heard, if it belongs to the worker. No page can hold these records, so they are no
    /// objects. The page cannot see either when such an observer hears of a mutation.
    own: Option<Vec<Rc<Record>>>,
}
#[derive(Clone, Default)]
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
            own,
        } = self;
        names.held.push(*callback);
        names.objects.extend(records);
        for record in own.iter().flatten() {
            record.names(names);
        }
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
    /// The slots whose nodes changed. They hear of it after the observers of the page.
    slots: Vec<Id>,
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
        names.objects.extend(&self.slots);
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
    /// Asks for `notify`, unless that comes already.
    fn wake(&self, own: bool) -> Answer<()> {
        let agent = &self.observers;
        if agent.pending[usize::from(own)].is_empty() && (own || agent.slots.is_empty()) {
            host()?.microtask(own);
        }
        Ok(())
    }
    /// Notes that a slot shows other nodes (DOM standard, "signal a slot change").
    pub fn signal_slot(&mut self, slot: Id) -> Answer<()> {
        if !self.observers.slots.contains(&slot) {
            self.wake(false)?;
            self.observers.slots.push(slot);
        }
        Ok(())
    }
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
        // The observers of the worker share a record.
        let mut shared: [Option<Rc<Record>>; 2] = [None, None];
        for (&id, effect) in &recipients {
            let is_own = self.observer(id)?.own.is_some();
            self.wake(is_own)?;
            self.observers.pending[usize::from(is_own)].insert(id);
            if *effect == Effect::Cleanup {
                continue;
            }
            let has_old = *effect == Effect::IncludeOld;
            let heard = shared[usize::from(has_old)].get_or_insert_with(|| {
                Rc::new(Record {
                    old: record.old.clone().filter(|_| has_old),
                    ..record.clone()
                })
            });
            let heard = Rc::clone(heard);
            if let Some(own) = &mut self.observer(id)?.own {
                own.push(heard);
            } else {
                let record = self.add(Object::Record(Record::clone(&heard)));
                self.observer(id)?.records.push(record);
            }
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

/// Delivers what was recorded, to the observers in the order of their creation, and then
/// `slotchange` to the slots.
pub fn notify(own: bool) -> Answer<()> {
    let (mut waiting, slots) = dom(|dom| {
        let agent = &mut dom.observers;
        let slots = if own {
            Vec::new()
        } else {
            std::mem::take(&mut agent.slots)
        };
        (std::mem::take(&mut agent.pending[usize::from(own)]), slots)
    });
    while let Some(id) = waiting.pop_first() {
        let (records, callback, hears) = dom(|dom| {
            dom.observers.registrations.clear_transients(id, None);
            let observer = dom.observer(id)?;
            let hears = observer.own.as_ref().is_some_and(|own| !own.is_empty());
            let records = std::mem::take(&mut observer.records);
            Ok::<_, String>((records, observer.callback, hears))
        })?;
        if records.is_empty() && !hears {
            continue;
        }
        let this = Value::Object(id);
        let arguments = [Value::Objects(records), this.clone()];
        // The worker asks `heard` for what its observer heard.
        let arguments = if hears { &[] } else { &arguments[..] };
        if host()?.call(callback, this, arguments).is_err() {
            host()?.report();
        }
    }
    for slot in slots {
        events::fire(slot, "Event", "slotchange", true, false, &[])?;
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
        let observer = dom.observer(this)?;
        observer.records.clear();
        observer.own.iter_mut().for_each(Vec::clear);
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
            own: None,
        }))
    })))
}
/// Makes an observer one of the worker.
pub fn own(this: Id) -> Answer {
    dom(|dom| {
        dom.observer(this)?.own = Some(Vec::new());
        Ok(Value::Undefined)
    })
}
/// Takes all that an observer of the worker heard, and gives each record as its kind, its target,
/// the nodes that came and went, the name and the namespace of the attribute and the old text.
pub fn heard(this: Id) -> Answer<Vec<[Value; 7]>> {
    let own = dom(|dom| Ok::<_, String>(dom.observer(this)?.own.as_mut().map(std::mem::take)))?;
    let values = |record: Rc<Record>| {
        [
            record.kind.into(),
            Value::Object(record.target),
            Value::Objects(record.added.clone()),
            Value::Objects(record.removed.clone()),
            record.name.clone().into(),
            record.namespace.clone().into(),
            record.old.clone().into(),
        ]
    };
    Ok(own.into_iter().flatten().map(values).collect())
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
