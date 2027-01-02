//! What the document still needs, and the end of all other objects.
//!
//! JavaScript decides what the page holds, and this file what the document does. Each kind of
//! object says in `names` which others it can hand out. That takes every field apart, so a new
//! field does not compile before someone decides about it.
use super::value::Value;
use super::{Answer, Dom, Object, lists::What};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

/// So many first numbers have their place in one list. A lookup there is one step shorter, and that
/// is where a page starts and most pages end.
const FIRST: usize = 1 << 16;
/// How many later objects share one allocation.
const PAGE: usize = 512;
/// No object has this number. The host says "nothing" with it.
const NOTHING: u32 = u32::MAX;

struct Page {
    places: [Option<Box<Object>>; PAGE],
    left: usize,
}
impl Default for Page {
    fn default() -> Self {
        Self {
            places: [const { None }; PAGE],
            left: 0,
        }
    }
}

/// The objects of a document by their numbers. A number is never used again: observers run in the
/// order of theirs, and an old number finds nothing instead of another object. A page that stays
/// open gives out numbers without end, so the later places are in pages, and one that is empty goes.
#[derive(Default)]
pub(crate) struct Objects {
    first: Vec<Option<Box<Object>>>,
    pages: Vec<Option<Box<Page>>>,
    count: u32,
    /// The first object that something asked for after its end.
    lost: Cell<Option<usize>>,
    /// An object got no number, because all were given out.
    full: bool,
}
impl From<Vec<Object>> for Objects {
    fn from(all: Vec<Object>) -> Self {
        let mut objects = Self::default();
        for object in all {
            objects.push(object);
        }
        objects
    }
}
impl Objects {
    pub fn push(&mut self, object: Object) -> u32 {
        let number = self.count;
        if number == NOTHING {
            self.full = true;
            return NOTHING;
        }
        self.count += 1;
        let object = Some(Box::new(object));
        let Some(at) = (number as usize).checked_sub(FIRST) else {
            self.first.push(object);
            return number;
        };
        if self.pages.len() <= at / PAGE {
            self.pages.resize_with(at / PAGE + 1, || None);
        }
        let page = self.pages[at / PAGE].get_or_insert_default();
        page.places[at % PAGE] = object;
        page.left += 1;
        number
    }
    /// Ends an object, and its page with the last one in it.
    fn remove(&mut self, id: u32) {
        let id = id as usize;
        if let Some(place) = self.first.get_mut(id) {
            *place = None;
            return;
        }
        let at = id.saturating_sub(FIRST);
        let Some(place) = self.pages.get_mut(at / PAGE) else {
            return;
        };
        if let Some(page) = place
            && page.places[at % PAGE].take().is_some()
        {
            page.left -= 1;
            if page.left == 0 {
                *place = None;
            }
        }
    }
    /// How many numbers were given out.
    pub fn len(&self) -> u32 {
        self.count
    }
    /// Every step of the document comes through here, so the usual case stays short.
    #[inline]
    pub fn get(&self, id: usize) -> Option<&Object> {
        match self.first.get(id) {
            Some(Some(object)) => Some(object),
            _ => self.later(id),
        }
    }
    #[inline]
    pub fn get_mut(&mut self, id: usize) -> Option<&mut Object> {
        if id >= self.first.len() {
            return self.later_mut(id);
        }
        let object = self.first[id].as_deref_mut();
        if object.is_none() && self.lost.get().is_none() {
            self.lost.set(Some(id));
        }
        object
    }
    #[inline(never)]
    fn later(&self, id: usize) -> Option<&Object> {
        let object = id.checked_sub(FIRST).and_then(|at| {
            let page = self.pages.get(at / PAGE)?.as_ref()?;
            page.places[at % PAGE].as_deref()
        });
        if object.is_none() && id < self.count as usize && self.lost.get().is_none() {
            self.lost.set(Some(id));
        }
        object
    }
    #[inline(never)]
    fn later_mut(&mut self, id: usize) -> Option<&mut Object> {
        let object = id.checked_sub(FIRST).and_then(|at| {
            let page = self.pages.get_mut(at / PAGE)?.as_mut()?;
            page.places[at % PAGE].as_deref_mut()
        });
        if object.is_none() && id < self.count as usize && self.lost.get().is_none() {
            self.lost.set(Some(id));
        }
        object
    }
    /// Everything that is there, with its number.
    pub fn iter(&self) -> impl Iterator<Item = (u32, &Object)> {
        let later = (FIRST as u32..)
            .step_by(PAGE)
            .zip(&self.pages)
            .flat_map(|(first, page)| {
                let places = page.iter().flat_map(|page| &page.places);
                (first..).zip(places)
            });
        (0..)
            .zip(&self.first)
            .chain(later)
            .filter_map(|(number, object)| Some((number, object.as_deref()?)))
    }
    /// How many pages are in use, for the tests.
    #[cfg(test)]
    pub fn pages(&self) -> usize {
        self.pages.iter().flatten().count()
    }
    /// Leaves only so many numbers, for the tests.
    #[cfg(test)]
    pub fn leave(&mut self, numbers: u32) {
        self.count = NOTHING - numbers;
    }
}
/// An error if something asked for an object after its end, or if an object got no number. The
/// page would go on with a wrong answer.
pub fn check() -> Answer<()> {
    crate::dom(|dom| {
        if dom.objects.full {
            return Err("the Rust DOM has no more numbers for objects".into());
        }
        match dom.objects.lost.get() {
            Some(id) => Err(format!("the Rust DOM freed object {id} too early")),
            None => Ok(()),
        }
    })
}

