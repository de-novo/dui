use dui_core::html_tokenizer::{
    HtmlTokenizer, HtmlTokenizerState, HtmlTokenizerToken, HtmlTokenizerTokenKind,
};
use serde_json::{Map, Value, json};
use std::{fs, path::Path};

const LONE_SURROGATE_REASON: &str = "the input stream contains lone surrogate code points, which Rust UTF-8 strings cannot represent";
const UNREPRESENTABLE_TESTS: &[(&str, usize, &str)] = &[
    ("unicodeCharsProblematic.test", 0, LONE_SURROGATE_REASON),
    ("unicodeCharsProblematic.test", 1, LONE_SURROGATE_REASON),
    ("unicodeCharsProblematic.test", 2, LONE_SURROGATE_REASON),
    ("unicodeCharsProblematic.test", 3, LONE_SURROGATE_REASON),
];

fn state(name: &str) -> HtmlTokenizerState {
    match name {
        "Data state" => HtmlTokenizerState::Data,
        "PLAINTEXT state" => HtmlTokenizerState::Plaintext,
        "RCDATA state" => HtmlTokenizerState::Rcdata,
        "RAWTEXT state" => HtmlTokenizerState::Rawtext,
        "Script data state" => HtmlTokenizerState::ScriptData,
        "CDATA section state" => HtmlTokenizerState::CdataSection,
        other => panic!("unknown initial state {other}"),
    }
}

fn double_unescape(value: &str) -> Result<String, String> {
    let mut out = String::new();
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' || chars.peek() != Some(&'u') {
            out.push(ch);
            continue;
        }
        chars.next();
        let mut digits = String::new();
        for _ in 0..4 {
            let Some(digit) = chars.next() else {
                return Err("truncated unicode escape".into());
            };
            digits.push(digit);
        }
        let code = u32::from_str_radix(&digits, 16).map_err(|error| error.to_string())?;
        let Some(decoded) = char::from_u32(code) else {
            return Err(format!("lone surrogate or invalid scalar U+{code:04X}"));
        };
        out.push(decoded);
    }
    Ok(out)
}

fn double_unescape_value(value: &Value) -> Result<Value, String> {
    Ok(match value {
        Value::String(text) => Value::String(double_unescape(text)?),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(double_unescape_value)
                .collect::<Result<Vec<_>, _>>()?,
        ),
        Value::Object(items) => {
            let mut mapped = Map::new();
            for (key, value) in items {
                mapped.insert(key.clone(), double_unescape_value(value)?);
            }
            Value::Object(mapped)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
    })
}

fn actual_json(tokens: Vec<HtmlTokenizerToken>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut pending_characters = String::new();
    let flush_characters = |out: &mut Vec<Value>, pending: &mut String| {
        if !pending.is_empty() {
            out.push(json!(["Character", std::mem::take(pending)]));
        }
    };
    for token in tokens {
        match token.kind {
            HtmlTokenizerTokenKind::Character(text) => {
                pending_characters.push_str(&text);
            }
            HtmlTokenizerTokenKind::StartTag {
                name,
                attrs,
                self_closing,
            } => {
                flush_characters(&mut out, &mut pending_characters);
                let mut object = Map::new();
                for attr in attrs {
                    object.insert(attr.name, Value::String(attr.value));
                }
                let mut token_json = json!(["StartTag", name, Value::Object(object)]);
                if self_closing && let Some(array) = token_json.as_array_mut() {
                    array.push(Value::Bool(true));
                }
                out.push(token_json);
            }
            HtmlTokenizerTokenKind::EndTag { name } => {
                flush_characters(&mut out, &mut pending_characters);
                out.push(json!(["EndTag", name]));
            }
            HtmlTokenizerTokenKind::Comment(data) => {
                flush_characters(&mut out, &mut pending_characters);
                out.push(json!(["Comment", data]));
            }
            HtmlTokenizerTokenKind::Doctype {
                name,
                public_id,
                system_id,
                force_quirks,
            } => {
                flush_characters(&mut out, &mut pending_characters);
                out.push(json!([
                    "DOCTYPE",
                    name,
                    public_id,
                    system_id,
                    !force_quirks
                ]));
            }
            HtmlTokenizerTokenKind::ProcessingInstruction { target, data } => {
                flush_characters(&mut out, &mut pending_characters);
                out.push(json!(["ProcessingInstruction", target, data]));
            }
        }
    }
    flush_characters(&mut out, &mut pending_characters);
    out
}

