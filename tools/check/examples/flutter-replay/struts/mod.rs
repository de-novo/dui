//! Keep SDK omission separate from removal of a converted declaration.
use super::*;
mod measure;
mod source;
#[cfg(test)]
mod tests;
const PROBES: [&str; 7] = [
    "paragraph",
    "distribution",
    "leading",
    "height",
    "normal",
    "italic",
    "weight",
];
const DRAW: [&str; 5] = ["before", "given", "omitted", "ordered", "removed"];
const SDK: [&str; 5] = ["before", "given", "restored", "cold", "absent"];
fn spec(name: &str) -> Result<(&'static str, &'static str, V, V)> {
    Ok(match name {
        "paragraph" => (
            "leadingDistribution",
            "proportional",
            json!(0.5),
            json!("proportional"),
        ),
        "distribution" => (
            "lineStrutLeadingDistribution",
            "proportional",
            json!(0.5),
            json!("proportional"),
        ),
        "leading" => ("lineStrutLeading", "font", json!(0.3), json!("font")),
        "height" => ("lineStrutLineHeight", "normal", json!(1.5), json!("normal")),
        "normal" => (
            "lineStrutFontStyle",
            "normal",
            json!("italic"),
            json!("normal"),
        ),
        "italic" => (
            "lineStrutFontStyle",
            "italic",
            json!("normal"),
            json!("italic"),
        ),
        "weight" => ("lineStrutFontWeight", "number", json!(400), json!(700)),
        _ => return Err("unknown strut probe".into()),
    })
}
fn first(t: &V) -> &V {
    &t["children"][0]
}
fn controls(probe: &str, before: &V, given: &V) -> Result<[V; 5]> {
    let (p, f, off, on) = spec(probe)?;
    let prior = declaration(first(before), p)?;
    let reset = declaration(first(given), p)?;
    require!(
        first(before)["kind"] == "element"
            && first(given)["kind"] == "element"
            && prior["value"]["value"] == off
            && reset["value"]["value"] == on
            && form(&reset["value"]) == f,
        "unexpected strut control"
    );
    let omitted = without(given, p, f);
    let mut stripped = before.clone();
    style(&mut stripped["children"][0])?.retain(|d| d["property"] != p);
    require!(stripped == omitted, "a second declaration changed");
    let mut ordered = before.clone();
    style(&mut ordered["children"][0])?.push(reset.clone());
    let removed = without(&ordered, p, f);
    require!(
        &removed == if f == "number" { &omitted } else { before },
        "wrong reset fallback"
    );
    Ok([before.clone(), given.clone(), omitted, ordered, removed])
}
fn capture(dir: &Path, name: &str, phase: &str) -> Result<V> {
    read(dir.join(format!("native/{name}-{phase}.json")))
}
fn models(out: &Path) -> Result {
    let mut jobs = vec![];
    for (w, h) in SIZES {
        let dir = out.join(format!("{w}x{h}"));
        let draw = dir.join("dui");
        fs::create_dir_all(&draw)?;
        let mut raw = vec![];
        for p in PROBES {
            let before = capture(&dir, p, "before")?;
            let given = capture(&dir, p, "given")?;
            require!(
                before == capture(&dir, p, "restored")?
                    && before["brightness"] == given["brightness"]
                    && before["fontSize"] == given["fontSize"]
                    && number(&given["fontSize"])? > 0.
                    && matches!(string(&given["brightness"])?, "dark" | "light"),
                "invalid reset or host settings"
            );
            raw.extend([before, given]);
        }
        let trees = convert("Flutter", &raw)?;
        for (i, p) in PROBES.iter().enumerate() {
            let given = &raw[2 * i + 1];
            let hash = source::fingerprint(&dir, p)?;
            for (phase, node) in
                DRAW.into_iter()
                    .zip(controls(p, &trees[2 * i], &trees[2 * i + 1])?)
            {
                let path = draw.join(format!("{p}-{phase}.json"));
                let doc = json!({"schemaVersion":1,"extractor":{"name":"strut-resets","version":"1"},
"documentStyle":{"rootFontSize":{"value":given["fontSize"],"unit":"px"},"colorScheme":given["brightness"]},
"files":[{"path":"host","language":"json","sha256":hash}],
"components":[{"id":"host#scene","name":"scene","location":node["location"],"root":node}]});
                save(&path, &doc)?;
                for z in [1, 2] {
                    jobs.push(job(
                        &path,
                        &draw.join(format!("{p}-{phase}-{z}.png")),
                        View { w, h, z },
                        1,
                    ))
                }
            }
        }
    }
    fs::write(out.join("jobs.tsv"), jobs.join("\n") + "\n")?;
    Ok(())
}
fn hashes(out: &Path) -> Result<V> {
    let mut files = BTreeMap::new();
    for (w, h) in SIZES {
        for p in PROBES {
            for (side, phases) in [("native", SDK), ("dui", DRAW)] {
                for phase in phases {
                    let base = format!("{w}x{h}/{side}/{p}-{phase}");
                    let mut add = |k: String| -> Result {
                        files.insert(k.clone(), digest(out.join(k))?);
                        Ok(())
                    };
                    if side == "native" {
                        add(format!("{base}.json"))?
                    }
                    for z in [1, 2] {
                        add(format!("{base}-{z}.png"))?;
                        if side == "dui" {
                            add(format!("{base}-{z}.png.json"))?
                        }
                    }
                }
            }
        }
    }
    Ok(json!(files))
}
fn validate(r: &V) -> Result {
    let p = string(&r["probe"])?;
    for k in ["control", "set", "fresh"] {
        require!(
            r[k]["rect"] == true && r[k]["width"] == 3 && r[k]["advances"] == 2,
            "failed text geometry"
        )
    }
    require!(
        r["fresh"]["baseline"] == 3
            && r["set"]["baseline"] == if p == "paragraph" { 0 } else { 3 }
            && r["control"]["baseline"] == if p == "leading" { 0 } else { 3 },
        "changed baselines"
    );
    require!(
        r["given"] == r["ordered"]
            && r["before"] == r["removed"]
            && r["precedence"]["changed"] == 0
            && r["reset"]["changed"] == 0,
        "changed reset precedence"
    );
    let visible = |k: &str| r[k]["visible"].as_u64().is_some_and(|n| n > 8);
    require!(
        visible("orderedChange")
            && (p == "leading" || visible("directChange"))
            && visible("sdkColdChange")
            && visible("sdkChange") != (p == "paragraph"),
        "unexpected reset effect"
    );
    require!(
        (0..3).any(|i| r["given"]["lines"][i]["baseline"] != r["before"]["lines"][i]["baseline"]),
        "no baseline change"
    );
    Ok(())
}
pub fn run(mode: &str, args: &[String]) -> Result {
    let original = archive("flutter-strut-resets").canonicalize()?;
    let out = match args.first() {
        Some(path) if path != "--record" => Path::new(path).canonicalize()?,
        _ => original.clone(),
    };
    let record = args.iter().any(|a| a == "--record");
    require!(
        out != original || (!record && mode == "strut-verify"),
        "cannot write the archive"
    );
    if mode == "strut-models" {
        return models(&out);
    }
    let hashes = hashes(&out)?;
    let mut rows = vec![];
    for (w, h) in SIZES {
        for p in PROBES {
            for z in [1, 2] {
                let row = measure::score(&out, p, View { w, h, z })?;
                validate(&row)?;
                rows.push(row)
            }
        }
    }
    let evidence = json!({"hashes":hashes,"rows":rows});
    if out != original {
        save(out.join("results.json"), &evidence)?
    }
    if !record {
        require!(
            same_numbers(&evidence, &read(original.join("results.json"))?),
            "strut evidence changed"
        )
    }
    println!(
        "Checked {} reset comparisons and {} inputs",
        rows.len(),
        hashes.as_object().ok_or("missing hashes")?.len()
    );
    Ok(())
}