/// What one object keeps alive.
#[derive(Debug, Default)]
pub struct Names {
    pub objects: Vec<u32>,
    /// Values of the page that the host keeps.
    pub held: Vec<u32>,
}
impl Names {
    pub fn value(&mut self, value: &Value) {
        match value {
            Value::Object(id) => self.objects.push(*id),
            Value::Objects(ids) => self.objects.extend(ids),
            Value::Held(id) => self.held.push(*id),
            Value::Undefined
            | Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::Text(_)
            | Value::Texts(_)
            | Value::Bytes(_) => {}
        }
    }
}

/// See `Dom::part`.
pub fn part(seen: &[u32]) -> Vec<u32> {
    crate::dom(|dom| dom.part(seen))
}
/// See `Dom::end`.
pub fn end(page: &[u32]) -> Vec<u32> {
    crate::dom(|dom| dom.end(page))
}

/// All that can be reached.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Reached {
    pub objects: BTreeSet<u32>,
    pub held: BTreeSet<u32>,
}

impl Object {
    fn names(&self, names: &mut Names) {
        match self {
            Self::Node(node) => node.names(names),
            Self::Attribute(node) => node.names(names),
            Self::Event(event) => event.names(names),
            Self::Observer(observer) => observer.names(names),
            Self::Record(record) => record.names(names),
            Self::List(list) => list.names(names),
            Self::Signal(signal) => signal.names(names),
            Self::Walker(walker) => walker.names(names),
            Self::Rule(rule) => rule.names(names),
            Self::Internals(own) => own.names(names),
            Self::Computed(own) => names.objects.push(own.element),
            Self::Reader(reader) => reader.names(names),
            Self::Range(range) => names.objects.extend(range.nodes()),
            Self::Controller(id)
            | Self::Validity(id)
            | Self::Style(id)
            | Self::Sheet(id)
            | Self::Media(id)
            | Self::Implementation(id) => names.objects.push(*id),
            Self::FormData(entries) => {
                for (_, value) in entries {
                    names.value(value);
                }
            }
            Self::Rect(_)
            | Self::Blob(_)
            | Self::Exception { .. }
            | Self::Storage(_)
            | Self::Plain(_) => {}
        }
    }
}

