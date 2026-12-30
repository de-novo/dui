use super::{Result, Value, js, json, measure::AXES, rows::UNPAIRED};
use crate::audit::unverified::UNVERIFIED;
use std::{collections::HashSet, io::Write};

pub fn select(row: &Value, keys: &[&str]) -> Value {
    keys.iter()
        .filter_map(|&key| row.get(key).map(|v| (key.to_owned(), v.clone())))
        .collect()
}

fn shares(rows: &[&Value], threshold: f64) -> Value {
    let mut result = json!({});
    for key in AXES.into_iter().chain(["all"]) {
        let count = rows
            .iter()
            .filter(|row| {
                let value = if key == "all" {
                    &row["maxAbsDelta"]
                } else {
                    &row["deltas"][key]
                };
                value.as_f64().is_some_and(|v| v.abs() <= threshold)
            })
            .count();
        result[key] =
            json!({"count": count, "share": js::number(count as f64/rows.len().max(1) as f64)});
    }
    result
}

fn backgrounds(rows: &[&Value]) -> Value {
    let mut properties = json!({});
    let (mut matching, mut mismatched, mut skipped) = (0, 0, 0);
    for bg in rows.iter().filter_map(|row| row.get("background")) {
        if bg["comparable"] == false {
            skipped += 1;
        } else if bg["equal"] == false {
            mismatched += 1;
            for key in js::items(&bg["mismatches"])
                .iter()
                .filter_map(Value::as_str)
            {
                properties[key] = (properties[key].as_u64().unwrap_or_default() + 1).into();
            }
        } else {
            matching += 1;
        }
    }
    json!({
        "compared": matching+mismatched,
        "matching": matching,
        "mismatched": mismatched,
        "notComparable": skipped,
        "properties": properties
    })
}

fn top(rows: &[&Value], roots: bool) -> Vec<Value> {
    let key = if roots {
        "localMaxAbsDelta"
    } else {
        "maxAbsDelta"
    };
    let mut ranked: Vec<_> = rows
        .iter()
        .filter(|r| !roots || r["geometryClassification"] == "root-cause")
        .collect();
    ranked.sort_by(|a, b| js::number_or(&b[key], 0.).total_cmp(&js::number_or(&a[key], 0.)));
    ranked
        .into_iter()
        .take(20)
        .map(|r| {
            if !roots {
                return select(
                    r,
                    &[
                        "nodeId",
                        "tag",
                        "maxAbsDelta",
                        "deltas",
                        "renderer",
                        "oracle",
                        "machineFonts",
                    ],
                );
            }
            let mut row = select(
                r,
                &[
                    "nodeId",
                    "tag",
                    "textSnippet",
                    "deltas",
                    "maxAbsDelta",
                    "localMaxAbsDelta",
                    "independentParentFrame",
                    "machineFonts",
                ],
            );
            for field in ["relativeToParent", "previousSiblingOffset"] {
                if let Some(d) = r[field].get("deltas") {
                    row[format!("{field}Deltas")] = d.clone();
                }
            }
            row
        })
        .collect()
}

pub fn finish(report: &mut Value) {
    let rows = js::items(&report["rows"]);
    let compared: Vec<_> = rows.iter().filter(|r| r["deltas"].is_object()).collect();
    let relative: Vec<_> = js::items(&report["relativeRows"]).iter().collect();
    let exclusions = js::items(&report["relativeExclusions"]);
    let roots = relative
        .iter()
        .map(|r| js::text(&r["rootNodeId"]))
        .collect::<HashSet<_>>();
    let unpaired = exclusions
        .iter()
        .filter(|r| r["excluded"] == UNPAIRED)
        .map(|r| js::text(&r["rootNodeId"]))
        .collect::<HashSet<_>>();
    let positions = js::items(&report["positioningExclusions"]);
    let inherited = positions.iter().filter(|r| r["inherited"] == true).count();
    let class = |name: &str| {
        compared
            .iter()
            .filter(|r| r["geometryClassification"] == name)
            .count()
    };
    let mut summary = json!({
        "visibleOracleElements": rows.len(), "compared": compared.len(),
        "rendererMissing": rows.iter().filter(|r|r["missingRendererBox"]==true).count(),
        "unverifiedLegacyUnseededReference": report["referenceDeterminism"]["excludedRows"],
        "unverifiedFontEvidence": rows.iter().filter(|r|r["fontEvidence"]=="unknown").count(),
        "unverifiedPosition": positions.len(), "unverifiedPositionRoots": positions.len()-inherited, "unverifiedPositionDescendants": inherited,
        "relative": {"compared": relative.len(), "within2px": shares(&relative,2.), "within4px": shares(&relative,4.), "roots": roots.len(), "exclusions": exclusions.len(), "unpairedRoots": unpaired.len()},
        "within2px": shares(&compared,2.), "within4px": shares(&compared,4.),
        "rootCauseCount": class("root-cause"), "inheritedDriftCount": class("inherited-drift"), "unclassifiedCount": class("unclassified"),
        "background": backgrounds(&compared)
    });
    for u in &UNVERIFIED {
        summary[u.count] = rows
            .iter()
            .filter(|r| r["unverified"] == u.reason)
            .count()
            .into();
    }
    let machine = compared
        .iter()
        .filter(|r| r["machineFonts"].is_array())
        .count();
    if machine > 0 {
        summary["comparedWithMachineFonts"] = machine.into();
    }
    let worst = top(&compared, false);
    let causes = top(&compared, true);
    report["worst"] = worst.into();
    report["topRootCauses"] = causes.into();
    report["summary"] = summary;
}

