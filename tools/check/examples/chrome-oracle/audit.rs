//! Compares resolved style values of an expanded model with a Chrome computed-style dump.
//!
//! The default `identity` alignment pairs elements by stable evidence (tag, id, classes,
//! attributes, text, depth, and static-document xpath) and reports pairing quality.
//! `--alignment order` keeps the historical document-order pairing for comparison. Rows with
//! outcome `missing` name audited properties for which Chrome has a non-default computed value
//! while the expanded model has no active declaration. Missing rows with a matching built-CSS
//! rule for that property are reported separately as `dropped`: extraction or candidate
//! attachment lost a rule that should have competed.

pub(crate) mod color;
pub(crate) mod compare;
mod fill;
mod rows;
mod selector;
pub(crate) mod style;
pub(crate) mod unverified;
mod value;
mod visibility;

use crate::{
    Result,
    alignment::{Mode, Pair, collect_model},
    determinism::Reference,
    js::{self, items},
    provenance::{self, Provenance},
};
use rows::{Audit, Row};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{collections::BTreeSet, fmt::Write, fs, io};
use style::Screen;
use unverified::UNVERIFIED;

struct Options {
    model: String,
    component: String,
    chrome: String,
    out: Option<String>,
    mode: Mode,
    fail_on_wrong: bool,
    provenance: provenance::Options,
}

impl Options {
    fn parse(args: &[String]) -> Option<Self> {
        let [mut model, mut component, mut chrome, mut out] = [const { None }; 4];
        let mut mode = Mode::Identity;
        let mut fail_on_wrong = false;
        let mut provenance = provenance::Options::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let field = match arg.as_str() {
                "--fail-on-wrong" => {
                    fail_on_wrong = true;
                    continue;
                }
                "--alignment" => {
                    mode = match args.next()?.as_str() {
                        "identity" => Mode::Identity,
                        "order" => Mode::Order,
                        _ => return None,
                    };
                    continue;
                }
                "--model" => &mut model,
                "--component" => &mut component,
                "--chrome" => &mut chrome,
                "--out" => &mut out,
                "--model-build-sha256" => &mut provenance.model_build,
                "--chrome-build-sha256" => &mut provenance.chrome_build,
                "--model-width" => &mut provenance.model_width,
                "--model-height" => &mut provenance.model_height,
                _ => return None,
            };
            *field = Some(args.next()?.clone());
        }
        // An empty value counts as an absent one.
        let given = |value: Option<String>| value.filter(|text| !text.is_empty());
        Some(Self {
            model: given(model)?,
            component: given(component)?,
            chrome: given(chrome)?,
            out: given(out),
            mode,
            fail_on_wrong,
            provenance,
        })
    }
}

/// `JSON.stringify` escapes half of a surrogate pair, which a page shows when a script cuts an
/// emoji. No Rust string can hold one, so it reads as the replacement character.
fn replace_lone_surrogates(text: &str) -> String {
    let unit = |at: usize| {
        let digits = text.get(at..at + 6)?.strip_prefix("\\u")?;
        u16::from_str_radix(digits, 16).ok()
    };
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut at = 0;
    while let Some(found) = text[at..].find('\\') {
        at += found;
        at += match (unit(at), unit(at + 6)) {
            (Some(0xD800..=0xDBFF), Some(0xDC00..=0xDFFF)) => 12,
            (Some(0xD800..=0xDFFF), _) => {
                out.push_str(&text[copied..at]);
                out.push_str("\\uFFFD");
                copied = at + 6;
                6
            }
            // A backslash and the ASCII character it escapes.
            _ => 2,
        };
        if !text.is_char_boundary(at) {
            break;
        }
    }
    out.push_str(&text[copied..]);
    out
}

/// Bytes that are no UTF-8 read as replacement characters. A document tree can nest deeper than
/// the default limit of the parser.
pub(crate) fn read_json(path: &str) -> Result<Value> {
    let read = || -> Result<Value> {
        let bytes = fs::read(path)?;
        let text = replace_lone_surrogates(&String::from_utf8_lossy(&bytes));
        let mut parser = serde_json::Deserializer::from_str(&text);
        parser.disable_recursion_limit();
        let value = Value::deserialize(&mut parser)?;
        parser.end()?;
        if !value.is_object() {
            return Err("not a JSON object".into());
        }
        Ok(value)
    };
    read().map_err(|error| format!("{path}: {error}").into())
}

