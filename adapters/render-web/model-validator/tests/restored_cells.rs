//! Post-generation regression for #2931. Run after writing both official columns.
//! Never derive this inventory from retired.jsonl, pending lists or the output under test.
//! Main IDs are the additions of 863f0a36b and 945e983fd as stored at 4c1d8ee51.
//! Restored pairs come from a50471712 (insets), 0e3a71a6d^ (emphasis),
//! 2380c9f88^ (font controls) and 148aa1971 (layout controls).
//! Each TSV line fixes the verdict class, ID, compact ordered model/spec SHA-256
//! (including both views and their tolerances), and original set file.
use dui_render_web_model_validator::{Result, repo_root};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

const FIXED: &str = include_str!("restored-cells.tsv");
const SETS: &str = "adapters/render-web/fixtures/cell-sets";
const NO_PROOF: &str = "no-official-renderer-proof";
const UNPARSED: &str = "Chrome cannot draw this value, so no picture of Chrome proves it; this says nothing about whether dui draws it; no host picture uses it";
const PENDING: &str = "the fixture awaits a direct picture comparison with Chrome";
const PLACEHOLDER: &str = "an unresolved value is drawn as a labelled placeholder, so there is no value to compare with Chrome";
const FLOAT: &str = "The previous float shape comparisons did not establish a match with Chrome. Recheck line positions beside each float. See #2931.";
const MATH: &str = "The previous MathML comparisons did not establish a match with Chrome. Recheck the script sizes, shifts and italic letters. See #2931.";

struct Case {
    class: &'static str,
    digest: &'static str,
    file: &'static str,
}
type Cases = BTreeMap<&'static str, Case>;

fn inventory() -> Cases {
    assert_eq!(
        format!("{:x}", Sha256::digest(FIXED.as_bytes())),
        "27600d64f71dd3a7ed0ac5cfb08dafb9dc34b0e2b69f552f1586eba6929b6720"
    );
    let mut cases = Cases::new();
    let mut counts = BTreeMap::new();
    for line in FIXED.lines() {
        let mut fields = line.split('\t');
        let class = fields.next().expect("class");
        let id = fields.next().expect("id");
        let digest = fields.next().expect("digest");
        let file = fields.next().expect("set");
        assert!(fields.next().is_none());
        assert_eq!(
            class.ends_with("placeholder"),
            id.ends_with("=unresolved"),
            "{id}"
        );
        assert_eq!(class == "unparsed", file == "-" && digest == "-");
        assert!(
            cases
                .insert(
                    id,
                    Case {
                        class,
                        digest,
                        file
                    }
                )
                .is_none(),
            "{id}"
        );
        *counts.entry(class).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        BTreeMap::from([
            ("float-failure", 48),
            ("math-failure", 13),
            ("main-placeholder", 6),
            ("supported", 9),
            ("pending", 148),
            ("restored-placeholder", 15),
            ("unparsed", 3)
        ])
    );
    assert_eq!(cases.len(), 76 + 166);
    cases
}

