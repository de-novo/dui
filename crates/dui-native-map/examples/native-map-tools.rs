//! Synchronous WebAssembly entry for development tools only. Node copies the
//! request into a buffer owned by this instance, then reads the reply before
//! the next call. No host functions, WASI or foreign pointers.
use dui_native_map::drawing::{self, path};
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
    shape: Option<Shape>,
    #[serde(flatten)]
    rule: Rule,
}

fn convert(register: &Register, bytes: &[u8]) -> serde_json::Result<Vec<u8>> {
    let input: Input = serde_json::from_slice(bytes)?;
    if let Some(operation) = input.matrix {
        return serde_json::to_vec(&operation.apply());
    }
    if let Some(shape) = input.shape {
        return shape.convert(input.value.as_ref().unwrap_or(&FactValue::Null));
    }
    let value = input.value.as_ref();
    let context = KindContext {
        unit: &input.unit,
        rule: &input.rule,
        platform: "",
    };
    let kind = input.rule.kind.as_deref().unwrap_or_default();
    match kind {
        "$imagePaint" => serde_json::to_vec(&value.and_then(drawing::image_paint)),
        "$particle" => serde_json::to_vec(&value.and_then(drawing::particle_image)),
        "$mesh" => serde_json::to_vec(&value.and_then(drawing::compose_mesh)),
        "$parse" => match path::parse(value.and_then(FactValue::text).unwrap_or_default()) {
            Ok(nodes) => serde_json::to_vec(&nodes),
            Err(reason) => serde_json::to_vec(&reason),
        },
        "$segments" => {
            match path::segments(value.unwrap_or(&FactValue::Null), &mut path::Pen::default()) {
                Ok(segments) => serde_json::to_vec(&segments),
                Err(reason) => serde_json::to_vec(&reason),
            }
        }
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

#[unsafe(no_mangle)]
pub extern "C" fn radians(value: f64, degrees: bool) -> f64 {
    drawing::shapes::radians(value, degrees)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Shape {
    Rect,
    Arc(f64, f64),
    Corners(FactValue),
    Rounded([drawing::shapes::Radius; 4]),
    Superellipse([drawing::shapes::Radius; 4]),
    Path(bool),
}

impl Shape {
    fn convert(self, value: &FactValue) -> serde_json::Result<Vec<u8>> {
        use serde_json::to_vec;
        let rect = drawing::shapes::Rect::read(value);
        match self {
            Self::Rect => match rect {
                Some(r) => to_vec(&r.outline(None)),
                None => to_vec(&incomplete_rect(value)),
            },
            Self::Arc(start, sweep) => to_vec(&rect.map(|r| r.arc(start, sweep))),
            Self::Corners(given) => to_vec(&rect.and_then(|r| r.radii(&given))),
            Self::Rounded(radii) => to_vec(&rect.map(|r| r.outline(Some(radii)))),
            Self::Superellipse(radii) => {
                to_vec(&rect.and_then(|r| drawing::superellipse::outline(r, radii)))
            }
            Self::Path(degrees) => path_reply(value, degrees),
        }
    }
}

fn path_reply(value: &FactValue, degrees: bool) -> serde_json::Result<Vec<u8>> {
    let mut missing = Vec::new();
    let result = drawing::shapes::trace(value, degrees, |index, rect| {
        missing.push((index, incomplete_rect(rect)));
        true
    });
    match result {
        Err(reason) => serde_json::to_vec(&reason),
        Ok(path) if missing.is_empty() => serde_json::to_vec(&path),
        Ok(path) => {
            let mut reply = serde_json::to_value(path)?;
            if let Some(segments) = reply["path"]["segments"].as_array_mut() {
                for (index, parts) in missing.into_iter().rev() {
                    segments.splice(index..index, parts);
                }
            }
            serde_json::to_vec(&reply)
        }
    }
}

// The Node probes deliberately omit each field in turn. Missing origins
// disappear from JSON, while a missing end computed by addition becomes
// null. Keep those diagnostics outside the typed model.
fn incomplete_rect(value: &FactValue) -> Vec<serde_json::Value> {
    use drawing::shapes::{edges, vertices};
    use serde_json::json;
    let [l, t, r, b] = edges(value);
    let points = vertices([l.map(Some), t.map(Some), Some(r), Some(b)]);
    let mut result = vec![];
    for [x, y] in points {
        let mut point = json!({"kind": if result.is_empty() { "move" } else { "line" }});
        if let Some(x) = x {
            point["x"] = json!(x);
        }
        if let Some(y) = y {
            point["y"] = json!(y);
        }
        result.push(point);
    }
    result.push(json!({"kind":"close"}));
    result
}

#[test]
fn missing_origins_are_omitted_and_uncomputable_ends_are_null() {
    let input = serde_json::from_str(r#"{"top":2,"bottom":6}"#).expect("probe");
    let segments = incomplete_rect(&input);
    assert_eq!(segments[0], serde_json::json!({"kind":"move", "y":2.0}));
    assert_eq!(
        segments[1],
        serde_json::json!({"kind":"line", "x":null, "y":2.0})
    );
    assert!(drawing::shapes::Rect::read(&input).is_none());
    let path =
        serde_json::from_str(r#"{"segments":[{"op":"addRect","rect":{"top":2,"bottom":6}}]}"#)
            .expect("path");
    assert!(drawing::shapes::outline(&path, false).is_err());
    let reply = path_reply(&path, false).expect("reply");
    let wire: serde_json::Value = serde_json::from_slice(&reply).expect("json");
    assert_eq!(wire["path"]["segments"], serde_json::json!(segments));
}
