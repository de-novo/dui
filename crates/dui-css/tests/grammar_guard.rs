//! Parse-time grammar validation guard against measured browser facts.
//!
//! The fixture rows are synthetic spec-style declarations whose `chrome` verdicts
//! were measured with `CSS.supports(property, value)` on the Chrome for Testing
//! build recorded in the fixture. Two invariants keep the cascade faithful:
//!
//! - a row Chrome accepts must never be `Invalid` here, because `Invalid` drops
//!   the declaration at parse time and the browser would have kept it;
//! - a row designed to be invalid (`invalid-control`) must never be `Valid`,
//!   because over-acceptance is how non-values like `#óEB83E2` once passed.

use serde_json::Value;

#[derive(Debug, PartialEq)]
enum Verdict {
    Valid,
    Invalid,
    Unknown,
}

fn verdict(property: &str, value: &str) -> Verdict {
    match dui_css::grammar::validate_value(property, value) {
        dui_css::grammar::GrammarVerdict::Valid => Verdict::Valid,
        dui_css::grammar::GrammarVerdict::Invalid => Verdict::Invalid,
        dui_css::grammar::GrammarVerdict::Unknown => Verdict::Unknown,
    }
}

#[test]
fn chrome_accepted_rows_are_never_invalid() {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/grammar-guard.v1.json"))
        .expect("guard fixture parses");
    let rows = fixture["rows"].as_array().expect("rows array");
    assert!(
        rows.len() >= 200,
        "the guard table must keep at least 200 rows, found {}",
        rows.len()
    );
    for cls in [
        "shorthand",
        "gradient",
        "color",
        "svg-paint",
        "svg-geometry",
        "legacy",
    ] {
        assert!(
            rows.iter().any(|row| row["cls"] == cls),
            "the guard table must cover {cls}"
        );
    }

    let mut false_invalid = Vec::new();
    let mut false_valid = Vec::new();
    let mut unknown = 0usize;
    for row in rows {
        let property = row["property"].as_str().expect("property");
        let value = row["value"].as_str().expect("value");
        let chrome = row["chrome"].as_bool().expect("chrome verdict");
        let control = row["cls"] == "invalid-control";
        match verdict(property, value) {
            Verdict::Invalid if chrome => {
                false_invalid.push(format!("{property}: {value}"));
            }
            Verdict::Valid if control => {
                false_valid.push(format!("{property}: {value}"));
            }
            Verdict::Unknown => unknown += 1,
            _ => {}
        }
    }
    assert!(
        false_invalid.is_empty(),
        "validator drops declarations Chrome accepts:\n{}",
        false_invalid.join("\n")
    );
    assert!(
        false_valid.is_empty(),
        "validator validates designed-invalid control rows:\n{}",
        false_valid.join("\n")
    );
    eprintln!("guard rows: {}, leniency (unknown): {unknown}", rows.len());
}