fn read(path: &str) -> Result<Value> {
    let bytes = fs::read(repo_root().join(path)).map_err(|e| format!("{path}: {e}"))?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn matches_row(id: &str, case: &Case, row: &Value, gpui: bool) -> bool {
    let (reason, detail) = match case.class {
        "float-failure" => (Some("picture-check-failed"), Some(FLOAT)),
        "math-failure" => (Some("picture-check-failed"), Some(MATH)),
        "supported" => (None, None),
        "main-placeholder" | "restored-placeholder" => {
            (Some("placeholder-only"), gpui.then_some(PLACEHOLDER))
        }
        "pending" => (Some(NO_PROOF), gpui.then_some(PENDING)),
        "unparsed" => (Some(NO_PROOF), gpui.then_some(UNPARSED)),
        _ => return false,
    };
    let fixture = (case.file != "-" && (!gpui || reason.is_none()))
        .then(|| format!("{SETS}/{}#{id}", case.file));
    row["cell"] == id
        && row["status"]
            == if reason.is_some() {
                "unsupported"
            } else {
                "supported"
            }
        && row.get("reason") == reason.map(Value::from).as_ref()
        && row.get("detail") == detail.map(Value::from).as_ref()
        && row.get("fixture") == fixture.map(Value::from).as_ref()
}

fn column(cases: &Cases, rows: &[Value], gpui: bool) -> Result<()> {
    let mut seen = BTreeSet::new();
    for row in rows {
        let id = row["cell"].as_str().ok_or("missing cell name")?;
        let Some(case) = cases.get(id) else { continue };
        if !seen.insert(id) {
            return Err(format!("duplicate {id}").into());
        }
        if !matches_row(id, case, row, gpui) {
            return Err(format!("{id}: expected {}, got {row}", case.class).into());
        }
    }
    for id in cases.keys() {
        if !seen.contains(id) {
            return Err(format!("missing {id}").into());
        }
    }
    Ok(())
}

fn matches_pair(pair: &Value, case: &Case) -> Result<bool> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(pair)?)) == case.digest)
}

#[test]
fn generated_columns_and_negative_controls() -> Result<()> {
    let cases = inventory();
    for (file, gpui) in [("web", false), ("gpui", true)] {
        let mut data = read(&format!("rules/render/{file}.json"))?;
        let rows = data["cells"].as_array_mut().ok_or("missing rows")?;
        rows.retain(|r| r["cell"].as_str().is_some_and(|id| cases.contains_key(id)));
        column(&cases, rows, gpui)?;
        let removed = rows.pop().ok_or("no cells")?;
        assert!(column(&cases, rows, gpui).is_err());
        rows.push(removed);
        rows.push(rows[0].clone());
        assert!(column(&cases, rows, gpui).is_err());
        rows.pop();
        let last = rows.len() - 1;
        let original = rows[last].take();
        rows[last] = rows[0].clone();
        assert!(column(&cases, rows, gpui).is_err());
        rows[last] = original;
        for row in rows {
            let id = row["cell"].as_str().ok_or("missing ID")?.to_owned();
            let case = &cases[id.as_str()];
            row["status"] = json!(if case.class == "supported" {
                "unsupported"
            } else {
                "supported"
            });
            assert!(!matches_row(&id, case, row, gpui), "{id}");
            if case.class != "supported" {
                // A promotion normally removes both fields, not just the status flag.
                let mut promoted = row.clone();
                let fields = promoted.as_object_mut().expect("column row");
                fields.remove("reason");
                fields.remove("detail");
                assert!(!matches_row(&id, case, &promoted, gpui), "{id}");
                row["status"] = json!("unsupported");
                row["reason"] = json!("changed");
                assert!(!matches_row(&id, case, row, gpui), "{id}");
            }
        }
    }
    Ok(())
}

#[test]
fn generated_pairs_and_tolerance_control() -> Result<()> {
    let cases = inventory();
    let files: BTreeSet<_> = cases
        .values()
        .map(|c| c.file)
        .filter(|f| *f != "-")
        .collect();
    let mut seen = BTreeSet::new();
    let mut changed = false;
    for file in files {
        let data = read(&format!("{SETS}/{file}"))?;
        for (id, pair) in data["cells"].as_object().ok_or("missing packed cells")? {
            let Some(case) = cases.get(id.as_str()) else {
                continue;
            };
            assert_eq!(case.file, file, "{id}");
            assert!(seen.insert(id.clone()), "{id}");
            assert!(matches_pair(pair, case)?, "{id}: changed model or spec");
            if !changed && case.class == "pending" {
                let mut copy = pair.clone();
                let tolerance = &mut copy["spec"]["views"][0]["assertions"][0]["tolerance"];
                *tolerance = json!(tolerance.as_u64().ok_or("missing tolerance")? + 1);
                assert!(!matches_pair(&copy, case)?, "{id}");
                changed = true;
            }
        }
    }
    assert!(changed);
    for (id, case) in &cases {
        assert_eq!(seen.contains(*id), case.class != "unparsed", "{id}");
    }
    assert_eq!(seen.len(), 239);
    Ok(())
}

