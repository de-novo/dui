//! Runtime values, scopes and the content that is passed through them.

use crate::options::Viewport;
use dui_core::source_model as sm;
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub(crate) enum RuntimeValue {
    Unknown,
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<RuntimeValue>),
    /// Arrays and maps created inside a bounded local program. The shared cell is
    /// intentional: it is exactly JavaScript's local object identity, while remaining
    /// confined to one deterministic expansion evaluation.
    LocalArray(Rc<RefCell<Vec<RuntimeValue>>>),
    LocalMap(Rc<RefCell<Vec<(RuntimeValue, RuntimeValue)>>>),
    Object(Rc<RuntimeObject>),
    NodeContent(Rc<NodeContent>),
    FunctionContent(Rc<FunctionContent>),
    PureFunction(Rc<PureFunction>),
}

impl RuntimeValue {
    pub(crate) fn local_array(items: Vec<RuntimeValue>) -> Self {
        Self::LocalArray(Rc::new(RefCell::new(items)))
    }

    /// An object that may have more keys than the known ones.
    pub(crate) fn open_object(fields: BTreeMap<String, RuntimeValue>) -> Self {
        Self::Object(Rc::new(RuntimeObject {
            fields,
            closed: false,
            excluded_keys: BTreeSet::new(),
        }))
    }

    /// An object whose own keys are all known.
    pub(crate) fn closed_object(fields: BTreeMap<String, RuntimeValue>) -> Self {
        Self::Object(Rc::new(RuntimeObject {
            fields,
            closed: true,
            excluded_keys: BTreeSet::new(),
        }))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct RuntimeObject {
    pub(crate) fields: BTreeMap<String, RuntimeValue>,
    pub(crate) closed: bool,
    /// Own keys proven absent even when the object is open. Object-rest destructuring
    /// produces these negative facts; ordinary objects start with an empty set.
    pub(crate) excluded_keys: BTreeSet<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct RouteOutlet {
    pub(crate) chain: Vec<String>,
    pub(crate) viewport: Option<Viewport>,
    pub(crate) target_location: sm::Location,
    pub(crate) consumed: Rc<Cell<bool>>,
    pub(crate) skipped_by_branch: Rc<Cell<bool>>,
}

#[derive(Clone, Debug)]
pub(crate) struct NodeContent {
    pub(crate) nodes: Vec<sm::Node>,
    pub(crate) scope: Scope,
    pub(crate) declaration_stack: Vec<String>,
    pub(crate) route_outlet: Option<Rc<RouteOutlet>>,
}

#[derive(Clone, Debug)]
pub(crate) struct FunctionContent {
    pub(crate) parameters: Vec<sm::BindingPattern>,
    pub(crate) nodes: Vec<sm::Node>,
    pub(crate) scope: Scope,
}

#[derive(Clone, Debug)]
pub(crate) struct PureFunction {
    pub(crate) parameters: Vec<sm::BindingPattern>,
    pub(crate) body: sm::Expr,
    pub(crate) scope: Scope,
}

#[derive(Clone, Debug)]
pub(crate) struct Eval {
    pub(crate) known: bool,
    pub(crate) value: RuntimeValue,
}

impl Eval {
    pub(crate) fn known(value: RuntimeValue) -> Self {
        Self { known: true, value }
    }
    pub(crate) fn unknown() -> Self {
        Self {
            known: false,
            value: RuntimeValue::Unknown,
        }
    }
    pub(crate) fn proven(self) -> Option<RuntimeValue> {
        self.known.then_some(self.value)
    }
}

impl From<Option<RuntimeValue>> for Eval {
    fn from(value: Option<RuntimeValue>) -> Self {
        value.map_or_else(Self::unknown, Self::known)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ProgramBinding {
    pub(crate) value: RuntimeValue,
    pub(crate) mutable: bool,
}

pub(crate) type ProgramEnv = Vec<BTreeMap<String, ProgramBinding>>;

#[derive(Debug)]
pub(crate) enum ProgramFlow {
    Normal,
    Break,
    Continue,
    Return(RuntimeValue),
    Fail,
}

impl ProgramFlow {
    /// The flow after a statement that only has an effect.
    pub(crate) fn after(succeeded: bool) -> Self {
        if succeeded { Self::Normal } else { Self::Fail }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Scope {
    pub(crate) viewport: Option<Viewport>,
    pub(crate) contexts: Option<Rc<BTreeMap<String, Eval>>>,
    pub(crate) route_outlet: Option<Rc<RouteOutlet>>,
    pub(crate) slots: BTreeMap<String, RuntimeValue>,
    pub(crate) unproven_slots: BTreeMap<String, String>,
    pub(crate) items: BTreeMap<String, RuntimeValue>,
    pub(crate) bindings: BTreeMap<String, RuntimeValue>,
    pub(crate) class_slots: BTreeMap<String, super::value::ClassText>,
    pub(crate) expressions: Rc<BTreeMap<String, Value>>,
    pub(crate) stack: Vec<String>,
    pub(crate) pure_depth: usize,
    pub(crate) pure_parameters: BTreeSet<String>,
    pub(crate) runtime_location: Option<sm::Location>,
}

#[derive(Clone, Debug)]
pub(crate) struct ClassText {
    /// Exact finite alternatives when `open` is false. When `open` is true these are
    /// known examples only, never a closed enumeration.
    pub(crate) alternatives: BTreeSet<String>,
    /// Class tokens that remain present in every outcome, including outcomes with an
    /// opaque additional class contribution. This is empty for plain string
    /// concatenation unless the boundary is known not to merge tokens.
    pub(crate) required: BTreeSet<String>,
    pub(crate) uncertain: BTreeSet<String>,
    pub(crate) open: bool,
    pub(crate) sources: Vec<sm::CallerClassSource>,
}
