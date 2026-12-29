//! Derive eligibility from both original programs before consulting host.tsv.
use super::{ANDROID, BTreeMap, Findings, Path, RADIUS, Result, UNITS, VIEWS, basis, fs, lengths};
use serde_json::Value;

pub(super) const GROUPS: [(&str, &str, [i64; 2]); 4] = [
    ("clip", RADIUS, [16, 32]),
    ("round", RADIUS, [0, 32]),
    ("gap", "borderDashGap", [3, 8]),
    ("dash", "borderDashLength", [7, 12]),
];
type Index<'a> = BTreeMap<(&'a str, &'a str, &'a str), &'a Value>;

fn index(rows: &[Value], size: usize, variants: bool) -> Result<Index<'_>> {
    if rows.len() != size {
        return Err(format!("expected {size} measurements").into());
    }
    let mut map = BTreeMap::new();
    for row in rows {
        let view = row["key"].as_str().ok_or("missing screen")?;
        let name = row["name"].as_str().ok_or("missing case")?;
        let form = if variants {
            row["form"].as_str().ok_or("missing form")?
        } else {
            ""
        };
        if map.insert((view, name, form), row).is_some() {
            return Err(format!("duplicate {view} {name} {form}").into());
        }
    }
    Ok(map)
}

fn get<'a>(rows: &Index<'a>, view: &str, name: &str, form: &str) -> Result<&'a Value> {
    rows.get(&(view, name, form))
        .copied()
        .ok_or_else(|| format!("missing {view} {name} {form}").into())
}

fn empty(v: &Value) -> bool {
    v.as_array().is_some_and(Vec::is_empty)
}
fn visible(v: &Value) -> bool {
    v.as_u64().is_some_and(|n| n > 8)
}

fn original(row: &Value, kind: &str, property: &str, phase: &str, amount: i64) -> Result {
    let (w, h) = if property == RADIUS {
        (100, 80)
    } else {
        (90, 50)
    };
    if row["phase"] != phase
        || row["kind"] != kind
        || row["property"] != property
        || row["amount"] != amount
        || row["width"] != w
        || row["height"] != h
        || !empty(&row["issues"])
        || row["direct"] != 0
        || row["sdkBounds"].as_array().is_none_or(|v| v.len() != 4)
        || row["sdkBounds"] != row["modelBounds"]
    {
        return Err(format!("bad Android source {kind} {phase}").into());
    }
    if matches!(phase, "one" | "two") {
        let off = &row["removed"];
        if off["pixels"] != 0
            || !empty(&off["issues"])
            || off["vsOmitted"] != 0
            || !visible(&row["sdkEffect"])
            || row["sdkEffect"] != row["modelEffect"]
            || !visible(&row["alternate"])
            || row["alternate"] != row["modelAlternate"]
        {
            return Err(format!("ineffective Android control {kind} {phase}").into());
        }
    }
    Ok(())
}

fn rewrite(row: &Value, source: &Value, form: &str) -> Result {
    let metric = basis(form.trim_start_matches("length:"), true);
    if row["property"] != source["property"]
        || !empty(&row["reasons"])
        || row["collision"] != false
        || row["direct"] != 0
        || row["removed"] != 0
        || row["effect"] != source["sdkEffect"]
        || !row.get("basis").is_some_and(|b| {
            if let Some(n) = metric {
                b.as_f64() == Some(n)
            } else {
                b.is_null()
            }
        })
    {
        return Err(format!("invalid Android rewrite {} {form}", row["name"]).into());
    }
    Ok(())
}

fn reset(rows: &Index<'_>, view: &str, phase: &str, form: &str) -> Result {
    let auto = form == "auto";
    let group = if auto { "round_2" } else { "clip_2" };
    let source = format!("{group}_{phase}");
    let omitted = format!("{group}_omitted");
    let other = format!("{group}_{}", if phase == "one" { "two" } else { "one" });
    let name = format!("{source}_{form}");
    let r = get(rows, view, &name, "")?;
    let (expected, deleted) = if auto {
        (&omitted, &source)
    } else {
        (&source, &omitted)
    };
    if r["property"] != RADIUS
        || r["group"] != group
        || r["form"] != form
        || r["strokeCase"] != false
        || r["source"] != source
        || r["other"] != other
        || r["omitted"] != omitted
        || r["expected"] != expected.as_str()
        || r["deleted"] != deleted.as_str()
        || !empty(&r["issues"])
        || [
            "sourceError",
            "alternateError",
            "omissionError",
            "direct",
            "removed",
        ]
        .iter()
        .any(|&k| r[k] != 0)
        || !["baseChange", "wrong", "effect"]
            .iter()
            .all(|&k| visible(&r[k]))
        || r["effect"] != r["sdkEffect"]
        || (if auto {
            r["vsOmitted"] != 0
        } else {
            r["vsOmitted"] != r["effect"]
        })
    {
        return Err(format!("invalid Android reset {name}").into());
    }
    Ok(())
}

