//! One Lightning CSS transform of the authored CSS, then sheet reads of that value.
//! Sheet reads are not a file lookup and are not timed.
use dui_core::source_model::{LengthUnit, StyleProperty as P, StyleValue as V};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Clone)]
pub struct Expansion {
    execution_id: String,
    css_sha256: String,
    declarations: Vec<Value>,
}

thread_local! {
    static LOG: RefCell<Vec<Value>> = const { RefCell::new(Vec::new()) };
}

pub fn begin() {
    LOG.with(|log| log.borrow_mut().clear());
}

pub fn take() -> Vec<Value> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

fn note(entry: Value) {
    LOG.with(|log| log.borrow_mut().push(entry));
}

fn sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

fn fail(message: String) -> Result<Expansion, String> {
    note(json!({ "kind": "linked-execution", "error": message.clone() }));
    Err(message)
}

pub fn load(css: &str) -> Result<Expansion, String> {
    let script = std::env::var("CASCADE_PADDING_EXPAND")
        .map_err(|_| "CASCADE_PADDING_EXPAND is unset".to_string())?;
    let mut child = Command::new("node")
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("node expand: {error}"))?;
    child
        .stdin
        .as_mut()
        .ok_or("expand stdin")?
        .write_all(css.as_bytes())
        .map_err(|error| format!("expand write: {error}"))?;
    let output = child
        .wait_with_output()
        .map_err(|error| format!("expand wait: {error}"))?;
    if !output.status.success() {
        return fail(format!(
            "expand exited {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let parsed: Value = serde_json::from_slice(&output.stdout).map_err(|error| {
        format!(
            "expand json: {error}; stderr {}",
            String::from_utf8_lossy(&output.stderr)
        )
    })?;
    if parsed.get("lookupFile") != Some(&Value::Null) {
        return fail("expand reported a lookup file".into());
    }
    if parsed.get("packageName").and_then(Value::as_str) != Some("lightningcss")
        || parsed.get("version").and_then(Value::as_str) != Some("1.33.0")
        || parsed.get("transformCalls").and_then(Value::as_u64) != Some(1)
        || parsed.get("declarationsMatchVisitor").and_then(Value::as_bool) != Some(true)
    {
        return fail(format!("expand proof rejected: {parsed}"));
    }
    let binding = parsed.get("binding").cloned().unwrap_or(Value::Null);
    let binding_name = binding.get("name").and_then(Value::as_str).unwrap_or("");
    let binding_version = binding.get("version").and_then(Value::as_str).unwrap_or("");
    if !binding_name.starts_with("lightningcss-") || binding_version != "1.33.0" {
        return fail(format!("expand binding rejected: {binding}"));
    }
    let css_sha256 = sha256(css.as_bytes());
    if parsed.get("cssSha256").and_then(Value::as_str) != Some(css_sha256.as_str()) {
        return fail("expand hashed different CSS bytes".into());
    }
    let declarations = parsed
        .get("declarations")
        .and_then(Value::as_array)
        .cloned()
        .ok_or("expand declarations missing")?;
    let calls = parsed
        .get("declarationVisitorCalls")
        .and_then(Value::as_u64)
        .ok_or("expand visitor count missing")?;
    if calls != declarations.len() as u64 {
        return fail(format!(
            "declaration visitor calls {calls} != {}",
            declarations.len()
        ));
    }
    let execution_id = parsed
        .get("executionId")
        .and_then(Value::as_str)
        .ok_or("expand execution id missing")?
        .to_owned();
    note(json!({
        "kind": "linked-execution",
        "lookupFile": null,
        "executionId": execution_id.clone(),
        "packageName": "lightningcss",
        "version": "1.33.0",
        "license": parsed.get("license").and_then(Value::as_str),
        "binding": binding,
        "transformCalls": 1,
        "declarationVisitorCalls": calls,
        "ruleVisitorCalls": parsed.get("ruleVisitorCalls").cloned().unwrap_or(Value::Null),
        "declarationsMatchVisitor": true,
        "warningCount": parsed.get("warningCount").cloned().unwrap_or(Value::Null),
        "cssSha256": css_sha256.clone(),
        "cssBytes": css.len(),
        "declarations": declarations.clone(),
    }));
    Ok(Expansion {
        execution_id,
        css_sha256,
        declarations,
    })
}

