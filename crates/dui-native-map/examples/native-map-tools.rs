//! Synchronous WebAssembly entry for development tools only. Node copies the
//! request into a buffer owned by this instance, then reads the reply before
//! the next call. Scalar math and collection imports, no WASI or foreign pointers.
mod bridge;
#[path = "bridge/case_pictures.rs"]
mod case_pictures;
#[path = "bridge/clock.rs"]
mod clock;
#[path = "bridge/dynamics.rs"]
mod dynamics;
#[path = "bridge/inputs.rs"]
mod inputs;
#[path = "bridge/look_palette.rs"]
mod look_palette;
#[path = "bridge/observations.rs"]
mod observations;
#[path = "bridge/pace.rs"]
mod pace;
#[path = "bridge/paint.rs"]
mod paint;
#[path = "bridge/phaseclock.rs"]
mod phaseclock;
#[path = "bridge/playback.rs"]
mod playback;
#[path = "bridge/projection.rs"]
mod projection;
#[path = "bridge/stretch_proof.rs"]
mod stretch_proof;
#[path = "bridge/views.rs"]
mod views;
#[path = "bridge/visual.rs"]
mod visual;
#[path = "bridge/waves.rs"]
mod waves;
#[path = "bridge/window.rs"]
mod window;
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
    static REGISTER: Result<Register,dui_native_map::foundation::register::RegisterError> = Register::new(AREAS);
}

#[derive(Deserialize)]
struct Input {
    #[serde(default, deserialize_with = "present")]
    value: Option<FactValue>,
    #[serde(default)]
    unit: FactUnit,
    reader: Option<inputs::Reader>,
    palette: Option<look_palette::Query>,
    case_pictures: Option<bool>,
    observation: Option<observations::Observation>,
    placement: Option<dui_native_map::placement::Action>,
    resolution: Option<dui_native_map::resolution::Action>,
    constructor: Option<dui_native_map::constructors::Action>,
    preparation: Option<dui_native_map::preparation::Action>,
    calendar: Option<dui_native_map::calendar::Action>,
    motion: Option<dui_native_map::motion::Action>,
    recipe: Option<dui_native_map::recipes::Recipe>,
    drawing: Option<String>,
    android: Option<dui_native_map::android::Action>,
    flutter: Option<String>,
    shape: Option<Shape>,
    #[serde(flatten)]
    rule: Rule,
}

fn convert(register: &Register, bytes: &[u8]) -> serde_json::Result<Vec<u8>> {
    if bytes.first() == Some(&b'[') {
        let inputs: Vec<Input> = serde_json::from_slice(bytes)?;
        let mut batch = vec![b'['];
        for (i, input) in inputs.into_iter().enumerate() {
            if i > 0 {
                batch.push(b',')
            }
            batch.extend(reply(register, input)?);
        }
        batch.push(b']');
        return Ok(batch);
    }
    reply(register, serde_json::from_slice(bytes)?)
}

// The offline Node converter and its tests share this ABI. A one-bit
// change in sine or cosine can change a serialized animation even when
// all the retained sample times are the same.
#[cfg(target_arch = "wasm32")]
fn host_sin_cos(angle: f64) -> (f64, f64) {
    #[link(wasm_import_module = "math")]
    unsafe extern "C" {
        // Both imports are total scalar functions with no pointer arguments.
        safe fn platform_sin(x: f64) -> f64;
        safe fn platform_cos(x: f64) -> f64;
    }
    (platform_sin(angle), platform_cos(angle))
}

