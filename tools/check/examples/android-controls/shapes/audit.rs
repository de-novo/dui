//! Keep rejected observations in the tables. These proposals never publish
//! to the central ledger, whose independent verifier checks the raw records.
use super::*;
type Proposals = Vec<(String, String)>;
fn visible(v: &V) -> bool {
    v.as_u64().is_some_and(|n| n > 8)
}
fn source_reasons(row: &V) -> Result<Vec<String>> {
    let mut reasons = vec![];
    let arm = matches!(row["phase"].as_str(), Some("one" | "two"));
    if !list(&row["issues"])?.is_empty() || (arm && !list(&row["removed"]["issues"])?.is_empty()) {
        reasons.push("diagnostic".into());
    }
    if row["direct"] != 0 {
        reasons.push("SDK pixels differ".into());
    }
    if arm {
        let removed = &row["removed"];
        ensure!(
            row["auto"].is_object() && removed.is_object(),
            "missing deletion or auto"
        );
        if removed["pixels"] != 0 || removed["vsOmitted"] != 0 {
            reasons.push("deletion differs".into());
        }
        if !visible(&row["alternate"]) || row["alternate"] != row["modelAlternate"] {
            reasons.push("alternate effect too small or inconsistent".into());
        }
        if !visible(&row["sdkEffect"]) || row["sdkEffect"] != row["modelEffect"] {
            reasons.push("omission effect too small or inconsistent".into());
        }
    }
    Ok(reasons)
}
fn metric(form: &str) -> bool {
    form.strip_prefix("length:")
        .is_some_and(|u| UNITS.contains(&u))
}
pub(super) fn variant_reasons(r: &V, effect: &V) -> Result<Vec<String>> {
    let mut failures = list(&r["reasons"])?
        .iter()
        .map(|v| word(v).map(str::to_owned))
        .collect::<Result<Vec<_>>>()?;
    if r["collision"] == true {
        failures.push("deletion also removes default".into());
    }
    if r["direct"] != 0 {
        failures.push("rewrite not exact".into());
    }
    if r["removed"] != 0 {
        failures.push("deletion not exact".into());
    }
    if !visible(effect) || r["effect"] != *effect {
        failures.push("effect unproven".into());
    }
    if metric(word(&r["form"])?) && positive(&r["basis"]).is_err() {
        failures.push("missing metric basis".into());
    }
    Ok(failures)
}
pub(super) fn reset_reasons(t: &V) -> Result<Vec<&'static str>> {
    let mut failures = vec![];
    if !list(&t["issues"])?.is_empty() {
        failures.push("diagnostic");
    }
    if [
        "direct",
        "removed",
        "sourceError",
        "alternateError",
        "omissionError",
    ]
    .iter()
    .any(|k| t[*k] != 0)
    {
        failures.push("control pixels differ");
    }
    if !["wrong", "baseChange", "effect"]
        .iter()
        .all(|k| visible(&t[*k]))
        || t["effect"] != t["sdkEffect"]
    {
        failures.push("missing or inconsistent visible change");
    }
    if t["strokeCase"] == true {
        failures.push("explicit SDK pattern only");
    }
    Ok(failures)
}
fn id(row: &V) -> Result<String> {
    Ok(format!("{}/{}", word(&row["key"])?, word(&row["name"])?))
}
fn validate_sources(rows: &[V]) -> Result<()> {
    let mut wanted = BTreeMap::new();
    for screen in WINDOWS {
        for c in cases() {
            wanted.insert(format!("{}/{}", key(screen), c.name), json!(c));
        }
    }
    for row in rows {
        let name = id(row)?;
        let expected = wanted
            .remove(&name)
            .ok_or_else(|| format!("duplicate or unexpected source {name}"))?;
        for (k, v) in expected.as_object().ok_or("invalid case")? {
            ensure!(row[k] == *v, "wrong {k} for {name}");
        }
    }
    ensure!(wanted.is_empty(), "missing sources");
    Ok(())
}
pub(super) fn audit(dir: &Path) -> Result<Proposals> {
    let source = read(dir.join("results.json"))?;
    let source = list(&source)?;
    let trials = read(dir.join("variants.json"))?;
    let trials = list(&trials)?;
    validate_sources(source)?;
    ensure!(
        forms().count() == 33 && trials.len() == 6 * 33 * 8,
        "wrong rewrite count"
    );
    let mut table = String::from("fixture\tcell\ttrials\tcandidate\treasons\n");
    let mut proposals = vec![];
    for (kind, property, amount, _, _, _) in GROUPS {
        let mut base = vec![];
        let mut named = BTreeMap::new();
        let mut auto = vec![];
        for row in source.iter().filter(|r| r["kind"] == kind) {
            base.extend(source_reasons(row)?);
            if matches!(row["phase"].as_str(), Some("one" | "two")) {
                named.insert(id(row)?, row);
                let a = &row["auto"];
                if !list(&a["issues"])?.is_empty() {
                    auto.push("auto diagnostic".into());
                }
                if a["pixels"] != 0 {
                    auto.push("auto differs from SDK omission".into());
                }
                if a["vsOmitted"] == 0 {
                    auto.push("auto has no visible effect".into());
                }
            }
        }
        ensure!(named.len() == 8, "incomplete arms {kind}");
        let mut line = |form: &str, failures: Vec<String>| {
            let mut reasons = vec![];
            for reason in base.iter().chain(&failures) {
                if !reasons.contains(&reason.as_str()) {
                    reasons.push(reason.as_str());
                }
            }
            let cell = format!("style.{property}={form}");
            let (ok, why) = if reasons.is_empty() {
                ("yes", "-".into())
            } else {
                ("no", reasons.join(" / "))
            };
            table.push_str(&format!("{kind}\t{cell}\t8\t{ok}\t{why}\n"));
            if reasons.is_empty()
                && form != "auto"
                && (kind == "clip" || (matches!(kind, "gap" | "dash") && metric(form)))
            {
                let proof = if form == "length:dp" {
                    "shown in shape.clip_one (light)".into()
                } else {
                    format!("same picture as the proven shape.{kind}_one (light) with {amount} dp")
                };
                proposals.push((cell, proof));
            }
        };
        line("auto", auto);
        if kind == "round" {
            line("length:dp", vec![]);
            continue;
        }
        let prefix = format!("{kind}_");
        for unit in forms() {
            let form = form(unit);
            let mut remaining = named.clone();
            let mut failures = vec![];
            let mut bases = BTreeMap::new();
            for trial in trials.iter().filter(|r| {
                r["form"] == form && r["name"].as_str().is_some_and(|s| s.starts_with(&prefix))
            }) {
                let name = id(trial)?;
                let original = remaining
                    .remove(&name)
                    .ok_or_else(|| format!("unexpected trial {name} {form}"))?;
                ensure!(trial["property"] == property, "wrong property {name}");
                failures.extend(variant_reasons(trial, &original["sdkEffect"])?);
                if let Some(previous) = bases.insert(word(&trial["key"])?, trial.get("basis"))
                    && previous != trial.get("basis")
                {
                    failures.push("metric basis changed between arms".into());
                }
            }
            ensure!(remaining.is_empty(), "missing trial {kind} {form}");
            line(&form, failures);
        }
    }
    fs::write(dir.join("candidates.tsv"), table)?;
    Ok(proposals)
}
pub(super) fn findings(dir: &Path) -> Result<()> {
    let mut proposals = audit(dir)?;
    let resets = read(dir.join("resets.json"))?;
    let mut expected = BTreeMap::new();
    for screen in WINDOWS {
        for c in originals() {
            for width in c.widths() {
                for form in c.resets() {
                    let name = format!("{}/{}_{width}_{}_{form}", key(screen), c.kind, c.phase);
                    expected.insert(name, (c.property, *form, c.stroke()));
                }
            }
        }
    }
    let mut table = String::from("window\tname\tcell\tstatus\n");
    let mut accepted = BTreeMap::<&str, usize>::new();
    for row in list(&resets)? {
        let k = id(row)?;
        let (property, form, stroke) = expected
            .remove(&k)
            .ok_or_else(|| format!("unexpected reset {k}"))?;
        ensure!(
            row["property"] == property && row["form"] == form && row["strokeCase"] == stroke,
            "incorrect reset {k}"
        );
        let reasons = reset_reasons(row)?;
        let status = if reasons.is_empty() {
            if property == RADIUS {
                *accepted.entry(form).or_default() += 1;
            }
            "exact".into()
        } else {
            reasons.join(" / ")
        };
        table.push_str(&format!(
            "{}\t{}\tstyle.{property}={form}\t{status}\n",
            word(&row["key"])?,
            word(&row["name"])?
        ));
    }
    ensure!(expected.is_empty(), "missing reset trials");
    for form in ["auto", "inherit", "token"] {
        if accepted.get(form) == Some(&8) {
            let proof = if form == "auto" {
                "shown in shape.round_2_one_auto (light)"
            } else {
                "same picture as the proven shape.clip_2_one (light) with 16 dp"
            };
            proposals.push((format!("style.{RADIUS}={form}"), proof.into()));
        }
    }
    let mut lines = vec![];
    for (cell, proof) in &proposals {
        lines.push(format!(
            "  {}: {}",
            serde_json::to_string(cell)?,
            serde_json::to_string(proof)?
        ));
    }
    let findings = if lines.is_empty() {
        "{}\n".to_owned()
    } else {
        format!("{{\n{}\n}}\n", lines.join(",\n"))
    };
    fs::write(dir.join("reset-controls.tsv"), table)?;
    fs::write(dir.join("findings.json"), findings)?;
    let mut host = String::from("host\tcell\ttrials\treference\n");
    proposals.sort();
    for (cell, proof) in &proposals {
        host.push_str(&format!("android-shapes\t{cell}\t8\t{proof}\n"));
    }
    fs::write(dir.join("host.tsv"), host)?;
    println!("{} local Android shape findings", proposals.len());
    Ok(())
}
