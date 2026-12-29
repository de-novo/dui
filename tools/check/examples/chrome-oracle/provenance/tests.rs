use super::*;

const COMPONENT: &str = "test#Root";
const NOW: i64 = 1_735_689_600_000;

fn options() -> Options {
    Options {
        model_build: Some("ab".repeat(32)),
        chrome_build: Some("AB".repeat(32)),
        model_width: Some("390".to_owned()),
        model_height: Some("844".to_owned()),
    }
}

fn screen() -> Value {
    json!({"id":"screen", "component":COMPONENT, "route":"/items"})
}

fn model() -> Value {
    json!({
        "screens":[screen()],
        "executedDocument":{
            "url":"https://model.invalid/items",
            "time":{"selection":{
                "kind":"settle", "id":"settle", "timeMs":500, "afterSettleMs":0,
                "provenance":"time:settle",
            }},
        },
    })
}

fn chrome() -> Value {
    json!({
        "url":"https://reference.invalid/items",
        "viewport":{"width":390, "height":844},
        "settle":{"settled":true},
    })
}

fn with(mut value: Value, changes: Value) -> Value {
    for (name, change) in changes.as_object().expect("changes") {
        value[name] = change.clone();
    }
    value
}

fn compare(model: &Value, chrome: &Value) -> Provenance {
    Provenance::compare(model, COMPONENT, chrome, &options())
}

#[test]
fn every_conflict_is_kept_beside_the_missing_fields() {
    let initial = json!({
        "screens":[screen()],
        "documentStyle":{"styleEvidence":[{"screen":"screen", "observed":["unproven-script"]}]},
    });
    let result = compare(&initial, &chrome());
    assert_eq!(
        (result.status, result.exploratory()),
        ("inconsistent", true)
    );
    assert_eq!(result.conflicts, ["phase"]);
    assert_eq!(result.model["phase"], "initial");
    assert_eq!(result.chrome["phase"], "settled");

    let redirected = with(
        chrome(),
        json!({"url":"https://reference.invalid/login", "viewport":{"width":1440}}),
    );
    let result = compare(&model(), &redirected);
    assert_eq!(result.conflicts, ["route", "width"]);
    assert_eq!(result.missing, ["chrome.height"]);
    assert_eq!(result.status, "inconsistent");

    let private = json!({"url":"https://reference.invalid/items#private-value"});
    let result = compare(&model(), &with(chrome(), private));
    assert_eq!(result.conflicts, ["route"]);
    assert!(!result.report().to_string().contains("private-value"));
}

#[test]
fn ambiguous_or_malformed_evidence_cannot_certify_a_match() {
    let ambiguous = json!({
        "screens":[screen(), with(screen(), json!({"route":"/other"}))],
        "files":[{"path":"same.html"}],
    });
    let result = Provenance::compare(
        &ambiguous,
        COMPONENT,
        &with(
            chrome(),
            json!({"url":"same.html", "settle":{"settled":false}}),
        ),
        &Options {
            model_build: Some("same.html".to_owned()),
            model_width: Some("0".to_owned()),
            ..options()
        },
    );
    assert_eq!(result.status, "insufficient");
    assert_eq!(
        result.missing,
        [
            "model.buildSha256",
            "model.route",
            "chrome.route",
            "model.width",
            "model.phase"
        ]
    );
    assert_eq!(result.chrome["phase"], "unsettled");

    let mut combined = with(
        model(),
        json!({"diagnostics":[{"code":"browserless-execution"}]}),
    );
    combined["executedDocument"]["time"] = json!({});
    assert_eq!(compare(&combined, &chrome()).missing, ["model.phase"]);

    let failed = with(chrome(), json!({"settle":{"settled":false}}));
    assert_eq!(compare(&model(), &failed).conflicts, ["phase"]);
}

