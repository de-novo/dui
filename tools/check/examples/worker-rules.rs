//! Verify or regenerate the import-free worker modules. Ordinary builds use
//! the committed result and need neither rustup nor a Wasm compilation target.
#![deny(clippy::unwrap_used, clippy::wildcard_enum_match_arm)]
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{fs, path::Path, process::Command};

#[cfg(test)]
#[path = "../../../adapters/browserless-execute/application_stack.rs"]
mod application_stack;
#[path = "worker_rules/bindings.rs"]
mod bindings;
#[path = "../../../adapters/browserless-execute/rules/blob_urls.rs"]
pub mod blob_urls;
#[path = "../../../adapters/browserless-execute/rules/clock.rs"]
pub mod clock;
#[path = "worker_rules/compression.rs"]
mod compression;

#[path = "../../../adapters/browserless-execute/rules/dedicated.rs"]
pub mod dedicated;
#[path = "../../../adapters/browserless-execute/rules/delivery.rs"]
mod delivery;
#[path = "../../../adapters/browserless-execute/rules/document.rs"]
pub mod document;
#[path = "../../../adapters/browserless-execute/rules/effects.rs"]
pub mod effects;
#[path = "../../../adapters/browserless-execute/rules/error.rs"]
pub mod error;
#[path = "../../../adapters/browserless-execute/rules/exchange.rs"]
pub mod exchange;
#[path = "../../../adapters/browserless-execute/rules/font.rs"]
pub mod font;
#[path = "../../../adapters/browserless-execute/rules/form_data.rs"]
pub mod form_data;
#[path = "../../../adapters/browserless-execute/rules/geometry.rs"]
pub mod geometry;
#[path = "../../../adapters/browserless-execute/rules/image.rs"]
pub mod image;
#[path = "../../../adapters/browserless-execute/rules/import_maps.rs"]
pub mod import_maps;
#[path = "../../../adapters/browserless-execute/rules/instants.rs"]
pub mod instants;
#[path = "../../../adapters/browserless-execute/rules/intersection.rs"]
pub mod intersection;
#[path = "../../../adapters/browserless-execute/key-rules/lib.rs"]
pub mod key_rules;
#[path = "../../../adapters/browserless-execute/rules/measurement.rs"]
pub mod measurement;
#[path = "../../../adapters/browserless-execute/rules/messages.rs"]
pub mod messages;
#[path = "../../../adapters/browserless-execute/rules/moments.rs"]
pub mod moments;
#[path = "../../../adapters/browserless-execute/rules/network.rs"]
pub mod network;
#[path = "../../../adapters/browserless-execute/rules/observers.rs"]
pub mod observers;
#[path = "../../../adapters/browserless-execute/rules/options.rs"]
pub mod options;
#[path = "../../../adapters/browserless-execute/rules/page.rs"]
pub mod page;
#[path = "../../../adapters/browserless-execute/rules/params.rs"]
pub mod params;
#[path = "../../../adapters/browserless-execute/rules/popover.rs"]
pub mod popover;
#[path = "../../../adapters/browserless-execute/rules/posting.rs"]
pub mod posting;
#[path = "../../../adapters/browserless-execute/rules/protocol.rs"]
mod protocol;
#[path = "../../../adapters/browserless-execute/rules/range_input.rs"]
pub mod range_input;
#[path = "../../../adapters/browserless-execute/rules/range_state.rs"]
pub mod range_state;
#[path = "../../../adapters/browserless-execute/rules/readback.rs"]
pub mod readback;
#[path = "../../../adapters/browserless-execute/rules/rectangles.rs"]
pub mod rectangles;
#[path = "../../../adapters/browserless-execute/rules/reflection.rs"]
pub mod reflection;
#[path = "../../../adapters/browserless-execute/rules/resize.rs"]
pub mod resize;
#[path = "../../../adapters/browserless-execute/rules/scheduler.rs"]
pub mod scheduler;
#[path = "../../../adapters/browserless-execute/rules/script.rs"]
pub mod script;
#[path = "../../../adapters/browserless-execute/rules/scroll.rs"]
pub mod scroll;
#[path = "../../../adapters/browserless-execute/seeded_words.rs"]
mod seeded_words;
#[path = "../../../adapters/browserless-execute/rules/settling.rs"]
pub mod settling;
#[path = "../../../adapters/browserless-execute/rules/sweep.rs"]
pub mod sweep;
#[path = "../../../adapters/browserless-execute/rules/tasks.rs"]
pub mod tasks;
#[path = "../../../adapters/browserless-execute/rules/user_timing.rs"]
pub mod user_timing;
#[path = "../../../adapters/browserless-execute/utf16.rs"]
pub mod utf16;

