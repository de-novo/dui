//! A new module instance owns the live identities for a single built application.
//! No mutable borrow spans a call into the application or a suspended future.
use js_sys::{Array, Object, WeakMap, WeakSet};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
};

#[derive(Default)]
pub(crate) struct State {
    pub probe: Object,
    pub captures: Array,
    pub declarative: Array,
    pub candidates: Array,
    pub unsupported: Array,
    pub navigations: Array,
    pub invocations: Array,
    pub module_errors: Array,
    pub render_attempts: Array,
    pub identities: WeakMap,
    pub library_types: WeakMap,
    pub lazy_loaders: WeakMap,
    pub lazy_results: WeakMap,
    pub capture_set: WeakSet,
    pub hash_factories: RefCell<Vec<String>>,
    pub path_factories: RefCell<Vec<String>>,
    pub route_component: RefCell<String>,
    pub mode: Cell<&'static str>,
    pub declarative_keys: RefCell<HashSet<String>>,
    pub unsupported_keys: RefCell<HashSet<String>>,
    pub candidate_set: RefCell<HashSet<String>>,
    pub visited: RefCell<HashSet<String>>,
    pub processed: Cell<u32>,
    pub started: Cell<bool>,
}

thread_local! {
    static SESSION: Rc<State> = Rc::new(State::default());
}

pub(crate) fn state() -> Rc<State> {
    SESSION.with(Rc::clone)
}
