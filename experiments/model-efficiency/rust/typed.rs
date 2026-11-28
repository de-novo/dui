// Copy to crates/dui-core/examples/typed.rs in a disposable checkout of the pinned revision.
use dui_core::source_model::{SourceModel, validate};
use serde_json::json;
use std::{env, error::Error, fs, hint::black_box, time::Instant};

fn timed<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let result = black_box(f());
    (result, start.elapsed().as_secs_f64() * 1000.0)
}

fn main() -> Result<(), Box<dyn Error>> {
    let file = env::args().nth(1).ok_or("expected model.json")?;
    let bytes = fs::read(file)?;
    let model: SourceModel = serde_json::from_slice(&bytes)?;
    validate(&model).map_err(|errors| format!("{errors:?}"))?;
    let compact = serde_json::to_vec(&model)?;
    let canonical = model.to_json()?;
    let roundtrip = SourceModel::from_json(&canonical).map_err(|errors| format!("{errors:?}"))?;
    if roundtrip != model {
        return Err("canonical round trip differs".into());
    }
    let mut measurements = Vec::new();
    for iteration in 0..13 {
        let (encoded, encode) = timed(|| serde_json::to_vec(black_box(&model)));
        let encoded = encoded?;
        let (decoded, decode) = timed(|| serde_json::from_slice::<SourceModel>(black_box(&encoded)));
        let decoded = decoded?;
        let (valid, validation) = timed(|| validate(black_box(&decoded)));
        valid.map_err(|errors| format!("{errors:?}"))?;
        let (pretty, pretty_ms) = timed(|| black_box(&model).to_json());
        if pretty?.len() != canonical.len() || encoded.len() != compact.len() {
            return Err("unstable serialization size".into());
        }
        if iteration >= 2 {
            measurements.push(json!({"encodeMs":encode,"decodeMs":decode,
                "validationMs":validation,"canonicalEncodeMs":pretty_ms}));
        }
    }
    println!("{}", json!({"archiveBytes":bytes.len(),"typedCompactBytes":compact.len(),
        "canonicalBytes":canonical.len(),"components":model.components.len(),
        "files":model.files.len(),"samples":measurements}));
    Ok(())
}
