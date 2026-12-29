//! Every audit case of the retired TypeScript suite, with the report it produced.

use super::*;

const CASES: &str = include_str!("tests/cases.json");

fn case_options(args: &Value) -> Options {
    let args: Vec<_> = items(args).iter().map(js::text).collect();
    Options::parse(&args).expect("the arguments of a case")
}

/// Run the command on files, as the retired suite did.
fn command(model: &str, chrome: &str, rest: &[String]) -> (u8, String, Value) {
    let stage = tempfile::tempdir().expect("temporary directory");
    let path = |name: &str| stage.path().join(name).to_str().expect("path").to_owned();
    fs::write(path("model.json"), model).expect("written");
    fs::write(path("chrome.json"), chrome).expect("written");
    let mut args = Vec::new();
    for name in ["model", "chrome", "out"] {
        args.extend([format!("--{name}"), path(&format!("{name}.json"))]);
    }
    args.extend_from_slice(rest);
    let mut printed = Vec::new();
    let code = run(&args, &mut printed).expect("a finished audit");
    let mut report = read_json(&path("out.json")).expect("a written report");
    for name in ["model", "chrome"] {
        assert_eq!(report[name], path(&format!("{name}.json")));
        report[name] = format!("{name}.json").into();
    }
    (code, String::from_utf8(printed).expect("text"), report)
}

#[test]
fn recorded_cases_keep_their_report_text_and_exit_code() {
    let cases: Value = serde_json::from_str(CASES).expect("recorded cases");
    assert_eq!(items(&cases).len(), 35);
    for case in items(&cases) {
        let name = &case["name"];
        // The recorded arguments start with the two file names.
        let rest: Vec<_> = items(&case["args"]).iter().skip(4).map(js::text).collect();
        let [model, chrome] = ["model", "chrome"].map(|side| case[side].to_string());
        let (code, text, report) = command(&model, &chrome, &rest);
        for (field, value) in case["report"].as_object().into_iter().flatten() {
            assert_eq!(&report[field], value, "{name}: {field}");
        }
        let fields = |value: &Value| value.as_object().map(Map::len);
        assert_eq!(fields(&report), fields(&case["report"]), "{name}");
        assert_eq!(text.trim_end(), case["text"], "{name}");
        assert_eq!(code == 1, case["failed"] == true, "{name}");
    }
}

#[test]
fn half_an_emoji_does_not_stop_the_audit() {
    let model = r#"{"components":[{"id":"c", "root":{"kind":"element", "tag":"body"}}]}"#;
    let chrome = r#"{"elements":[{"index":0, "tag":"body", "xpath":"/html[1]/body[1]",
        "rendered":true, "text":{"own":"\ud83d"}, "computed":{"textAlign":"\ud83d"}}]}"#;
    let (code, _, report) = command(model, chrome, &["--component".into(), "c".into()]);
    assert_eq!(code, 0);
    assert_eq!(report["rows"][0]["chrome"], "\u{fffd}");
    for (text, expected) in [
        (r"\ud83d\ude00 \ude00\ud83d", r"\ud83d\ude00 \uFFFD\uFFFD"),
        (
            r"\\ud83d \u0041 \ud83d\u0041",
            r"\\ud83d \u0041 \uFFFD\u0041",
        ),
        (r"\ud83d😀한\n", r"\uFFFD😀한\n"),
        ("\\", "\\"),
    ] {
        assert_eq!(replace_lone_surrogates(text), expected);
    }
}

#[test]
fn wrong_usage_exits_with_two() {
    let mut printed = Vec::new();
    assert_eq!(run(&[], &mut printed).ok(), Some(2));
    assert!(printed.is_empty());
}

#[test]
fn arguments_are_complete_and_known() {
    let parse =
        |args: &str| Options::parse(&js::words(args).map(str::to_owned).collect::<Vec<_>>());
    let base = "--model m --component c --chrome d";
    assert!(parse(base).is_some_and(|options| options.mode == Mode::Identity));
    let order = parse(&format!("{base} --alignment order --fail-on-wrong --out o"));
    assert!(order.is_some_and(|options| options.mode == Mode::Order && options.fail_on_wrong));
    let empty = |value: &str| {
        let args = [
            "--model",
            value,
            "--component",
            "c",
            "--chrome",
            "d",
            "--out",
            "",
        ];
        Options::parse(&args.map(str::to_owned))
    };
    assert!(empty("").is_none());
    assert!(empty("m").is_some_and(|options| options.out.is_none()));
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