fn declared_name(decl: &Value) -> Option<&str> {
    let property = decl.get("property")?.as_str()?;
    if property == "unparsed" {
        decl.pointer("/value/propertyId/property")
            .and_then(Value::as_str)
    } else if property == "custom" {
        None
    } else {
        Some(property)
    }
}

fn unit_of(name: &str) -> Option<LengthUnit> {
    Some(match name {
        "px" => LengthUnit::Px,
        "rem" => LengthUnit::Rem,
        "em" => LengthUnit::Em,
        "pt" => LengthUnit::Pt,
        _ => return None,
    })
}

struct Side {
    length: Option<V>,
    reason: String,
    raw: Value,
}

fn read_side(side: &Value) -> Side {
    let raw = side.clone();
    let Some(kind) = side.get("type").and_then(Value::as_str) else {
        return Side {
            length: None,
            reason: "missing-type".into(),
            raw,
        };
    };
    if kind != "length-percentage" {
        return Side {
            length: None,
            reason: format!("type-{kind}"),
            raw,
        };
    }
    let inner = side.get("value").cloned().unwrap_or(Value::Null);
    let inner_type = inner.get("type").and_then(Value::as_str).unwrap_or("");
    if inner_type == "percentage" {
        let Some(fraction) = inner.get("value").and_then(Value::as_f64) else {
            return Side {
                length: None,
                reason: "percentage-value".into(),
                raw,
            };
        };
        let value = fraction * 100.0;
        if !value.is_finite() || value < 0.0 {
            return Side {
                length: None,
                reason: "percentage-range".into(),
                raw,
            };
        }
        return Side {
            length: Some(V::Length {
                value,
                unit: LengthUnit::Percent,
            }),
            reason: "typed-length".into(),
            raw,
        };
    }
    if inner_type != "dimension" {
        return Side {
            length: None,
            reason: format!("inner-{inner_type}"),
            raw,
        };
    }
    let dim = inner.get("value").cloned().unwrap_or(Value::Null);
    let unit_name = dim.get("unit").and_then(Value::as_str).unwrap_or("");
    let Some(value) = dim.get("value").and_then(Value::as_f64) else {
        return Side {
            length: None,
            reason: "dimension-value".into(),
            raw,
        };
    };
    if !value.is_finite() {
        return Side {
            length: None,
            reason: "nonfinite".into(),
            raw,
        };
    }
    if value < 0.0 {
        return Side {
            length: None,
            reason: "negative-padding".into(),
            raw,
        };
    }
    let Some(unit) = unit_of(unit_name) else {
        return Side {
            length: None,
            reason: format!("unit-{unit_name}"),
            raw,
        };
    };
    Side {
        length: Some(V::Length { value, unit }),
        reason: "typed-length".into(),
        raw,
    }
}

fn property_name(property: P) -> Value {
    serde_json::to_value(property).unwrap_or(Value::Null)
}

fn length_json(value: &V) -> Value {
    match value {
        V::Length { value, unit } => json!({
            "kind": "length",
            "value": value,
            "unit": unit,
        }),
        _ => Value::Null,
    }
}

fn log_read(
    expansion: &Expansion,
    rule: &str,
    property: P,
    applied: bool,
    reason: &str,
    detail: Value,
) {
    note(json!({
        "kind": "sheet-read",
        "lookupFile": null,
        "executionId": expansion.execution_id,
        "cssSha256": expansion.css_sha256,
        "rule": rule,
        "property": property_name(property),
        "applied": applied,
        "reason": reason,
        "detail": detail,
    }));
}

fn one_declaration<'a>(expansion: &'a Expansion, name: &str) -> Result<&'a Value, String> {
    let matched: Vec<_> = expansion
        .declarations
        .iter()
        .filter(|decl| declared_name(decl) == Some(name))
        .collect();
    if matched.len() == 1 {
        Ok(matched[0])
    } else {
        Err(format!(
            "expected one {name} declaration from lightningcss, found {}",
            matched.len()
        ))
    }
}

fn adopt_side(side: Side, detail: &mut Value) -> (Option<V>, String) {
    detail["side"] = side.raw;
    detail["sideReason"] = Value::String(side.reason.clone());
    if let Some(length) = side.length.clone() {
        detail["length"] = length_json(&length);
        (Some(length), "typed-length".into())
    } else {
        (None, side.reason)
    }
}

