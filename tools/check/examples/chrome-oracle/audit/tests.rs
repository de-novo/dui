//! Every audit case of the retired TypeScript suite, with the report it produced.

use super::*;

const CASES: &str = include_str!("tests/cases.json");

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
    let model = r#"{"components":[{"id":"c", "root":{"kind":"element", "tag":"body",
        "props":{"data-dui-control-value":"\ufffd"}}}]}"#;
    let chrome = r#"{"elements":[{"index":0, "tag":"body", "xpath":"/html[1]/body[1]",
        "rendered":true, "control":{"value":"\ud83d"}, "text":{"own":"\ud83d"}, "computed":{"textAlign":"\ud83d"}}]}"#;
    let (code, _, report) = command(model, chrome, &["--component".into(), "c".into()]);
    assert_eq!(code, 0);
    assert_eq!(report["rows"][0]["chrome"], "\u{fffd}");
    assert_eq!(report["rows"][1]["outcome"], "match");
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
        &format!("{base} --out"),
        &format!("{base} extra"),
    ] {
        assert!(parse(wrong).is_none(), "{wrong}");
    }
}

#[test]
fn inputs_that_hold_nothing_to_compare_are_errors() {
    let stage = tempfile::tempdir().expect("temporary directory");
    let path = |name: &str| stage.path().join(name).to_str().expect("path").to_owned();
    let [model, chrome] = ["model.json", "chrome.json"].map(path);
    let good =
        r#"{"components":[{"id":"c", "root":{"kind":"element", "tag":"p"}}, {"id":"empty"}]}"#;
    let attempt = |model_text: &str, chrome_text: &str, component: &str, out: &str| {
        fs::write(&model, model_text).expect("written");
        fs::write(&chrome, chrome_text).expect("written");
        let args = [
            "--model",
            &model,
            "--component",
            component,
            "--chrome",
            &chrome,
            "--out",
            out,
        ];
        let mut printed = Vec::new();
        let result = run(&args.map(str::to_owned), &mut printed);
        (
            result.map_err(|error| error.to_string()),
            printed.is_empty(),
        )
    };
    assert_eq!(attempt(good, "{}", "c", ""), (Ok(0), false));
    for (model_text, chrome_text, component, error) in [
        (good, "null", "c", format!("{chrome}: not a JSON object")),
        ("[]", "{}", "c", format!("{model}: not a JSON object")),
        (
            good,
            r#"{"elements":{}}"#,
            "c",
            format!("{chrome}: elements is not a list"),
        ),
        (good, "{}", "other", "component not found: other".to_owned()),
        (
            good,
            "{}",
            "empty",
            "component without a root: empty".to_owned(),
        ),
        (
            good,
            "{} x",
            "c",
            format!("{chrome}: trailing characters at line 1 column 4"),
        ),
    ] {
        assert_eq!(
            attempt(model_text, chrome_text, component, ""),
            (Err(error), true)
        );
    }
    // The result is printed before its file is written.
    let out = path("absent/report.json");
    let (result, silent) = attempt(good, "{}", "c", &out);
    assert!(result.is_err_and(|error| error.starts_with(&out)) && !silent);
    fs::remove_file(&model).expect("removed");
    assert!(read_json(&model).is_err_and(|error| error.to_string().starts_with(&model)));
}

#[test]
fn malformed_entries_are_skipped_and_the_rest_is_compared() {
    let model = r#"{"diagnostics":[null], "components":[{"id":"c", "root":{
        "kind":"element", "tag":"body", "children":[null], "style":[null, {"value":1},
        {"property":"opacity", "value":{"kind":"number", "value":1}}]}}]}"#;
    let chrome = r#"{"elements":[null, {"index":null, "tag":"body", "xpath":"/html[1]/body[1]",
        "rendered":true, "computed":{"opacity":"0.5", "display":7}}]}"#;
    let (code, _, report) = command(
        model,
        chrome,
        &["--component", "c", "--fail-on-wrong"].map(str::to_owned),
    );
    assert_eq!((code, &report["counts"]["wrong"]), (1, &json!(1)));
    // Repeated indexes do not make an element its own ancestor.
    let nested = r#"{"elements":[{"index":1, "tag":"html", "xpath":"/html[1]"},
        {"index":2, "tag":"body", "xpath":"/html[1]/body[1]", "rendered":true, "computed":{}},
        {"index":1, "tag":"p", "xpath":"/html[1]/body[1]/p[1]", "rendered":true, "computed":{}}]}"#;
    let (code, _, report) = command(model, nested, &["--component", "c"].map(str::to_owned));
    assert_eq!((code, &report["alignment"]["paired"]), (0, &json!(1)));
}

#[test]
fn bytes_that_are_no_text_read_as_replacement_characters() {
    let file = tempfile::NamedTempFile::new().expect("temporary file");
    fs::write(file.path(), b"{\"a\":\"\xff\"}").expect("written");
    let value = read_json(file.path().to_str().expect("path")).expect("parsed");
    assert_eq!(value["a"], "\u{fffd}");
}

#[test]
fn a_deep_document_is_read_whole() {
    let file = tempfile::NamedTempFile::new().expect("temporary file");
    let depth = 400;
    let text = r#"{"a":"#.repeat(depth) + "0" + &"}".repeat(depth);
    fs::write(file.path(), text).expect("written");
    let mut value = &read_json(file.path().to_str().expect("path")).expect("parsed");
    let mut levels = 0;
    while let Some(inner) = value.get("a") {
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