fn tokenize(
    input: &str,
    initial: HtmlTokenizerState,
    last_start_tag: Option<&str>,
) -> (Vec<Value>, Vec<String>) {
    let mut tokenizer = HtmlTokenizer::with_state(input, initial, last_start_tag);
    let mut tokens = Vec::new();
    while let Some(token) = tokenizer.next_token() {
        tokens.push(token);
    }
    let errors = tokenizer
        .errors()
        .iter()
        .map(|error| error.code.to_owned())
        .collect();
    (actual_json(tokens), errors)
}

/// Compare serialized output tokens and ordered parse-error codes. Diagnostic positions are
/// outside this harness's contract; the tokenizer stores byte positions internally for recovery
/// decisions.
#[test]
fn html5lib_tokenizer_suite_output_tokens_and_error_codes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/html5lib-tokenizer");
    let mut files = fs::read_dir(&root)
        .expect("read html5lib tokenizer directory")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".test"))
        .collect::<Vec<_>>();
    files.sort();

    let mut total = 0usize;
    let mut passed = 0usize;
    let mut failures = Vec::new();
    for file in files {
        let path = root.join(&file);
        let source = fs::read_to_string(&path).expect("read tokenizer test");
        let data: Value = serde_json::from_str(&source).expect("parse tokenizer test JSON");
        let Some(tests) = data.get("tests").and_then(Value::as_array) else {
            continue;
        };
        for (test_index, test) in tests.iter().enumerate() {
            if UNREPRESENTABLE_TESTS
                .iter()
                .any(|(unsupported, index, _)| *unsupported == file && *index == test_index)
            {
                continue;
            }
            let description = test
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("<no description>");
            let input = test.get("input").and_then(Value::as_str).expect("input");
            let output = test.get("output").cloned().expect("output");
            let double_escaped = test
                .get("doubleEscaped")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let decoded_input = if double_escaped {
                match double_unescape(input) {
                    Ok(input) => input,
                    Err(error) => {
                        failures.push(format!(
                            "{file}#{test_index} {description}: unsupported input escape: {error}"
                        ));
                        continue;
                    }
                }
            } else {
                input.to_owned()
            };
            let decoded_output = if double_escaped {
                match double_unescape_value(&output) {
                    Ok(output) => output,
                    Err(error) => {
                        failures.push(format!(
                            "{file}#{test_index} {description}: unsupported output escape: {error}"
                        ));
                        continue;
                    }
                }
            } else {
                output
            };
            let expected = decoded_output.as_array().expect("output array");
            let expected_error_codes = test
                .get("errors")
                .and_then(Value::as_array)
                .map(|errors| {
                    errors
                        .iter()
                        .map(|error| {
                            error
                                .get("code")
                                .and_then(Value::as_str)
                                .expect("error code")
                                .to_owned()
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let initial_states = test
                .get("initialStates")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_else(|| vec![Value::String("Data state".into())]);
            let last_start_tag = test.get("lastStartTag").and_then(Value::as_str);
            for initial in initial_states {
                let Some(initial_name) = initial.as_str() else {
                    continue;
                };
                total += 1;
                let (actual, actual_error_codes) =
                    tokenize(&decoded_input, state(initial_name), last_start_tag);
                if &actual == expected && actual_error_codes == expected_error_codes {
                    passed += 1;
                } else if failures.len() < 80 {
                    failures.push(format!(
                        "{file}#{test_index} {description} [{initial_name}]\n  input:    {decoded_input:?}\n  expected: {expected:?}\n  actual:   {actual:?}\n  expected errors: {expected_error_codes:?}\n  actual errors:   {actual_error_codes:?}"
                    ));
                }
            }
        }
    }

    let unsupported = UNREPRESENTABLE_TESTS.len();
    eprintln!(
        "html5lib tokenizer output/error-code pass rate: {passed}/{total} ({:.2}%; {unsupported} tests in explicitly unrepresentable cases)",
        (passed as f64) * 100.0 / (total.max(1) as f64)
    );
    for (file, index, reason) in UNREPRESENTABLE_TESTS {
        eprintln!("explicitly unsupported: {file}#{index}: {reason}");
    }
    if !failures.is_empty() {
        panic!(
            "html5lib tokenizer failures (showing at most 80):\n{}",
            failures.join("\n\n")
        );
    }
}
