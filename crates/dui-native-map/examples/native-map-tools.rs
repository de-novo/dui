//! Synchronous WebAssembly entry for development tools only. Node copies the
//! request into a buffer owned by this instance, then reads the reply before
//! the next call. No host functions, WASI or foreign pointers.
use dui_native_map::foundation::{
    color::color,
    fact::present,
    register::{Converted, KindContext, Register, Registered},
    rules::Rule,
};
use dui_native_map::{AREAS, FactUnit, FactValue};
use serde::Deserialize;
use std::cell::RefCell;

thread_local! {
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static REGISTER: Result<Register,dui_native_map::foundation::register::RegisterError> = Register::new(AREAS,&[]);
}

#[derive(Deserialize)]
struct Input {
    #[serde(default, deserialize_with = "present")]
    value: Option<FactValue>,
    #[serde(default)]
    unit: FactUnit,
    matrix: Option<Operation>,
    #[serde(flatten)]
    rule: Rule,
}

fn convert(register: &Register, bytes: &[u8]) -> serde_json::Result<Vec<u8>> {
    let input: Input = serde_json::from_slice(bytes)?;
    if let Some(operation) = input.matrix {
        return serde_json::to_vec(&operation.apply());
    }
    let value = input.value.as_ref();
    let context = KindContext {
        unit: &input.unit,
        rule: &input.rule,
        platform: "",
    };
    let kind = input.rule.kind.as_deref().unwrap_or_default();
    match kind {
        "$names" => serde_json::to_vec(
            &register
                .names()
                .filter(|k| matches!(register.kind(k), Some(Registered::Value(_))))
                .collect::<Vec<_>>(),
        ),
        "$fields" => serde_json::to_vec(
            &input
                .value
                .map(dui_native_map::foundation::fields::plain_fields)
                .map(|v| v.to_json()),
        ),
        "$color" => serde_json::to_vec(&value.and_then(color)),
        _ => match register.convert_value(kind, value, &context) {
            Some(Converted::Value(style)) => serde_json::to_vec(&style),
            Some(Converted::Nothing | Converted::Unconverted(_)) => Ok(b"null".to_vec()),
            Some(Converted::Writes(_)) => Ok(Vec::new()),
            None => Ok(b"false".to_vec()),
        },
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|bytes| {
        bytes.resize(len, 0);
        bytes.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn convert_value() -> usize {
    BUFFER.with_borrow_mut(|bytes| {
        let reply = REGISTER.with(|r| r.as_ref().ok().and_then(|reg| convert(reg, bytes).ok()));
        *bytes = reply.unwrap_or_default();
        bytes.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn result() -> *const u8 {
    BUFFER.with_borrow(|bytes| bytes.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn six_decimals(n: f64) -> f64 {
    dui_native_map::foundation::number::six_decimals(n)
}

use dui_native_map::foundation::matrix::{self, Matrix};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Operation {
    Identity,
    Translation(f64, f64, f64),
    Scaling(f64, f64, f64),
    Rotation(f64, f64, f64, f64),
    Concat(Matrix, Matrix),
    Invert(Matrix),
}

impl Operation {
    fn apply(self) -> Option<Matrix> {
        Some(match self {
            Self::Identity => matrix::identity(),
            Self::Translation(x, y, z) => matrix::translation(x, y, z),
            Self::Scaling(x, y, z) => matrix::scaling(x, y, z),
            Self::Rotation(angle, x, y, z) => matrix::rotation(angle, x, y, z),
            Self::Concat(a, b) => matrix::concat(a, b),
            Self::Invert(a) => return matrix::invert(a),
        })
    }
}
