//! The operations that a plain value can be.
use super::{values::*, words::Speech};
use serde_json::Value as Json;
use std::{cell::RefCell, rc::Rc};

/// What a value of the application can run. A new operation is a new case here.
pub(crate) enum Operation {
    /// Code that ran elsewhere: it always gives this answer, or fails with this message.
    Recorded {
        answer: Result<Value, String>,
        /// The arguments of each call.
        calls: RefCell<Vec<Json>>,
    },
    /// The name under which the tables of this platform list a class.
    ClassName { platform: Value },
    /// A step of the rules around an element, with what it holds.
    Around { step: String, held: Value },
    /// An operation of the converters by its name, with the values that it holds.
    Bound { name: String, held: Vec<Value> },
    /// A callback of a test.
    Logged(super::steps::Logged),
    /// An operation of the words, with the values that it holds.
    Words { speech: Speech, held: Vec<Value> },
}
impl Operation {
    pub(crate) fn recorded(answer: Result<Value, String>) -> Rc<Self> {
        let calls = RefCell::default();
        Rc::new(Self::Recorded { answer, calls })
    }
    pub(crate) fn words(speech: Speech, held: Vec<Value>) -> Rc<Self> {
        Rc::new(Self::Words { speech, held })
    }
    /// Whether this is the operation of this name.
    pub(crate) fn is_bound(&self, wanted: &str) -> bool {
        matches!(self, Self::Bound { name, .. } if name == wanted)
    }
    pub(crate) fn run(&self, args: &[Js]) -> Result<Value, String> {
        match self {
            Self::Around { step, held } => {
                let made = super::around::run(step, hold(held.clone()), list(args));
                made.map(value).map_err(string_value)
            }
            Self::Logged(logged) => logged.run(args).map(value).map_err(string_value),
            Self::Bound { name, held } => {
                let all = held.iter().cloned().map(hold);
                let all: Vec<_> = all.chain(args.iter().copied()).collect();
                let made = match name.strip_prefix("steps.") {
                    Some(name) => super::steps::host(name, &all),
                    None => super::operation(name, &all),
                };
                made.map(value).map_err(string_value)
            }
            Self::Words { speech, held } => {
                let all = held.iter().cloned().map(hold);
                let all: Vec<_> = all.chain(args.iter().copied()).collect();
                let made = speech.run(list(&all)).map_err(string_value)?;
                Ok(value(made))
            }
            Self::ClassName { platform } => {
                let arg = |place: usize| args.get(place).copied().unwrap_or(NONE);
                let name = super::actions::class_name(hold(platform.clone()), arg(0), arg(1));
                name.map(value).map_err(string_value)
            }
            Self::Recorded { answer, calls } => {
                let args = args.iter().map(|&arg| value(arg).json());
                calls.borrow_mut().push(args.collect());
                answer.clone()
            }
        }
    }
}

#[test]
fn an_operation_is_a_value_without_a_number_or_json() {
    let given = Value::Operation(Operation::recorded(Ok(Value::Null)));
    scope(std::slice::from_ref(&given), |args| {
        let v = args[0];
        assert!(truth(v) && equal(v, v) && as_number(v).is_nan());
        assert_eq!(string_value(v), "[operation]");
        assert_eq!(given.json(), Json::Null);
    })
}