fn pct(value: &Value) -> String {
    let percent = js::number_or(&value["share"], 0.) * 100.;
    let rounded = if (percent * 4.).fract() == 0. {
        js::round(percent * 10.) / 10.
    } else {
        percent
    };
    format!("{rounded:.1}%")
}

pub fn print(report: &Value, out: &mut impl Write) -> Result {
    let s = &report["summary"];
    let r = &s["relative"];
    let b = &s["background"];
    let a = &report["alignment"];
    let color = &report["colorScheme"];
    write!(
        out,
        "geometry compared {}/{}",
        s["compared"], s["visibleOracleElements"]
    )?;
    for u in &UNVERIFIED {
        write!(out, "; unverified ({}) {}", u.reason, s[u.count])?;
    }
    write!(
        out,
        "; unverified (legacy unseeded reference) {}; unverified (unresolved position) {}",
        s["unverifiedLegacyUnseededReference"], s["unverifiedPosition"]
    )?;
    let within = |key: &str| pct(&s["within2px"][key]);
    write!(
        out,
        "; within 2px all {} (x {}, y {}, width {}, height {}); within 4px all {}",
        within("all"),
        within("x"),
        within("y"),
        within("width"),
        within("height"),
        pct(&s["within4px"]["all"])
    )?;
    write!(
        out,
        "; relative compared {}; relative within 4px all {}; relative exclusions {}",
        r["compared"],
        pct(&r["within4px"]["all"]),
        r["exclusions"]
    )?;
    write!(
        out,
        "; root causes {}; inherited drift {}; backgrounds matching {}/{}; backgrounds not comparable {}",
        s["rootCauseCount"],
        s["inheritedDriftCount"],
        b["matching"],
        b["compared"],
        b["notComparable"]
    )?;
    writeln!(
        out,
        "; color scheme {} ({}); paired {}/{}; tag mismatches {}; low confidence {}",
        js::text(&color["scheme"]),
        js::text(&color["detail"]),
        a["paired"],
        a["modelElements"],
        a["tagMismatches"],
        a["lowConfidence"]
    )?;
    if let Some(rows) = s["comparedWithMachineFonts"].as_u64() {
        writeln!(
            out,
            "{rows} compared rows have text in a font that the page does not bring; their differences can come from the font and not from the layout"
        )?;
    }
    for (field, label, delta) in [
        ("topRootCauses", "root", "localMaxAbsDelta"),
        ("worst", "worst", "maxAbsDelta"),
    ] {
        for row in js::items(&report[field]).iter().take(10) {
            let local = if label == "root" { "local " } else { "" };
            let d = &row["deltas"];
            let deltas = AXES
                .map(|key| format!("\"{key}\":{}", js::text(&d[key])))
                .join(",");
            write!(
                out,
                "{label} {} {}: {local}max {}px deltas={{{deltas}}}",
                js::text(&row["tag"]),
                js::text(&row["nodeId"]),
                js::two_decimals(js::number_or(&row[delta], 0.))
            )?;
            if row["machineFonts"].is_array() {
                write!(out, " machineFonts={}", row["machineFonts"])?;
            }
            if label == "root" {
                write!(out, " text={}", row["textSnippet"])?;
            }
            writeln!(out)?;
        }
    }
    Ok(())
}