const COMPILER: &str = "1.100.1";
const SOURCE: &str = "adapters/browserless-execute/rules";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let write = match args.as_slice() {
        [] => false,
        [flag] if flag == "--write" => true,
        _ => return Err("usage: worker-rules [--write]".into()),
    };
    let client = Path::new(SOURCE);
    artifact(
        &client.with_file_name("compression-codecs.mts"),
        compression::bindings()?,
        write,
    )?;
    generate(client, write, client_rules)?;
    for name in ["server-rules", "input-rules"] {
        generate(
            &client.with_file_name(name),
            write,
            |bytes| serde_json::json!({"rustc": COMPILER, "wasm": STANDARD.encode(bytes)}),
        )?;
    }
    generate(&client.with_file_name("key-rules"), write, |bytes| {
        serde_json::json!({
            "rustc": COMPILER, "wasm": STANDARD.encode(bytes),
            "codes": codes(key_rules::CODES), "points": key_rules::POINTS,
        })
    })?;
    Ok(())
}

fn codes(pairs: &[(&'static str, u32)]) -> std::collections::BTreeMap<&'static str, u32> {
    pairs.iter().copied().collect()
}

fn artifact(file: &Path, content: String, write: bool) -> Result<(), Box<dyn std::error::Error>> {
    if write {
        fs::write(file, content)?;
    } else if fs::read_to_string(file)? != content {
        return Err(format!(
            "{} changed. Run cargo run --locked -p dui-check --example worker-rules -- --write",
            file.display()
        )
        .into());
    }
    Ok(())
}

fn generate(
    source: &Path,
    write: bool,
    encode: impl FnOnce(&[u8]) -> serde_json::Value,
) -> Result<(), Box<dyn std::error::Error>> {
    let target = Path::new("target");
    fs::create_dir_all(target)?;
    let output = target
        .canonicalize()?
        .join(format!("dui-worker-rules-{}.wasm", std::process::id()));
    // The input functions take only scalar arguments. A default linear
    // stack would charge another MiB against every worker's cap.
    let scalar_inputs = source.ends_with("input-rules");
    // A key operation keeps its numbers on the heap.
    let keys = source.ends_with("key-rules");
    let status = Command::new("rustup")
        .current_dir(source)
        .args([
            "run",
            COMPILER,
            "rustc",
            "--edition=2024",
            "--crate-type=cdylib",
            "--crate-name=dui_worker_rules",
            "--target=wasm32-unknown-unknown",
            "-Copt-level=s",
            "-Cpanic=abort",
            "-Cstrip=symbols",
            "-Clto=fat",
            "-Ccodegen-units=1",
        ])
        .args(scalar_inputs.then_some("-Clink-arg=-zstack-size=1024"))
        .args(keys.then_some("-Clink-arg=-zstack-size=65536"))
        .args(["lib.rs", "-o"])
        .arg(&output)
        .status()?;
    if !status.success() {
        return Err(format!("install the worker compiler with rustup toolchain install {COMPILER} --profile minimal --target wasm32-unknown-unknown").into());
    }
    let bytes = fs::read(&output)?;
    fs::remove_file(&output)?;
    let encoded = encode(&bytes);
    let generated = format!("{}\n", serde_json::to_string_pretty(&encoded)?);
    // The inputs and the keys own no text buffers or memory checkpoints.
    let shared = ["memory.rs", "application_stack.rs", "utf16.rs"]
        .into_iter()
        .filter(|_| !scalar_inputs && !keys)
        .map(|file| source.with_file_name(file));
    let types = bindings::bindings(source, shared)?;
    artifact(&source.join("compiled.json"), generated, write)?;
    artifact(&source.join("exports.d.mts"), types, write)?;
    println!(
        "{} contains {} bytes of WebAssembly and matching Rust exports",
        source.display(),
        bytes.len()
    );
    Ok(())
}

fn client_rules(bytes: &[u8]) -> serde_json::Value {
    use scheduler::{Change, Stage};
    let mut worker = serde_json::json!({
        "rustc": COMPILER, "wasm": STANDARD.encode(bytes),
        "network": {"reasons":network::REASONS,"graphql":network::GRAPHQL,"answers":network::ANSWERS,"local":network::LOCAL,"links":network::LINKS,"fallback":network::FALLBACK,"elements":network::ELEMENTS,"bodies":exchange::STATUS,"headers":codes(exchange::HEADERS),"recorded":codes(exchange::RECORDED)},
        "errorEvents": codes(error::CODES),
        "options": {
            "keys": options::keys(),
            "out": "browserless-dom.json",
            "url": "https://dui.local/",
            "usage": concat!(
                "usage: execute-browserless.mjs --html index.html --root DIR ",
                "[--module assets/x.js] [--state-json state.json] ",
                "[--bootstrap-js bootstrap.js] --out dom.json"
            ),
        },
        "params": codes(params::CODES),
        "rangeInput": codes(range_input::CODES),
        "rangeState": codes(range_state::CODES),
        "reflection": codes(reflection::CODES), "hiddenKeyword": reflection::KEYWORD,
        "workers": codes(dedicated::CODES), "workerStatus": dedicated::STATUS,
        "workerOperations": dedicated::OPERATIONS,
        "workerReasons": dedicated::REASONS.iter().copied()
            .collect::<std::collections::BTreeMap<_, _>>(),
        "workerScriptFailures": dedicated::SCRIPT_FAILURES.iter()
            .map(|&(code, reason, message)| (code, serde_json::json!({
                "reason": reason, "message": message,
            }))).collect::<std::collections::BTreeMap<_, _>>(),
        "document": codes(document::CODES),
        "keyEvents": document::keyboard::key_descriptors().into_iter()
            .map(|(name, (key, shifted, code, key_code))| (name, serde_json::json!({
                "key": key, "shifted": shifted, "code": code, "keyCode": key_code,
            }))).collect::<std::collections::BTreeMap<_, _>>(),
        "popover":codes(popover::CODES),
        "popoverModes":popover::MODES,
        "popoverActions":popover::ACTIONS,
        "popoverErrors":popover::ERRORS,
        "popoverExceptions":(0..popover::ERRORS.len() as u32).map(popover::exception).collect::<Vec<_>>(),
        "popoverTransitions":(0..8).map(|state|{
            let (old,new)=popover::toggle_states(state);
            serde_json::json!({"oldState":old,"newState":new})
        }).collect::<Vec<_>>(),
        "fontDescriptors": font::INITIAL,
        "fontGrammars": font::GRAMMARS.into_iter().collect::<std::collections::BTreeMap<_,_>>(),
        "fontActions": codes(font::loading::CODES),
        "fontCodecs": {"INFLATE":font::binary::INFLATE,"BROTLI":font::binary::BROTLI},
        "fontStatus": font::loading::STATUS,
        "formData": codes(form_data::CODES),
        "images": codes(image::CODES),
        "mutationFields": document::mutations::FIELDS,
        "scriptTypes": script::MODULES,
        "intersection": codes(intersection::CODES),
        "messages": codes(messages::CODES),
        "tasks": {
            "recurring": tasks::MAX_RECURRING,
            "callbacks": tasks::MAX_CALLBACKS,
            "priorities": codes(tasks::kinds::PRIORITIES),
            "kinds": tasks::kinds::KINDS.iter().copied().collect::<std::collections::BTreeMap<_,_>>(),
            "frameMs": tasks::kinds::FRAME_MS,
            "effects": codes(tasks::drive::CODES),
        },
        "moments": {
            "quiet": moments::QUIET_MS, "horizon": moments::HORIZON_MS,
            "max": moments::MAX_STATES, "labels": moments::labels(),
        },
        "blobs": codes(blob_urls::CODES),
        "requestMembers": blob_urls::request::FIELDS,
        "observers": codes(observers::CODES),
    });
    worker["intersection"]["outcomes"] = serde_json::json!(intersection::projection::outcomes());
    worker["readback"] = serde_json::json!({
        "operations": codes(readback::CODES),
        "labels": readback::LABELS, "rect": readback::RECT,
        "separators": readback::SEPARATORS, "limit": readback::TEXT_LIMIT,
        "bounding": readback::BOUNDING, "rects": readback::RECTS,
    });
    worker["scheduler"] = serde_json::json!({
        "priorities": scheduler::PRIORITIES,
        "maxLabel": scheduler::PRIORITIES.iter().map(|name| name.len()).max(),
        "background": scheduler::BACKGROUND,
        "visible": scheduler::VISIBLE,
        "same": Change::Same as u32, "busy": Change::InProgress as u32,
        "sourceFirst": Change::SourceFirst as u32,
        "dependentsFirst": Change::DependentsFirst as u32,
        "newTask": Stage::New as u32, "delay": Stage::Delay as u32,
        "ready": Stage::Ready as u32, "started": Stage::Started as u32,
        "aborted": Stage::Aborted as u32,
    });
    worker["popoverSubjects"] = serde_json::json!(popover::selectors::SUBJECTS);
    worker["page"] = serde_json::json!({
        "scripts": codes(page::scripts::CODES),
        "client": codes(page::client::CODES), "silent": page::client::SILENT,
        "messages": page::words::MESSAGES, "length": page::words::LENGTH,
        "signIn": codes(page::sign_in::CODES), "outcomes": page::sign_in::OUTCOMES,
        "opening": codes(page::opening::CODES),
        "follow": codes(page::follow::CODES),
        "startup": codes(page::startup::CODES), "failures": page::startup::failures(),
    });
    let labels = |pairs: &[(u32, &'static str)]| {
        pairs
            .iter()
            .copied()
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    worker["replay"] = serde_json::json!({
        "operations": codes(document::replay::OPERATIONS),
        "results": labels(document::replay::RESULTS),
        "controls": document::replay::CONTROLS,
        "moves": labels(document::history::MOVES),
        "access": labels(document::targets::ACCESS),
        "omissions": labels(document::survey::OMISSIONS),
        "gestures": codes(document::gesture::KINDS),
        "hovered": document::gesture::HOVERED, "pressed": document::gesture::PRESSED,
        "touched": document::gesture::TOUCHED, "moved": document::gesture::MOVED,
        "defaults": labels(document::keyboard::DEFAULTS),
        "recorded": document::keyboard::RECORDED,
    });
    worker["posting"] = serde_json::json!(codes(posting::CODES));
    worker["animations"] = serde_json::json!({
        "states": effects::PLAY_STATES,
        "directions": effects::DIRECTIONS,
        "modelDirections": effects::MODEL_DIRECTIONS,
        "composites": effects::COMPOSITES,
        "fills": effects::FILLS,
        "limit": effects::LIMIT,
        "operations": codes(effects::CODES),
    });
    worker["userTiming"] = serde_json::json!({
        "operations": codes(user_timing::CODES),
        "mark": user_timing::MARK,
        "measure": user_timing::MEASURE,
        "resource": user_timing::RESOURCE,
        "navigation": user_timing::NAVIGATION.iter().map(|&(key,value)| {
            let value = value.map(serde_json::Value::from).unwrap_or_else(|| 0.into());
            (key,value)
        }).collect::<Vec<_>>(),
    });
    worker["settling"] = serde_json::json!({
        "operations": codes(settling::CODES),
        "first": settling::FIRST,
        "afterScroll": settling::rounds(false),
        "afterAction": settling::rounds(true),
        "timers": settling::TIMERS,
    });
    worker["sweep"] = serde_json::json!({
        "operations": codes(sweep::CODES), "scrollTimers": sweep::SCROLL_TIMERS
    });
    worker["rectangles"] = serde_json::json!({
        "operations": codes(rectangles::CODES),
        "reasons": rectangles::reasons(), "purposes": rectangles::purposes(),
        "equivalence": codes(rectangles::equivalence::CODES),
        "changes": codes(rectangles::changes::CODES),
        "frame": rectangles::wire::FRAME, "decoded": rectangles::wire::DECODED,
        "compact": rectangles::wire::COMPACT,
    });
    worker["resize"] = serde_json::json!({
        "codes": codes(resize::CODES), "fields": resize::measurement::FIELDS,
    });
    worker["scroll"] = serde_json::json!({
        "codes": codes(scroll::CODES), "methods": scroll::METHODS,
        "behaviors": scroll::BEHAVIORS, "alignments": scroll::ALIGNMENTS,
        "containers": scroll::CONTAINERS, "style": codes(scroll::style::CODES),
        "context": scroll::style::CONTEXT, "ancestor": scroll::style::ANCESTOR,
        "margins": scroll::style::MARGINS, "padding": scroll::style::PADDING,
    });
    worker["geometry"] = serde_json::json!({
        "codes": codes(geometry::CODES), "numbers": geometry::NUMBERS,
    });
    worker["measurement"] = serde_json::json!({
        "shapes": codes(measurement::CODES), "fonts": codes(measurement::fonts::CODES),
        "glyphs": codes(measurement::glyphs::CODES), "leaves": measurement::glyphs::LEAVES,
        "attributes": measurement::ATTRIBUTES, "unsupported": measurement::UNSUPPORTED,
    });
    worker
}
