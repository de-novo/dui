//! Every audit case of the retired TypeScript suite, with the report it produced.

use super::*;

const CASES: &str = include_str!("tests/cases.json");

fn case_options(args: &Value) -> Options {
    let args: Vec<_> = items(args).iter().map(js::text).collect();
    Options::parse(&args).expect("the arguments of a case")
}

#[test]
fn recorded_cases_keep_their_report_text_and_exit_code() {
    let cases: Value = serde_json::from_str(CASES).expect("recorded cases");
    for case in items(&cases) {
        let name = &case["name"];
        let options = case_options(&case["args"]);
        let outcome = audit(&case["model"], &case["chrome"], &options).expect("a report");
        let expected = &case["report"];
        for (field, value) in expected.as_object().into_iter().flatten() {
            assert_eq!(&outcome.report[field], value, "{name}: {field}");
        }
        let fields = |value: &Value| value.as_object().map(Map::len);
        assert_eq!(fields(&outcome.report), fields(expected), "{name}");
        assert_eq!(outcome.text, case["text"], "{name}");
        let failed = options.fail_on_wrong && outcome.wrong;
        assert_eq!(failed, case["failed"] == true, "{name}");
    }
}

#[test]
fn arguments_are_complete_and_known() {
    let parse =
        |args: &str| Options::parse(&js::words(args).map(str::to_owned).collect::<Vec<_>>());
    let base = "--model m --component c --chrome d";
    assert!(parse(base).is_some_and(|options| options.mode == Mode::Identity));
    let order = parse(&format!("{base} --alignment order --fail-on-wrong --out o"));
    assert!(order.is_some_and(|options| options.mode == Mode::Order && options.fail_on_wrong));
    for wrong in [
        "--model m --component c",
        "--model m --component c --chrome",
        &format!("{base} --alignment other"),
        &format!("{base} --unknown x"),
        &format!("{base} extra"),
    ] {
        assert!(parse(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn an_absent_component_is_an_error() {
    let options = case_options(&json!([
        "--model",
        "m",
        "--component",
        "c",
        "--chrome",
        "d"
    ]));
    let error = audit(&json!({"components":[]}), &Value::Null, &options)
        .err()
        .map(|error| error.to_string());
    assert_eq!(error.as_deref(), Some("component not found: c"));
}

#[test]
fn a_deep_document_is_read_whole() {
    let file = tempfile::NamedTempFile::new().expect("temporary file");
    let depth = 400;
    fs::write(file.path(), "[".repeat(depth) + &"]".repeat(depth)).expect("written");
    let mut value = &read_json(file.path().to_str().expect("path")).expect("parsed");
    let mut levels = 1;
    while let Some(inner) = value.get(0) {
        value = inner;
        levels += 1;
    }
    assert_eq!(levels, depth);
}

/// The page marks the same screens as unverified.
#[test]
fn unverified_codes_are_those_of_the_web_renderer() {
    let source =
        include_str!("../../../../../adapters/render-web/src/browser/unverified-executions.ts");
    let list = source
        .split_once("UNVERIFIED_EXECUTIONS = [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(list, _)| list)
        .expect("the code list");
    let codes: Vec<_> = list.split('"').skip(1).step_by(2).collect();
    let known: Vec<_> = UNVERIFIED.iter().map(|known| known.code).collect();
    assert_eq!(known, codes);
}
