use super::*;
const EFFECTS: &str = "screen,z,name,width,height,before_pixels,after_pixels,sdk_vs_omitted,dui_vs_omitted,mode,step,min,max,sdk_size,before_size,after_size,sdk_advance,dui_advance,sdk_baseline,dui_baseline,end,ellipsis,count,lineHeight,top,ascent,descent,bottom,available,rejection";
const STEPS: &str = "key,base,property,form,size,expected,pixels,model,deleted,changed,reason";
const DASHES: &str = "key,property,phase,unit,basis,value,regularError,direct,fallback,omission,changed,restoredDefault,failure";
fn csv(path: &Path, columns: &str, rows: &[V]) -> Result<()> {
    let mut text = format!("{columns}\n");
    for row in rows {
        let mut fields = vec![];
        for col in columns.split(',') {
            let s = match &row[col] {
                V::Null => String::new(),
                V::String(s) => s.clone(),
                V::Number(n) => n.to_string(),
                V::Bool(_) | V::Object(_) | V::Array(_) => {
                    return Err(format!("invalid CSV field {col}").into());
                }
            };
            fields.push(if s.contains(['"', ',', '\n', '\r']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            });
        }
        text.push_str(&fields.join(","));
        text.push('\n');
    }
    fs::write(path, text)?;
    Ok(())
}

pub fn direct(row: &V) -> Result<V> {
    let name = word(&row["name"])?;
    let metrics = word(&row["metrics"])?;
    let mut r = json!({"screen":row["screen"],"z":row["z"],"name":name});
    if name.starts_with("invalid_") {
        let lower = metrics.to_ascii_lowercase();
        ensure!(
            lower.starts_with("java.lang.illegalargumentexception: ")
                && lower.contains("auto-size"),
            "unexpected rejection {name}"
        );
        r["rejection"] = json!(metrics);
        return Ok(r);
    }
    let before = &row["prior"];
    let after = &row["after"];
    for (key, value) in [
        ("width", &after["width"]),
        ("height", &after["height"]),
        ("before_pixels", &before["pixels"]),
        ("after_pixels", &after["pixels"]),
        ("sdk_vs_omitted", &row["changed"]),
        ("dui_vs_omitted", &row["effect"]),
    ] {
        number(value)?;
        r[key] = value.clone();
    }
    let kind = name
        .strip_prefix("wide_")
        .or_else(|| name.strip_prefix("turn_"))
        .unwrap_or(name);
    if kind.starts_with("gap_") || kind.starts_with("dash_") {
        ensure!(metrics.is_empty(), "unexpected stroke metrics");
        return Ok(r);
    }
    let fields: Vec<_> = metrics.split(' ').collect();
    ensure!(fields.len() == 16, "invalid SDK metrics {name}");
    let available: Vec<f64> = serde_json::from_str(fields[15])?;
    for (key, text) in [
        "mode",
        "step",
        "min",
        "max",
        "sdk_size",
        "sdk_advance",
        "sdk_baseline",
        "end",
        "ellipsis",
        "count",
        "lineHeight",
        "top",
        "ascent",
        "descent",
        "bottom",
    ]
    .into_iter()
    .zip(fields)
    {
        let n = text.parse::<f64>()?;
        ensure!(n.is_finite(), "invalid metric {key}");
        r[key] = numeric(n);
    }
    if r["mode"] != 0 {
        ensure!(
            available.contains(&number(&r["sdk_size"])?),
            "size not available"
        );
    }
    if name.starts_with("step_") || name.starts_with("device_") {
        let min = number(&r["min"])?;
        let max = number(&r["max"])?;
        let step = number(&r["step"])?;
        ensure!(
            r["mode"] == 1
                && available.first() == Some(&min)
                && available
                    .iter()
                    .enumerate()
                    .all(|(i, n)| *n == min + i as f64 * step && *n <= max)
                && available.last().is_some_and(|n| n + step > max),
            "invalid size ladder"
        );
    }
    r["available"] = json!(
        available
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" ")
    );
    for (k, v) in [
        ("before_size", &before["lines"][0]["size"]),
        ("after_size", &after["lines"][0]["size"]),
        ("dui_advance", &after["lines"][0]["advance"]),
        ("dui_baseline", &after["lines"][0]["baseline"]),
    ] {
        number(v)?;
        r[k] = v.clone();
    }
    Ok(r)
}

