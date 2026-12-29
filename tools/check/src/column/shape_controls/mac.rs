//! Join every rewrite to the correct arm, omission and independent host.
//! Unrelated checkbox rasters can drift. They never supply a positive.
use super::{Findings, Path, Result, UNITS, VIEWS, basis, fs, lengths};
use std::collections::BTreeMap;

type Rows<'a> = BTreeMap<(&'a str, &'a str), Vec<&'a str>>;

fn sources(text: &str, lines: bool) -> Result<Rows<'_>> {
    let mut rows = BTreeMap::new();
    for line in text.lines().skip(1) {
        let parts: Vec<_> = line.split('\t').collect();
        if parts.len() != if lines { 6 } else { 8 }
            || !VIEWS.contains(&parts[0])
            || rows.insert((parts[0], parts[1]), parts).is_some()
        {
            return Err(format!("invalid Apple source {line}").into());
        }
    }
    if rows.len() != if lines { 40 } else { 168 } {
        return Err("incomplete Apple source set".into());
    }
    Ok(rows)
}

fn row<'a>(rows: &Rows<'a>, view: &str, case: &str) -> Result<Vec<&'a str>> {
    rows.get(&(view, case))
        .cloned()
        .ok_or_else(|| format!("missing {view} {case}").into())
}

fn controls<'a>(rows: &Rows<'a>, view: &str, lines: bool) -> Result<Vec<&'a str>> {
    let mut hashes = Vec::new();
    for (arm, baselines) in [
        ("given", "24,62,100"),
        ("other", "24,70,116"),
        ("omitted", "24,54,84"),
    ] {
        let (host, model) = if lines {
            let r = row(rows, view, &format!("lines-{arm}"))?;
            let stripe = row(rows, view, &format!("rows-{arm}"))?;
            if r[2] != "0"
                || r[3] != baselines
                || (stripe[2].parse::<usize>()? == 0) != (arm == "omitted")
            {
                return Err(format!("incorrect line or stripe control {view} {arm}").into());
            }
            (r[4], r[5])
        } else {
            let r = row(rows, view, &format!("tiles-{arm}"))?;
            let solid = row(rows, view, &format!("solid-{arm}"))?;
            if r[4] != "0"
                || r[7] != "[]"
                || (solid[4].parse::<usize>()? == 0) != (arm == "omitted")
            {
                return Err(format!("incorrect tile or filled control {view} {arm}").into());
            }
            (r[2], r[3])
        };
        if host != model
            || host.len() != 64
            || !host.bytes().all(|b| b.is_ascii_hexdigit())
            || hashes.contains(&host)
        {
            return Err(format!("missing independent Apple picture {view} {arm}").into());
        }
        hashes.push(host);
    }
    if lines {
        let omitted = row(rows, view, "glass-omitted")?;
        for name in ["glass-red", "glass-blue", "glass-plain"] {
            let glass = row(rows, view, name)?;
            if glass[4] != omitted[4] || glass[5] != "-" {
                return Err("glass no-effect control changed".into());
            }
        }
    }
    Ok(hashes)
}

fn trial(fields: &[&str], amount: f64, hashes: &[&str], i: usize, metric: Option<f64>) -> Result {
    if let Some(expected) = metric {
        if fields[3].parse::<f64>()? != expected || fields[4].parse::<f64>()? != amount / expected {
            return Err("incorrect local or root metric conversion".into());
        }
    } else if fields[3] != "-" || fields[4] != "-" {
        return Err("unexpected metric in ordinary length".into());
    }
    if fields[5].parse::<u64>()? <= 8
        || fields[6].parse::<u64>()? <= 8
        || fields[7] != hashes[i]
        || fields[8] != hashes[2]
    {
        return Err("stale Apple rewrite or ineffective removal".into());
    }
    Ok(())
}

pub(super) fn validate(source: &str, scores: &str, lines: bool) -> Result<Findings> {
    let rows = sources(source, lines)?;
    let (prefix, property, amounts) = if lines {
        ("lines", "fontLeading", [8., 16.])
    } else {
        ("tiles", "overflowClipRadius", [40., 88.])
    };
    let forms: Vec<String> = if lines {
        UNITS.map(|u| format!("length:{u}")).into()
    } else {
        lengths()
            .chain(["token".into(), "inherit".into()])
            .collect()
    };
    let mut seen = BTreeMap::new();
    for line in scores.lines().skip(1) {
        let parts: Vec<_> = line.split('\t').collect();
        if parts.len() != 9 || seen.insert((parts[0], parts[1], parts[2]), parts).is_some() {
            return Err(format!("bad trial {line}").into());
        }
    }
    let mut findings = BTreeMap::new();
    for view in VIEWS {
        let hashes = controls(&rows, view, lines)?;
        for (i, arm) in ["given", "other"].iter().enumerate() {
            let case = format!("{prefix}-{arm}");
            for form in &forms {
                let label = if lines {
                    form.trim_start_matches("length:")
                } else {
                    form.as_str()
                };
                let values = seen
                    .get(&(view, case.as_str(), label))
                    .ok_or_else(|| format!("missing {view} {case} {label}"))?;
                trial(
                    values,
                    amounts[i],
                    &hashes,
                    i,
                    basis(form.trim_start_matches("length:"), false),
                )?;
                let note = if lines {
                    format!(
                        "same picture as the proven TextKit explicit gaps with 8 and 16 pt expressed in {label}"
                    )
                } else if form == "length:dp" {
                    "shown in SwiftUI descendant tiles clipped at 40 and 88 pt".into()
                } else {
                    format!(
                        "same picture as the proven SwiftUI overflow tiles with 40 and 88 pt expressed as {form}"
                    )
                };
                findings.insert(format!("style.{property}={form}"), note);
            }
        }
    }
    if seen.len() != forms.len() * 8 {
        return Err("unexpected Apple trials".into());
    }
    Ok(findings)
}

pub(super) fn read(dir: &Path, lines: bool) -> Result<Findings> {
    let table = if lines { "scores.tsv" } else { "forms.tsv" };
    validate(
        &fs::read_to_string(dir.join("sources.tsv"))?,
        &fs::read_to_string(dir.join(table))?,
        lines,
    )
}