impl Dom {
    /// What an object keeps alive, also through what the document notes beside it.
    fn kept_by(&self, id: u32) -> Names {
        let mut names = Names::default();
        if let Some(object) = self.object(id) {
            object.names(&mut names);
        }
        for listener in self.listeners.get(&id).into_iter().flatten() {
            listener.names(&mut names);
        }
        // `What::Fixed` is the first of all.
        let lists = self.lists.range((id, What::Fixed)..);
        let own = lists.take_while(|((node, _), _)| *node == id);
        names.objects.extend(own.map(|(_, list)| *list));
        names.objects.extend(self.observers.of(id));
        if let Some(frame) = self.views.get(&id) {
            names
                .objects
                .extend([frame.element, frame.document, frame.window]);
        }
        names.objects.extend(self.implementations.get(&id));
        names.objects.extend(self.popovers.targets.get(&id));
        names
            .objects
            .extend(self.styles.adopted.get(&id).into_iter().flatten());
        if let Some(sheet) = self.styles.constructed.get(&id) {
            names.objects.extend(sheet.state.media);
        }
        // A script can have changed them, so they stay as long as their sheet.
        names
            .objects
            .extend(self.styles.rules.get(&id).into_iter().flatten());
        names
    }
    /// What the document needs without the page.
    fn roots(&self) -> Names {
        let mut names = Names::default();
        let Self {
            objects: _,
            // These hang on their objects.
            listeners: _,
            lists: _,
            views: _,
            implementations: _,
            // An iterator that nobody holds does not have to move any more.
            iterators: _,
            ranges: _,
            parting: _,
            // Facts for an object that is asked again. They go with it.
            styles: _,
            clicked,
            history,
            observers,
            custom,
            focused,
            modal,
            selected,
            event,
            delivery,
            tasks,
            popovers,
            listener: _,
            has_loads: _,
            has_shadows: _,
            // Its trees keep them, and a slot that left one is not shown.
            slots: _,
            address: _,
            cookies: _,
            version: _,
            called: _,
            texts: _,
            // An element in the document, for as long as the document stays the same.
            found: _,
            checked: _,
            focus_style_changed: _,
            name: _,
            width: _,
            height: _,
        } = self;
        names.objects.extend(0..super::FIXED);
        names.objects.extend(clicked);
        names.objects.extend(focused);
        names.objects.extend(modal);
        names.objects.extend(selected.as_ref().map(|own| own.range));
        names.objects.extend(event);
        if let Some(own) = delivery {
            names.objects.extend([own.target, own.event]);
            names.objects.extend(own.outer);
        }
        history.names(&mut names);
        observers.names(&mut names);
        custom.names(&mut names);
        popovers.names(&mut names);
        for task in tasks.iter().flatten() {
            task.names(&mut names);
        }
        names
    }
    /// Follows everything from the roots of the document and from what the page holds.
    pub fn reach(&self, page: &[u32]) -> Reached {
        let mut all = Reached::default();
        let mut next = self.roots();
        next.objects.extend(page);
        while !next.objects.is_empty() || !next.held.is_empty() {
            all.held.extend(next.held.drain(..));
            if let Some(id) = next.objects.pop()
                && all.objects.insert(id)
            {
                let names = self.kept_by(id);
                next.objects.extend(names.objects);
                next.held.extend(names.held);
            }
        }
        all
    }
    /// What only the page can still need: for each such object its number, how many others of
    /// them it keeps, their numbers, and the same for the values of the page that it keeps. An
    /// object that leads neither to one that the page has `seen` nor to a value of the page is
    /// not in it, because V8 has nothing to learn from it.
    ///
    /// Never call it from inside a call of the page: Rust would still use what it frees. A record
    /// that waits for its observer does not matter, because it is a root.
    pub fn part(&mut self, seen: &[u32]) -> Vec<u32> {
        self.parting = Some(self.objects.len());
        let needed = self.reach(&[]);
        let mut kept = BTreeMap::new();
        let mut keepers: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut next = Vec::new();
        for (id, _) in self.objects.iter() {
            if needed.objects.contains(&id) {
                continue;
            }
            let mut names = self.kept_by(id);
            names.objects.retain(|id| !needed.objects.contains(id));
            names.held.retain(|id| !needed.held.contains(id));
            for other in &names.objects {
                keepers.entry(*other).or_default().push(id);
            }
            if !names.held.is_empty() {
                next.push(id);
            }
            if !names.objects.is_empty() || !names.held.is_empty() {
                kept.insert(id, names);
            }
        }
        next.extend(seen.iter().filter(|id| !needed.objects.contains(id)));
        let mut told = BTreeSet::new();
        while let Some(id) = next.pop() {
            if told.insert(id) {
                next.extend(keepers.get(&id).into_iter().flatten());
            }
        }
        let mut all = Vec::new();
        for id in &told {
            let Names { mut objects, held } = kept.remove(id).unwrap_or_default();
            objects.retain(|id| told.contains(id));
            all.push(*id);
            for list in [objects, held] {
                all.push(list.len() as u32);
                all.extend(list);
            }
        }
        all
    }
    /// Ends what the document does not need and the page does not hold. Objects that are newer
    /// than `part` stay. Answers how many ended, their numbers and which values of the page are
    /// still needed.
    pub fn end(&mut self, page: &[u32]) -> Vec<u32> {
        let Some(count) = self.parting.take() else {
            return Vec::new();
        };
        let new = (count..self.objects.len()).chain(page.iter().copied());
        let reached = self.reach(&new.collect::<Vec<_>>());
        let ended = self.free(&reached);
        let mut all = vec![ended.len() as u32];
        all.extend(ended);
        all.extend(reached.held);
        all
    }
    /// Ends every object that is not reached.
    fn free(&mut self, reached: &Reached) -> Vec<u32> {
        let lost = |id: &u32| !reached.objects.contains(id);
        let ids: Vec<_> = self
            .objects
            .iter()
            .map(|(id, _)| id)
            .filter(|id| lost(id))
            .collect();
        for id in &ids {
            self.objects.remove(*id);
            self.listeners.remove(id);
            self.implementations.remove(id);
            self.popovers.targets.remove(id);
            self.observers.forget(*id);
            self.slots.remove(id);
        }
        self.styles.forget(lost);
        self.lists
            .retain(|(node, _), list| !lost(node) && !lost(list));
        self.iterators.retain(|id| !lost(id));
        self.ranges.retain(|id| !lost(id));
        ids
    }
}