fn negatives(sources: &Index<'_>, variants: &Index<'_>, view: &str, phase: &str) -> Result {
    for kind in ["field", "space", "size"] {
        let name = format!("{kind}_{phase}");
        if !visible(&get(sources, view, &name, "")?["direct"]) {
            return Err(format!("lost negative {name}").into());
        }
        if kind != "field" {
            for unit in UNITS {
                let trial = get(variants, view, &name, &format!("length:{unit}"))?;
                if trial["reasons"][0] != "line differs from the natural line" {
                    return Err("marker unexpectedly measurable".into());
                }
            }
        }
    }
    for kind in ["gap", "dash"] {
        let trial = get(variants, view, &format!("{kind}_{phase}"), "length:px")?;
        if trial["collision"] != true || !visible(&trial["removed"]) {
            return Err("lost dash default collision".into());
        }
    }
    Ok(())
}

pub(super) fn validate(
    sources: &[Value],
    variants: &[Value],
    resets: &[Value],
) -> Result<Findings> {
    let sources = index(sources, 116, false)?;
    let variants = index(variants, 1584, true)?;
    let resets = index(resets, 72, false)?;
    let mut findings = Findings::new();
    for view in VIEWS.map(|s| s.replace('-', "/")) {
        for phase in ["one", "two"] {
            negatives(&sources, &variants, &view, phase)?;
            for form in ["auto", "inherit", "token"] {
                reset(&resets, &view, phase, form)?;
                let note = if form == "auto" {
                    "shown in shape.round_2_one_auto (light)"
                } else {
                    "same picture as the proven shape.clip_2_one (light) with 16 dp"
                };
                findings.insert(format!("style.{RADIUS}={form}"), note.into());
            }
        }
        for (kind, property, [one, two]) in GROUPS {
            for (phase, amount) in [("one", one), ("two", two), ("zero", 0), ("omitted", -1)] {
                let name = format!("{kind}_{phase}");
                let source = get(&sources, &view, &name, "")?;
                original(source, kind, property, phase, amount)?;
                if kind == "round" || matches!(phase, "zero" | "omitted") {
                    continue;
                }
                for form in lengths() {
                    // Existing dash declarations stay with their original hosts.
                    if kind != "clip" && basis(form.trim_start_matches("length:"), true).is_none() {
                        continue;
                    }
                    rewrite(get(&variants, &view, &name, &form)?, source, &form)?;
                    let note = if form == "length:dp" {
                        "shown in shape.clip_one (light)".into()
                    } else {
                        format!("same picture as the proven shape.{kind}_one (light) with {one} dp")
                    };
                    findings.insert(format!("style.{property}={form}"), note);
                }
            }
        }
    }
    Ok(findings)
}

pub(super) fn read(dir: &Path) -> Result<Findings> {
    let load = |file: &str| -> Result<Vec<Value>> {
        Ok(serde_json::from_slice(&fs::read(dir.join(file))?)?)
    };
    let findings = validate(
        &load("results.json")?,
        &load("variants.json")?,
        &load("resets.json")?,
    )?;
    let mut table = "host\tcell\ttrials\treference\n".to_owned();
    for (cell, reference) in &findings {
        table.push_str(&format!("{ANDROID}\t{cell}\t8\t{reference}\n"));
    }
    if table != fs::read_to_string(dir.join("host.tsv"))?
        || findings != serde_json::from_slice::<Findings>(&fs::read(dir.join("findings.json"))?)?
    {
        return Err("Android registration differs from measured trials".into());
    }
    Ok(findings)
}
