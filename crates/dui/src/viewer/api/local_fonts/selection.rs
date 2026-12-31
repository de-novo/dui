//! Resolve only declarations of the numbered model, in document order.
use super::{Files, Response, Value, json};
use dui_layout::font_matching::installed::{System, requested_names};
use fontdb::{Database, Family, Query, Style, Weight};
use std::collections::{BTreeMap, BTreeSet};

fn configured(name: &'static str) -> Option<String> {
    static KNOWN: std::sync::Mutex<BTreeMap<&'static str, Option<String>>> =
        std::sync::Mutex::new(BTreeMap::new());
    let mut known = KNOWN.lock().ok()?;
    known
        .entry(name)
        .or_insert_with(|| {
            let output = std::process::Command::new("fc-match")
                .args(["-f", "%{family[0]}", name])
                .output()
                .ok()?;
            output
                .status
                .success()
                .then(|| String::from_utf8(output.stdout).ok())?
        })
        .clone()
}

fn face(db: &Database, stack: &str, weight: u16, italic: bool) -> Option<fontdb::ID> {
    let installed = |name: &str| {
        db.faces().any(|face| {
            face.families
                .iter()
                .any(|(n, _)| n.eq_ignore_ascii_case(name))
        })
    };
    let linux = cfg!(target_os = "linux").then_some(System {
        installed: &installed,
        matched: &configured,
    });
    // Do not authorize the implicit standard face at the end of the list.
    let names = requested_names(stack, linux.as_ref());
    names.iter().find_map(|name| {
        let name = db
            .faces()
            .flat_map(|face| face.families.iter())
            .find(|(n, _)| n.eq_ignore_ascii_case(name))?
            .0
            .as_str();
        db.query(&Query {
            families: &[Family::Name(name)],
            weight: Weight(weight),
            style: if italic { Style::Italic } else { Style::Normal },
            ..Default::default()
        })
    })
}

fn resolved(mut value: &Value) -> &Value {
    while let Some(inner) = value.get("resolved").filter(|v| v.is_object()) {
        value = inner;
    }
    &value["value"]
}

pub(super) fn for_model(model: &[u8], db: &Database) -> Result<Files, Response> {
    let document: Value = serde_json::from_slice(model).map_err(|_| Response::empty(500))?;
    let mut files = Files::default();
    let Some(declarations) = document["sharedStyles"]["declarations"].as_array() else {
        return Ok(files);
    };
    let mut weights = BTreeSet::from([400]);
    let mut italic = false;
    for declaration in declarations {
        let v = resolved(&declaration["value"]);
        match declaration["property"].as_str() {
            Some("fontWeight") => {
                if let Some(n) = v.as_f64().filter(|n| (1.0..=1000.0).contains(n)) {
                    weights.insert(n.round() as u16);
                }
            }
            Some("fontStyle") => italic |= matches!(v.as_str(), Some("italic" | "oblique")),
            _ => {}
        }
    }
    let authored: Vec<_> = document
        .pointer("/model/documentStyle/fontFaces")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| f["family"].as_str())
        .collect();
    let mut slots = BTreeMap::new();
    for (ordinal, (index, d)) in declarations
        .iter()
        .enumerate()
        .filter(|(_, d)| {
            matches!(
                d["property"].as_str(),
                Some("fontFamily" | "lineStrutFontFamily")
            )
        })
        .take(65)
        .enumerate()
    {
        if ordinal == 64 {
            files.unavailable = true;
            break;
        }
        let Some(stack) = resolved(&d["value"]).as_str() else {
            continue;
        };
        if stack.len() > 2048 || stack.trim().is_empty() {
            continue;
        }
        // A page can cover only a subset of a family. Keep its normal cascade,
        // including unicode-range and src order, instead of shadowing that family.
        if stack.split(',').any(|name| {
            authored
                .iter()
                .any(|family| family.eq_ignore_ascii_case(name.trim().trim_matches(['\'', '"'])))
        }) {
            continue;
        }
        let mut choices = Vec::new();
        let mut refused = weights.len() > 16;
        for &weight in weights.iter().take(16) {
            for slope in [false, true].into_iter().take(1 + usize::from(italic)) {
                let Some(id) = face(db, stack, weight, slope) else {
                    continue;
                };
                let slot = *slots.entry(id).or_insert_with(|| {
                    db.with_face_data(id, |data, index| {
                        if index != 0 || data.starts_with(b"ttcf") || data.len() > super::MAX_FILE {
                            return None;
                        }
                        let font = ttf_parser::Face::parse(data, 0).ok()?;
                        if !font.is_outline_embedding_allowed()
                            || matches!(
                                font.permissions(),
                                Some(ttf_parser::Permissions::Restricted)
                            )
                        {
                            return None;
                        }
                        files.add(data)
                    })
                    .flatten()
                });
                if let Some(slot) = slot {
                    choices.push(json!({"slot":slot,"weight":weight,"italic":slope}));
                } else {
                    refused = true;
                }
            }
        }
        if refused {
            files.unavailable = true;
            continue;
        }
        if !choices.is_empty() {
            files
                .slots
                .push(json!({"declaration":index,"faces":choices}));
        }
    }
    Ok(files)
}