fn reply(register: &Register, input: Input) -> serde_json::Result<Vec<u8>> {
    if input.case_pictures == Some(true) {
        return serde_json::to_vec(&case_pictures::pictures());
    }
    if let Some(query) = input.palette {
        return serde_json::to_vec(&query.reply(input.value));
    }
    if let Some(action) = input.android {
        return action.reply(input.value.as_ref().unwrap_or(&FactValue::Null));
    }
    if let Some(name) = input.flutter {
        use dui_native_map::flutter;
        let value = input.value.unwrap_or(FactValue::Null);
        return match name.as_str() {
            "names" => serde_json::to_vec(&flutter::names()),
            "controlStyles" => serde_json::to_vec(&flutter::control_styles(&value)),
            "icons" => {
                let scope: flutter::IconScope = serde_json::from_value(value.to_json())?;
                serde_json::to_vec(&scope.inherited())
            }
            "wheels" => serde_json::to_vec(&flutter::wheel_bands(&value.to_json())),
            "adapt" => serde_json::to_vec(&flutter::adapt(&value)),
            "surroundings" => {
                let scope = serde_json::from_value(value.to_json())?;
                match flutter::resolve(&scope) {
                    Ok(result) => serde_json::to_vec(&result),
                    Err(error) => serde_json::to_vec(&serde_json::json!({"error":error})),
                }
            }
            action => serde_json::to_vec(&flutter::action(action, &value.to_json())),
        };
    }
    if let Some(observation) = input.observation {
        return serde_json::to_vec(&observation.reply());
    }
    if let Some(reader) = input.reader {
        return reader.reply(input.value.unwrap_or(FactValue::Null));
    }
    if let Some(name) = input.drawing {
        return serde_json::to_vec(&input.value.as_ref().and_then(|v| bridge::convert(&name, v)));
    }
    if let Some(action) = input.placement {
        return serde_json::to_vec(&action.read(input.value.as_ref().unwrap_or(&FactValue::Null)));
    }
    if let Some(action) = input.resolution {
        return serde_json::to_vec(&action.read(input.value.as_ref().unwrap_or(&FactValue::Null)));
    }
    if let Some(action) = input.constructor {
        return serde_json::to_vec(&action.read(input.value.as_ref().unwrap_or(&FactValue::Null)));
    }
    if let Some(action) = input.preparation {
        return serde_json::to_vec(&action.read(input.value.as_ref().unwrap_or(&FactValue::Null)));
    }
    if let Some(action) = input.calendar {
        return serde_json::to_vec(&action.read(input.value.as_ref().unwrap_or(&FactValue::Null)));
    }
    if let Some(action) = input.motion {
        let value = input.value.as_ref().unwrap_or(&FactValue::Null);
        #[cfg(target_arch = "wasm32")]
        if let dui_native_map::motion::Action::Solve(solver) = action {
            if let dui_native_map::motion::solvers::Solver::Sample(action) = solver {
                // Match the scalar ABI of the original sampling clock. These
                // total imports only accept numbers and have no pointer arguments.
                #[link(wasm_import_module = "math")]
                unsafe extern "C" {
                    safe fn platform_exp(x: f64) -> f64;
                    safe fn platform_log(x: f64) -> f64;
                    safe fn platform_pow(x: f64, y: f64) -> f64;
                }
                // The solver takes Rust function pointers. Keep the imported
                // C ABI behind adapters, just as for host_sin_cos.
                fn host_exp(x: f64) -> f64 {
                    platform_exp(x)
                }
                fn host_log(x: f64) -> f64 {
                    platform_log(x)
                }
                // A one-bit difference in power can select the opposite half
                // of a bisection interval at the edge of a scroll view.
                fn host_pow(x: f64, y: f64) -> f64 {
                    platform_pow(x, y)
                }
                return serde_json::to_vec(&action.run_with_power(
                    value,
                    host_sin_cos,
                    host_exp,
                    host_log,
                    host_pow,
                ));
            }
            return serde_json::to_vec(&solver.solve(value, host_sin_cos));
        }
        return serde_json::to_vec(&action.read(value));
    }
    if let Some(recipe) = input.recipe {
        return serde_json::to_vec(&input.value.as_ref().and_then(|v| recipe.read(v)));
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
        "$groups" | "$declarationGroups" => {
            let groups = if kind == "$groups" {
                drawing::groups::GROUPS
            } else {
                dui_native_map::inputs::declarations::AREA.groups
            };
            serde_json::to_vec(
                &groups
                    .iter()
                    .map(|g| (g.name, g.unresolved))
                    .collect::<Vec<_>>(),
            )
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
    RoundBox(FactValue),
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
            Self::RoundBox(spec) => {
                to_vec(&rect.and_then(|r| Some(r.outline(Some(r.radii(&spec)?)))))
            }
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

#[test]
fn batch_matches_single_requests_in_order() {
    use serde_json::{Value as V, json};
    let register = Register::new(AREAS).expect("drawing registry");
    let requests = [
        json!({"shape":{"path":false},"value":{"data":"M3 2h7v9z"}}),
        json!({"shape":"rect","value":{"left":1,"top":0,"right":9,"bottom":4}}),
        json!({"shape":{"path":false},"value":{"data":"?"}}),
        json!({"drawing":"contourCount","value":[[]]}),
    ];
    let run = |v: V| {
        let bytes = serde_json::to_vec(&v).expect("request");
        serde_json::from_slice::<V>(&convert(&register, &bytes).expect("conversion"))
            .expect("reply")
    };
    assert_eq!(run(json!(requests)), json!(requests.map(run)));
}

#[cfg(test)]
#[path = "calendar/mod.rs"]
mod calendar_proofs;

#[cfg(test)]
#[path = "bridge/value_proof.rs"]
mod value_proof;

#[cfg(any(test, target_arch = "wasm32"))]
#[path = "bridge/pulses.rs"]
mod pulses;

#[cfg(test)]
#[path = "bridge/content_proof.rs"]
mod content_proof;

#[cfg(test)]
#[path = "bridge/device_proofs/mod.rs"]
mod device_proofs;

#[cfg(test)]
#[path = "bridge/readers/proofs.rs"]
mod reader_proofs;