pub fn decide(
    expansion: &Expansion,
    property: P,
    name: &str,
    horizontal_block: bool,
) -> Option<Option<V>> {
    if !matches!(
        name,
        "padding" | "padding-inline" | "padding-block" | "padding-left" | "padding-right"
    ) {
        return None;
    }
    let decl = match one_declaration(expansion, name) {
        Ok(decl) => decl.clone(),
        Err(error) => {
            log_read(
                expansion,
                name,
                property,
                false,
                "declaration-count",
                json!({ "error": error }),
            );
            return Some(None);
        }
    };
    let typed_property = decl.get("property").and_then(Value::as_str).unwrap_or("");
    let mut detail = json!({
        "typedProperty": typed_property,
        "horizontalBlock": horizontal_block,
        "important": decl.get("important").cloned().unwrap_or(Value::Null),
        "ruleLoc": decl.get("ruleLoc").cloned().unwrap_or(Value::Null),
    });
    if decl.get("important").and_then(Value::as_bool) == Some(true) {
        log_read(expansion, name, property, false, "important", detail);
        return Some(None);
    }
    if typed_property != name {
        detail["typed"] = decl.get("value").cloned().unwrap_or(Value::Null);
        log_read(expansion, name, property, false, "typed-unparsed", detail);
        return Some(None);
    }
    let value = decl.get("value").cloned().unwrap_or(Value::Null);
    let adopted = match name {
        "padding" => {
            // LTR: end is physical right and start is physical left.
            // Unequal left and right are still stored. Stock refuses that pair.
            let sides = [
                (P::PaddingTop, "top"),
                (P::PaddingEnd, "right"),
                (P::PaddingBottom, "bottom"),
                (P::PaddingStart, "left"),
            ];
            let read = sides.map(|(prop, key)| {
                (
                    prop,
                    value
                        .get(key)
                        .cloned()
                        .unwrap_or(Value::Null),
                )
            });
            let left = read_side(&read[3].1);
            let right = read_side(&read[1].1);
            let left_equals_right = match (&left.length, &right.length) {
                (Some(V::Length { value: a, unit: ua }), Some(V::Length { value: b, unit: ub })) => {
                    a == b && ua == ub
                }
                _ => false,
            };
            detail["leftEqualsRight"] = json!(left_equals_right);
            detail["physicalMap"] = json!("ltr-end-right-start-left");
            let Some((_, raw_side)) = read.iter().find(|(prop, _)| *prop == property) else {
                log_read(expansion, name, property, false, "property-not-in-shorthand", detail);
                return Some(None);
            };
            adopt_side(read_side(raw_side), &mut detail)
        }
        "padding-inline" => {
            let key = match property {
                P::PaddingStart => "inlineStart",
                P::PaddingEnd => "inlineEnd",
                _ => {
                    log_read(
                        expansion,
                        name,
                        property,
                        false,
                        "property-not-in-shorthand",
                        detail,
                    );
                    return Some(None);
                }
            };
            adopt_side(
                read_side(value.get(key).unwrap_or(&Value::Null)),
                &mut detail,
            )
        }
        "padding-block" => {
            if !horizontal_block {
                log_read(
                    expansion,
                    name,
                    property,
                    false,
                    "block-axis-not-horizontal",
                    detail,
                );
                return Some(None);
            }
            let key = match property {
                P::PaddingTop => "blockStart",
                P::PaddingBottom => "blockEnd",
                _ => {
                    log_read(
                        expansion,
                        name,
                        property,
                        false,
                        "property-not-in-shorthand",
                        detail,
                    );
                    return Some(None);
                }
            };
            adopt_side(
                read_side(value.get(key).unwrap_or(&Value::Null)),
                &mut detail,
            )
        }
        "padding-left" | "padding-right" => {
            // One physical longhand is not a direction-independent logical edge.
            let observed = read_side(&value);
            detail["observedReason"] = json!(observed.reason);
            detail["side"] = observed.raw;
            if let Some(length) = observed.length.as_ref() {
                detail["length"] = length_json(length);
            }
            log_read(
                expansion,
                name,
                property,
                false,
                "physical-logical-ambiguity",
                detail,
            );
            return Some(None);
        }
        _ => return None,
    };
    let (length, reason) = adopted;
    let applied = length.is_some();
    log_read(
        expansion,
        name,
        property,
        applied,
        if applied { "typed-length" } else { reason.as_str() },
        detail,
    );
    Some(length)
}