fn complete(rows: &[V], mut expected: BTreeSet<String>, keys: &[&str]) -> Result<()> {
    for row in rows {
        let id = keys
            .iter()
            .map(|k| {
                row[*k]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| row[*k].to_string())
            })
            .collect::<Vec<_>>()
            .join("/");
        ensure!(expected.remove(&id), "duplicate or unexpected trial {id}");
    }
    ensure!(expected.is_empty(), "missing trials: {}", expected.len());
    Ok(())
}

pub fn write(input: &Path, output: &Path) -> Result<()> {
    let read_rows = |name: &str| -> Result<Vec<V>> {
        Ok(serde_json::from_slice(&fs::read(
            input.join(format!("{name}.json")),
        )?)?)
    };
    let results = read_rows("results")?;
    let steps = read_rows("steps")?;
    let dashes = read_rows("dashes")?;
    let mut a = BTreeSet::new();
    let mut b = BTreeSet::new();
    let mut c = BTreeSet::new();
    let res = sizing()?;
    for screen in WINDOWS {
        let key = key(screen);
        for (name, _) in &res.layouts {
            a.insert(format!("{key}/{name}"));
        }
        for p in ["one", "two"] {
            for width in [104, 132] {
                for unit in sizing::ORDINARY.into_iter().chain(UNITS).chain(["auto"]) {
                    let form = if matches!(unit, "clamp" | "auto") {
                        unit.into()
                    } else {
                        format!("length:{unit}")
                    };
                    b.insert(format!("{key}/step_{width}_{p}/{form}"));
                }
                b.insert(format!("{key}/preset_{width}_{p}/auto"));
            }
            for (_, property, _, _) in STROKES {
                for u in UNITS {
                    c.insert(format!("{key}/{p}/{property}/{u}"));
                }
            }
        }
    }
    complete(&results, a, &["screen", "z", "name"])?;
    complete(&steps, b, &["key", "base", "form"])?;
    complete(&dashes, c, &["key", "phase", "property", "unit"])?;
    let effects = results.iter().map(direct).collect::<Result<Vec<_>>>()?;
    fs::create_dir_all(output)?;
    csv(&output.join("effects.csv"), EFFECTS, &effects)?;
    csv(&output.join("steps.csv"), STEPS, &steps)?;
    csv(&output.join("dashes.csv"), DASHES, &dashes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdk_ladder_and_rejection_match_retained_table() -> Result<()> {
        let mut row = json!({
            "screen":"390x844","z":1,"name":"step_104_one",
            "metrics":"1 7 10 60 10 67.847656 11 14 0 1 11 -11 -9 2 3 [10,17,24,31,38,45,52,59]",
            "prior":{"pixels":341,"lines":[{"size":10}]},
            "after":{"width":104,"height":40,"pixels":318,"lines":[{"size":10,"advance":67.8486328125,"baseline":11}]},
            "changed":824,"effect":804
        });
        let rejected = json!({
            "screen":"390x844","z":1,"name":"invalid_zero",
            "metrics":"java.lang.IllegalArgumentException: The auto-size step granularity (0.0px) is less or equal to (0px)"
        });
        let tmp = tempfile::tempdir()?;
        let path = tmp.path().join("effects.csv");
        csv(&path, EFFECTS, &[direct(&row)?, direct(&rejected)?])?;
        let archive =
            fs::read_to_string(root().join(".github/pr-evidence/android-sizing/effects.csv"))?;
        let expected: Vec<_> = archive
            .lines()
            .filter(|line| {
                line.starts_with("screen,")
                    || line.starts_with("390x844,1,step_104_one,")
                    || line.starts_with("390x844,1,invalid_zero,")
            })
            .collect();
        assert_eq!(fs::read_to_string(path)?, expected.join("\n") + "\n");
        row["metrics"] = json!("1 7 10 60 10 67.847656 11 14 0 1 11 -11 -9 2 3 [10,17]");
        assert!(direct(&row).is_err());
        let keys = BTreeSet::from(["step_104_one".to_owned()]);
        assert!(complete(&[row.clone(), row], keys, &["name"]).is_err());
        Ok(())
    }
}
