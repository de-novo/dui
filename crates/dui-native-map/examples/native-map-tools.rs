//! Synchronous WebAssembly entry for development tools only. Node copies the
//! request into a buffer owned by this instance, then reads the reply before
//! the next call. Scalar math and collection imports, no WASI or foreign pointers.
#[path = "bridge/android_files/mod.rs"]
mod android_files;
mod bridge;
#[path = "bridge/case_pictures.rs"]
mod case_pictures;
#[path = "bridge/drawn.rs"]
mod drawn;
#[path = "bridge/inputs.rs"]
mod inputs;
#[path = "bridge/look_palette.rs"]
mod look_palette;
#[path = "bridge/observations.rs"]
mod observations;
#[path = "bridge/playback.rs"]
#[cfg_attr(
    not(any(target_arch = "wasm32", test)),
    expect(
        dead_code,
        reason = "the sampler of the Wasm binding and the replay call these"
    )
)]
mod playback;
#[cfg(test)]
#[path = "samples/mod.rs"]
mod samples;
#[cfg(test)]
#[path = "bridge/stretch_proof.rs"]
mod stretch_proof;
#[path = "bridge/views.rs"]
mod views;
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
    calls: Option<drawn::Calls>,
    android_files: Option<android_files::Request>,
    android: Option<dui_native_map::android::Action>,
    flutter: Option<String>,
    superellipse: Option<[drawing::shapes::Radius; 4]>,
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
    if bytes.starts_with(br#"{"calls":"#) {
        // Drawings hold drawings, deeper than serde_json reads by default.
        if drawn::depth(bytes) > drawn::MOST_DEPTH {
            return serde_json::to_vec("The recorded drawing is nested too deep");
        }
        let mut deep = serde_json::Deserializer::from_slice(bytes);
        deep.disable_recursion_limit();
        let input = Input::deserialize(&mut deep)?;
        deep.end()?;
        return reply(register, input);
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
    if let Some(request) = input.android_files {
        return request.reply();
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
    if let Some(calls) = input.calls {
        return serde_json::to_vec(&calls.reply());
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
    if let Some(radii) = input.superellipse {
        let rect = input.value.as_ref().and_then(drawing::shapes::Rect::read);
        let outline = rect.and_then(|r| drawing::superellipse::outline(r, radii));
        return serde_json::to_vec(&outline);
    }
    let value = input.value.as_ref();
    let context = KindContext {
        unit: &input.unit,
        rule: &input.rule,
        platform: "",
    };
    let kind = input.rule.kind.as_deref().unwrap_or_default();
    match kind {
        "$mesh" => serde_json::to_vec(&value.and_then(drawing::compose_mesh)),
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

/// The reply to a request that the Wasm entry takes too, without Node.
#[cfg(test)]
pub(crate) fn ask(request: &serde_json::Value) -> serde_json::Value {
    let request = serde_json::to_vec(&stated(request)).expect("request");
    let reply = REGISTER.with(|register| {
        let register = register.as_ref().expect("the register of values");
        convert(register, &request).expect("a request of the tools")
    });
    let reply = serde_json::from_slice(&reply).expect("reply");
    // Whole numbers without a fraction, as every reply through Node has them.
    plain::Value::of(&reply).json()
}

/// The request as JSON states it: without the members that are `undefined`.
#[cfg(test)]
fn stated(given: &serde_json::Value) -> serde_json::Value {
    use serde_json::Value as V;
    let missing = |v: &V| v.get("$undefined").is_some();
    match given {
        V::Object(fields) => fields
            .iter()
            .filter(|(_, v)| !missing(v))
            .map(|(name, v)| (name.clone(), stated(v)))
            .collect(),
        V::Array(items) => items
            .iter()
            .map(|v| if missing(v) { V::Null } else { stated(v) })
            .collect(),
        V::Null | V::Bool(_) | V::Number(_) | V::String(_) => given.clone(),
    }
}

#[test]
fn batch_matches_single_requests_in_order() {
    use serde_json::{Value as V, json};
    let register = Register::new(AREAS).expect("drawing registry");
    let requests = [
        json!({"value":{"left":1,"top":0,"right":9,"bottom":4},"superellipse":vec![json!({"x":2,"y":2}); 4]}),
        json!({"calls":{"facts":[],"width":1,"height":1}}),
        json!({"drawing":"subpaths","value":[[]]}),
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
#[path = "android/mod.rs"]
mod android_proofs;

#[cfg(test)]
#[path = "bridge/played.rs"]
mod played;

#[cfg(test)]
#[path = "bridge/plain.rs"]
mod plain;

#[cfg(test)]
#[path = "platforms/mod.rs"]
mod platform_proofs;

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
#[path = "bridge/mesh_proof.rs"]
mod mesh_proof;
#[cfg(test)]
#[path = "bridge/readers/proofs.rs"]
mod reader_proofs;

#[cfg(test)]
fn converted_samples() -> serde_json::Value {
    let result = android_proofs::call(
        "adapters/native-map/offline-styles.mts#convertElements",
        serde_json::json!([samples::elements()]),
    );
    samples::records(result.as_array().expect("converted samples"))
}

#[cfg(test)]
#[path = "../../../tools/check/examples/gpui-pictures/platform/shared.rs"]
pub mod platform;