fn counts(audit: &Audit<'_>, model: &Value, options: &Options) -> Map<String, Value> {
    let mut screens = BTreeSet::new();
    let mut sheets = BTreeSet::new();
    for entry in rows::evidence(model, &options.component) {
        let screen = js::text(&entry["screen"]);
        for sheet in items(&entry["unreadableStylesheets"]) {
            screens.insert(screen.clone());
            let [href, reason] = ["href", "reason"].map(|name| js::text(&sheet[name]));
            sheets.insert((screen.clone(), href, reason));
        }
    }
    let excluded = |legacy: bool| {
        let rows = audit.with_outcome("unverified").into_iter();
        rows.filter(move |row| row.contains_key("exclusion") == legacy)
    };
    let outcome = |name: &str| audit.with_outcome(name).len();
    let dropped = outcome("dropped");
    // A dropped rule also leaves a value missing, whether or not the reference can decide it.
    let undecided = excluded(true)
        .filter(|row| row["outcomeIfVerified"] == "dropped")
        .count();
    let mut counts = vec![
        ("match", outcome("match")),
        ("wrong", outcome("wrong")),
        ("unresolved", outcome("unresolved")),
        ("styleEvidenceMissing", audit.evidence_missing()),
        ("styleEvidenceIncomplete", screens.len()),
        ("styleEvidenceIncompleteSheets", sheets.len()),
        ("notComparable", outcome("not-comparable")),
        ("missing", outcome("missing") + dropped + undecided),
        ("dropped", dropped),
        ("unverifiedLegacyUnseededReference", excluded(true).count()),
    ];
    for known in &UNVERIFIED {
        let rows = excluded(false).filter(|row| row["reason"] == known.reason);
        let n = rows.count();
        // Leave historical zero-mark audit reports byte-compatible.
        if n != 0 || known.code != dui_core::source_model::UNSUPPORTED_BROWSER_API {
            counts.push((known.count, n));
        }
    }
    counts
        .into_iter()
        .map(|(name, count)| (name.to_owned(), count.into()))
        .collect()
}

fn alignment(audit: &Audit<'_>) -> Value {
    let alignment = &audit.alignment;
    let paired = alignment.pairs.len();
    let brief = |pair: &Pair, scored: bool| {
        let node = audit.audited[pair.model_index];
        let mut out = json!({
            "modelIndex": pair.model_index,
            "chromeIndex": pair.chrome_index,
            "model": audit.nodes()[node].value["tag"],
            "chrome": audit.drawn[pair.chrome_index]["tag"],
            "confidence": js::number(pair.confidence),
        });
        if scored {
            out["score"] = js::number(pair.score);
        }
        out
    };
    let mismatches = alignment.tag_mismatches().map(|pair| brief(pair, false));
    let low = alignment.low_confidence().map(|pair| brief(pair, true));
    json!({
        "mode": alignment.mode,
        "modelElements": alignment.model,
        "chromeElements": alignment.chrome,
        "paired": paired,
        "unpairedModel": alignment.model - paired,
        "unpairedChrome": alignment.chrome - paired,
        "tagMismatches": mismatches.collect::<Vec<_>>(),
        "lowConfidence": low.collect::<Vec<_>>(),
        "meanConfidence": js::number(alignment.mean_confidence()),
        "pairs": alignment.pairs,
        "opaqueBoundaryElements": audit.nodes().len() - audit.audited.len(),
    })
}

