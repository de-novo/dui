//! Which selectors Chrome supports, for `rules/browser-chromium-support.v1.json`. The shipped
//! `@supports` evaluation reads that file.
use crate::{Page, Result};
use serde_json::{Map, Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

fn texts<'a>(cases: &'a Value, name: &str) -> Result<Vec<&'a str>> {
    let list = cases[name].as_array().ok_or(format!("missing {name}"))?;
    let texts = list
        .iter()
        .map(|text| text.as_str().ok_or("expected a selector".into()));
    texts.collect()
}

fn ask(page: &mut Page, selectors: &[&str]) -> Result<Vec<bool>> {
    let list = serde_json::to_string(selectors)?;
    let answer = page.read(&format!(
        "{list}.map((text) => CSS.supports(`selector(${{text}})`))"
    ))?;
    let answers = answer.as_array().ok_or("no answers from Chrome")?;
    let answers: Option<Vec<_>> = answers.iter().map(Value::as_bool).collect();
    let answers = answers.filter(|all| all.len() == selectors.len());
    answers.ok_or_else(|| "an answer of Chrome is missing".into())
}

/// The date of today in UTC.
fn today() -> Result<String> {
    let days = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() / 86_400;
    // Years that start in March, counted from the year 0.
    let days = days as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    Ok(format!("{}-{month:02}-{date:02}", era * 400 + year + next))
}

/// The file with new values for these entries of its first level. Everything else keeps its bytes.
fn with(file: &str, entries: &[(&str, String)]) -> Result<String> {
    let mut file = file.to_owned();
    for (name, value) in entries {
        let start = format!("\n  \"{name}\": ");
        if let Some(at) = file.find(&start).map(|at| at + start.len()) {
            let end = match file.as_bytes().get(at) {
                Some(b'{') => file[at..].find("\n  }").map(|end| end + 4),
                _ => file[at..].find(['\n']).map(|end| end - 1),
            };
            let end = end.ok_or(format!("{name} has no end"))?;
            file.replace_range(at..at + end, value);
        } else {
            let at = file.find("\n  \"declarations\"").ok_or("no declarations")?;
            file.insert_str(at, &format!("{start}{value},"));
        }
    }
    serde_json::from_str::<Value>(&file)?;
    Ok(file)
}

pub fn measure(page: &mut Page, cases: &Path, out: &Path) -> Result {
    let cases: Value = serde_json::from_slice(&fs::read(cases)?)?;
    let file = fs::read_to_string(out)?;
    let version = page.browser()?;
    println!("{version}");
    // A call that is wrong would answer the same for all of these.
    for (name, expected) in [("present", true), ("absent", false)] {
        let selectors = texts(&cases, name)?;
        for (selector, answer) in selectors.iter().zip(ask(page, &selectors)?) {
            if answer != expected {
                return Err(format!("{selector} is {answer}, so no answer counts").into());
            }
        }
    }
    let known: Value = serde_json::from_str(&file)?;
    let known = known["selectors"].as_object().ok_or("no selectors")?;
    let mut selectors = texts(&cases, "selectors")?;
    selectors.extend(known.keys().map(String::as_str));
    selectors.sort_unstable();
    selectors.dedup();
    let answers: BTreeMap<_, _> = selectors.iter().zip(ask(page, &selectors)?).collect();
    for (selector, answer) in &answers {
        let before = known.get(**selector).and_then(Value::as_bool);
        if before.is_some_and(|before| before != *answer) {
            println!("changed: {selector} is {answer} now");
        }
    }
    let answers: Map<_, _> = (answers.into_iter())
        .map(|(name, answer)| ((*name).to_owned(), json!(answer)))
        .collect();
    println!(
        "{} selectors, {} supported",
        answers.len(),
        answers
            .values()
            .filter(|answer| **answer == json!(true))
            .count()
    );
    let section = serde_json::to_string_pretty(&answers)?.replace('\n', "\n  ");
    let date = today()?;
    let note = format!("{version}, measured {date} with CSS.supports(\"selector(<name>)\")");
    let entries = [
        (
            "dataVersion",
            json!(format!("chromium-support-v1.{date}")).to_string(),
        ),
        ("selectorsMeasured", json!(note).to_string()),
        ("selectors", section),
    ];
    fs::write(out, with(&file, &entries)?)?;
    Ok(())
}

#[test]
fn only_the_named_entries_of_the_file_change() -> Result {
    let file = include_str!("../../../../rules/browser-chromium-support.v1.json");
    let known: Value = serde_json::from_str(file)?;
    let section = serde_json::to_string_pretty(&known["selectors"])?.replace('\n', "\n  ");
    let version = known["dataVersion"].to_string();
    let same: Value = serde_json::from_str(&with(
        file,
        &[("dataVersion", version), ("selectors", section)],
    )?)?;
    assert_eq!(same, known);
    let new = with(
        file,
        &[
            ("dataVersion", "\"x\"".into()),
            ("selectorsMeasured", "\"y\"".into()),
            ("selectors", "{\n    \"a\": true\n  }".into()),
        ],
    )?;
    let new: Value = serde_json::from_str(&new)?;
    assert_eq!([&new["dataVersion"], &new["selectorsMeasured"]], ["x", "y"]);
    assert_eq!(new["selectors"], json!({"a": true}));
    assert_eq!(new["properties"], known["properties"]);
    Ok(())
}

#[test]
fn the_cases_are_complete() -> Result {
    let cases: Value = serde_json::from_str(include_str!("selectors.json"))?;
    for name in ["present", "absent", "selectors"] {
        assert!(!texts(&cases, name)?.is_empty(), "{name}");
    }
    Ok(())
}