#[test]
fn unsettled_later_and_initial_documents_stay_distinct() {
    let unsettled = with(
        model(),
        json!({"diagnostics":[{"code":"never-settled-time-dependent"}]}),
    );
    let failed = with(chrome(), json!({"settle":{"settled":false}}));
    let result = compare(&unsettled, &failed);
    assert_eq!(
        (result.status, result.exploratory()),
        ("insufficient", true)
    );
    assert_eq!(result.missing, ["model.settle", "chrome.settle"]);

    let mut later = model();
    later["executedDocument"]["time"]["selection"] =
        json!({"kind":"time", "timeMs":600, "afterSettleMs":100, "provenance":"time:t600"});
    let result = compare(&later, &chrome());
    assert_eq!(result.model["phase"], "post-settle");
    assert_eq!(result.conflicts, ["phase"]);

    let html = json!({
        "screens":[screen()],
        "files":[{"path":"document", "language":"html"}],
        "components":[{"id":COMPONENT, "root":{"tag":"html", "location":{"file":"document"}}}],
    });
    let result = compare(&html, &chrome());
    assert_eq!(result.model["phase"], "initial");
    assert_eq!(result.conflicts, ["phase"]);
}

#[test]
fn animation_timing_is_recorded_without_names() {
    let metrics = json!({
        "mode":"finish-finite-hold-infinite-at-zero", "finishedTransitions":1,
        "finishedAnimations":2, "heldAtStart":3, "failed":1, "running":0,
    });
    let read = |animations: Value| {
        let settle = json!({"settle":{"settled":true, "styleAnimations":animations}});
        compare(&model(), &with(chrome(), settle)).report()
    };
    let without = compare(&model(), &chrome()).report();
    let mut expected = without.clone();
    expected["chrome"]["styleAnimations"] = metrics.clone();
    let named = json!({"unresolved":[{"animationName":"private"}]});
    assert_eq!(read(with(metrics.clone(), named)), expected);
    for bad in [
        Value::Null,
        json!({}),
        with(metrics.clone(), json!({"mode":"other"})),
        with(metrics.clone(), json!({"running":-1})),
        with(metrics, json!({"failed":0.5})),
    ] {
        assert_eq!(read(bad), without);
    }
}

#[test]
fn seeded_mismatched_and_legacy_references_are_distinguished() {
    let recorded = |now: i64, seed: u32, locale: &str, timezone: &str| {
        json!({
            "schemaVersion":1, "fixedNow":now, "seed":seed, "locale":locale, "timezone":timezone,
        })
    };
    let mut model = model();
    model["executedDocument"]["determinism"] = with(
        recorded(NOW, 7, "en-US", "UTC"),
        json!({"clockReads":2, "randomReads":4}),
    );
    let seeded = |inputs: Value| with(chrome(), json!({"determinism":inputs}));

    let matched = compare(&model, &seeded(recorded(NOW, 7, "EN-us", "utc")));
    assert_eq!(
        (matched.status, matched.determinism.status),
        ("matched", "matched")
    );
    assert!(matched.conflicts.is_empty() && !matched.determinism.legacy());
    assert_eq!(matched.summary(), "provenance matched; determinism matched");

    let mismatched = compare(
        &model,
        &seeded(recorded(NOW + 1000, 42, "ko-KR", "Asia/Seoul")),
    );
    assert_eq!(mismatched.status, "inconsistent");
    assert_eq!(mismatched.determinism.status, "mismatched");
    assert_eq!(
        mismatched.conflicts,
        [
            "determinism.fixedNow",
            "determinism.seed",
            "determinism.locale",
            "determinism.timezone"
        ]
    );

    let legacy = compare(&model, &chrome());
    assert_eq!(legacy.determinism.status, "legacy-unseeded");
    assert!(legacy.summary().contains("reference legacy/unseeded"));
}

#[test]
fn routes_are_spelled_as_the_url_standard_serializes_them() {
    for (url, expected) in [
        ("http://h", "/"),
        ("http://h/a^b`{c}/한", "/a%5Eb%60%7Bc%7D/%ED%95%9C"),
        ("http://h/a/../b/./c//d", "/b/c//d"),
        ("http://h/?#", "/"),
    ] {
        assert_eq!(page_route(&json!(url)), Some(json!(expected)), "{url}");
    }
    assert_eq!(page_route(&json!("file:///a")), None);
}