// Read raw groups before the production loader collects them into sets.
// In particular, other #2931 failures are not part of the 61 retained here.
fn check_lists(cases: &Cases, lists: &Value, pictures: &Value) -> Result<()> {
    let mut pending = BTreeSet::new();
    for group in lists["pendingComparisons"]
        .as_array()
        .ok_or("missing pending list")?
    {
        for entry in group["cells"].as_array().ok_or("missing pending IDs")? {
            let id = entry.as_str().ok_or("bad pending ID")?;
            if !pending.insert(id) {
                return Err(format!("duplicate pending {id}").into());
            }
        }
    }
    for id in pictures["normalLineHeight"]
        .as_array()
        .ok_or("missing line height exceptions")?
    {
        if cases.contains_key(id.as_str().ok_or("bad line height exception")?) {
            return Err(format!("unexpected line height exception {id}").into());
        }
    }
    let mut failures = BTreeSet::new();
    for group in pictures["failing"].as_array().ok_or("missing failures")? {
        for entry in group["cells"].as_array().ok_or("missing failed IDs")? {
            let id = entry.as_str().ok_or("bad failed ID")?;
            let Some(case) = cases.get(id) else { continue };
            let detail = match case.class {
                "float-failure" => FLOAT,
                "math-failure" => MATH,
                _ => return Err(format!("unexpected failure {id}").into()),
            };
            if !failures.insert(id)
                || group["issue"] != 2931
                || group["reason"] != detail.trim_end_matches(" See #2931.")
            {
                return Err(format!("changed failure {id}").into());
            }
        }
    }
    for (&id, case) in cases {
        if pending.contains(id) != (case.class == "pending")
            || failures.contains(id) != case.class.ends_with("-failure")
        {
            return Err(format!("wrong comparison state {id}").into());
        }
        if pictures["cannotShow"].get(id).is_some() {
            return Err(format!("unexpected picture exemption {id}").into());
        }
        let declaration = &lists["unparsedByChrome"][id];
        if case.class == "unparsed" {
            let value = id
                .strip_prefix("style.combinedUprightText=")
                .ok_or("unparsed property")?;
            if *declaration != json!(["text-combine-upright", value]) {
                return Err(format!("wrong unparsed declaration {id}").into());
            }
        } else if !declaration.is_null() {
            return Err(format!("unexpected unparsed declaration {id}").into());
        }
    }
    Ok(())
}

#[test]
fn comparison_lists_keep_their_exact_members() -> Result<()> {
    let cases = inventory();
    let mut lists: Value = serde_json::from_str(include_str!("../unproven-cells.json"))?;
    let mut pictures: Value = serde_json::from_str(include_str!("../picture-check.json"))?;
    check_lists(&cases, &lists, &pictures)?;
    let groups = lists["pendingComparisons"]
        .as_array_mut()
        .expect("verified groups");
    let group = groups
        .iter_mut()
        .find(|g| {
            g["cells"]
                .as_array()
                .is_some_and(|ids| ids.iter().any(|id| id == "style.marginTrim=none"))
        })
        .expect("margin group");
    group["cells"]
        .as_array_mut()
        .expect("verified IDs")
        .push(json!("style.marginTrim=none"));
    assert!(check_lists(&cases, &lists, &pictures).is_err());
    let lists: Value = serde_json::from_str(include_str!("../unproven-cells.json"))?;
    for group in pictures["failing"].as_array_mut().expect("verified groups") {
        group["cells"]
            .as_array_mut()
            .expect("verified IDs")
            .retain(|id| id != "style.mathDepth=number");
    }
    assert!(check_lists(&cases, &lists, &pictures).is_err());
    Ok(())
}