/// The result as text: the counts, then the first rows that need a look.
fn summary(audit: &Audit<'_>, counts: &Map<String, Value>) -> String {
    let count = |name: &str| &counts[name];
    let mut parts: Vec<_> = [
        ("match", "match"),
        ("wrong", "wrong"),
        ("unresolved", "unresolved"),
    ]
    .into_iter()
    .map(|(label, name)| format!("{label} {}", count(name)))
    .collect();
    for known in UNVERIFIED.iter().filter(|u| counts.contains_key(u.count)) {
        parts.push(format!(
            "unverified ({}) {}",
            known.reason,
            count(known.count)
        ));
    }
    for (label, name) in [
        (
            "unverified (legacy unseeded reference)",
            "unverifiedLegacyUnseededReference",
        ),
        ("styleEvidenceMissing", "styleEvidenceMissing"),
        ("styleEvidenceIncomplete", "styleEvidenceIncomplete"),
        ("not-comparable", "notComparable"),
        ("missing", "missing"),
        ("dropped", "dropped"),
    ] {
        parts.push(format!("{label} {}", count(name)));
    }
    let alignment = &audit.alignment;
    let paired = alignment.pairs.len();
    let mismatches = alignment.tag_mismatches().count();
    parts.extend([
        format!("paired {paired}/{}", audit.audited.len()),
        format!(
            "unpaired model {}, chrome {}",
            alignment.model - paired,
            alignment.chrome - paired
        ),
        format!("tag mismatches {mismatches}"),
        format!("low confidence {}", alignment.low_confidence().count()),
        format!(
            "mean confidence {}",
            js::two_decimals(alignment.mean_confidence())
        ),
    ]);
    let mut out = parts.join("; ");
    let mut list = |outcome: &str, limit: usize, detail: &dyn Fn(&Row) -> String| {
        for row in audit.with_outcome(outcome).into_iter().take(limit) {
            let [tag, property] = ["tag", "property"].map(|name| js::text(&row[name]));
            let index = &row["elementIndex"];
            // Writing to a string cannot fail.
            let _ = write!(
                out,
                "\n{outcome} {tag}[{index}] {property}: {}",
                detail(row)
            );
        }
    };
    list("wrong", 80, &|row| {
        format!("dui={} chrome={}", row["comparedValue"], row["chrome"])
    });
    list("dropped", 40, &|row| {
        format!("chrome={} rules={}", row["chrome"], row["droppedRuleIds"])
    });
    list("missing", 40, &|row| format!("chrome={}", row["chrome"]));
    if mismatches > 0 {
        let _ = write!(out, "\ntag mismatches: {mismatches}");
    }
    out
}

struct Outcome {
    report: Value,
    text: String,
    wrong: bool,
}

fn audit(model: &Value, chrome: &Value, options: &Options) -> Result<Outcome> {
    let component = items(&model["components"])
        .iter()
        .find(|item| item["id"] == options.component)
        .ok_or_else(|| format!("component not found: {}", options.component))?;
    if !component["root"].is_object() {
        return Err(format!("component without a root: {}", options.component).into());
    }
    let nodes = collect_model(&component["root"]);
    let screen = Screen::new(model, chrome, &nodes);
    let mut audit = Audit::new(model, &options.component, chrome, &screen, options.mode);
    audit.compare();
    let reference = Reference::inspect(chrome);
    let unverified = audit.exclude(&reference);
    let counts = counts(&audit, model, options);
    let provenance = Provenance::compare(model, &options.component, chrome, &options.provenance);
    let excluded = audit
        .rows
        .iter()
        .filter(|row| row.contains_key("exclusion"))
        .count();
    let text = format!("{}\n{}", provenance.summary(), summary(&audit, &counts));
    let mut report = json!({
        "provenance": provenance.report(),
        "referenceDeterminism": reference.report(excluded),
        "model": options.model,
        "chrome": options.chrome,
        "component": options.component,
        "counts": counts,
        "alignment": alignment(&audit),
        "wrong": audit.with_outcome("wrong"),
        "missingRows": audit.with_outcome("missing"),
        "droppedRows": audit.with_outcome("dropped"),
        "rows": audit.rows,
    });
    if let Some(unverified) = unverified {
        report["verification"] = json!({"status": "unverified", "reason": unverified.code});
    }
    Ok(Outcome {
        wrong: report["counts"]["wrong"] != 0,
        report,
        text,
    })
}

/// Writes the summary to `out` and returns the exit code.
pub fn run(args: &[String], out: &mut dyn io::Write) -> Result<u8> {
    let Some(options) = Options::parse(args) else {
        eprintln!(
            "usage: cargo run --locked -p dui-check --example chrome-oracle -- audit --model expanded.json --component COMPONENT --chrome chrome.json [--out report.json] [--alignment identity|order] [--fail-on-wrong] {}",
            provenance::USAGE
        );
        return Ok(2);
    };
    let model = read_json(&options.model)?;
    let chrome = read_json(&options.chrome)?;
    if !matches!(chrome["elements"], Value::Null | Value::Array(_)) {
        return Err(format!("{}: elements is not a list", options.chrome).into());
    }
    let outcome = audit(&model, &chrome, &options)?;
    writeln!(out, "{}", outcome.text)?;
    if let Some(path) = &options.out {
        let text = serde_json::to_string_pretty(&outcome.report)?;
        fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    }
    Ok(u8::from(options.fail_on_wrong && outcome.wrong))
}

#[cfg(test)]
mod tests;
