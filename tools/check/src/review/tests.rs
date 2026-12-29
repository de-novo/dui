use super::review;
use serde_json::{Value, json};

const EXAMPLE: &str = include_str!("../../tests/review.jsonl");

fn changed(edit: impl FnOnce(&mut [Value])) -> String {
    let mut rows: Vec<Value> = EXAMPLE
        .lines()
        .map(|s| serde_json::from_str(s).expect("fixture row"))
        .collect();
    edit(&mut rows);
    rows.iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n")
}

fn rejects(reason: &str, edit: impl FnOnce(&mut [Value])) {
    let data = changed(edit);
    let result = review(data.as_bytes()).err().expect("invalid review");
    assert!(result.to_string().contains(reason), "{result}");
}

#[test]
fn counts_sources_independently_without_exposing_their_contents() {
    let report = review(EXAMPLE.as_bytes()).expect("synthetic survey");
    let result = serde_json::to_value(&report).expect("report");
    let a = &result["platforms"]["A"];
    let b = &result["platforms"]["B"];
    assert_eq!(
        a["counts"],
        json!({"declarations":2,"paths":3,"properties":1,"cases":2})
    );
    assert_eq!(a["casesInClosedDomains"], 2);
    assert_eq!(b["casesInClosedDomains"], 0);
    assert_eq!(b["pendingDomains"], 1);
    for platform in [a, b] {
        assert_eq!(platform["decisions"], json!({"both":1}));
        assert_eq!(platform["supportDenominator"], Value::Null);
        assert_eq!(platform["valueDenominator"], Value::Null);
    }
    assert_eq!(result["decisions"], json!({"both":1,"none":1}));
    assert_eq!(result["unattributedGroups"], json!({"native":1}));
    assert_eq!(result["migrationDenominator"], Value::Null);
    let text = result.to_string();
    for private in [
        "label.ink",
        "A#1",
        "baseline#1",
        "resolve-ink",
        "Controls glyph",
    ] {
        assert!(!text.contains(private));
    }
}

#[test]
fn rejects_double_counting_even_when_totals_balance() {
    rejects("duplicate declaration", |r| r[2]["id"] = json!("label.ink"));
    rejects("duplicate path", |r| {
        r[2]["paths"] = json!(["label.ink.set"])
    });
    rejects("duplicate case", |r| {
        r[1]["property"]["cases"] = json!(["x", "x"])
    });
    rejects("duplicate decision", |r| r[5]["id"] = json!("resolve-ink"));
    rejects("duplicate consumer", |r| {
        r[4]["targets"] = json!(["A", "A"])
    });
}

#[test]
fn rejects_mislinked_or_unexplained_records() {
    rejects("absent from the review header", |r| {
        r[2]["platform"] = json!("C")
    });
    rejects("absent from the review header", |r| {
        r[4]["targets"] = json!(["C"])
    });
    rejects("named consumers", |r| r[5]["targets"] = json!(["B"]));
    rejects("named consumers", |r| r[4]["targets"] = json!([]));
    rejects("missing classification reason", |r| {
        r[2]["reason"] = json!(" ")
    });
    rejects("classification evidence", |r| r[2]["evidence"] = json!(""));
    rejects("access path", |r| r[2]["paths"] = json!([]));
    rejects("property evidence", |r| {
        r[1]["property"]["evidence"] = json!("")
    });
    rejects("location", |r| r[4]["source"] = json!(""));
}

#[test]
fn keeps_missing_work_visible_and_separate_from_commands() {
    for state in ["partial", "open", "missing-inventory", "no-value"] {
        let input = changed(|r| {
            r[0]["scopes"][1]["expected"]["cases"] = json!(0);
            r[3]["property"]["state"] = json!(state);
            r[3]["property"]["cases"] = json!([]);
        });
        let result = review(input.as_bytes()).expect("empty value set");
        let b = &result.platforms["B"];
        assert_eq!(b.pending_without_cases, usize::from(state != "no-value"));
        assert_eq!(b.pending_domains, b.pending_without_cases);
        assert_eq!(b.cases_in_closed_domains, 0);
    }
}

#[test]
fn rejects_contradictory_domain_evidence_and_support_claims() {
    rejects("only appearance", |r| r[1]["role"] = json!("indirect"));
    rejects("without a value case", |r| {
        r[1]["property"]["cases"] = json!([])
    });
    for state in ["no-value", "open", "missing-inventory"] {
        rejects("listed cases", |r| r[1]["property"]["state"] = json!(state));
    }
    rejects("unknown field", |r| r[1]["supported"] = json!(true));
    rejects("unknown field", |r| r[4]["migrated"] = json!(true));
}

#[test]
fn rejects_incomplete_or_changed_scope() {
    rejects("format 1", |r| r[0]["format"] = json!(2));
    rejects("duplicate platform", |r| {
        r[0]["scopes"][1]["platform"] = json!("A")
    });
    rejects("scope limitations", |r| {
        r[0]["scopes"][1]["limits"] = json!("")
    });
    for key in ["declarations", "paths", "properties", "cases"] {
        rejects("expected Counts", |r| {
            r[0]["scopes"][0]["expected"][key] = json!(40)
        });
    }
    rejects("expected 3 decisions", |r| r[0]["decisions"] = json!(3));
    assert!(review("".as_bytes()).is_err());
    assert!(
        review(
            EXAMPLE
                .trim_end()
                .rsplit_once('\n')
                .expect("last row")
                .0
                .as_bytes()
        )
        .is_err()
    );
    assert!(review(format!("{EXAMPLE}{{").as_bytes()).is_err());
}
