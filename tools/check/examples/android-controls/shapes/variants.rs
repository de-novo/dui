use super::*;
fn metrics<'a>(doc: &V, c: &Case, r: &'a V) -> Result<&'a V> {
    let own = &r["fontUnits"]["layout.0"];
    let top = &r["fontUnits"]["root"];
    if !c.marker() {
        measured(doc, c.property, r)?;
        return Ok(own);
    }
    // Bullet controls have a real line containing a single invisible space.
    ready(r)?;
    ensure!(
        top.is_object() && top.get("unavailable").is_none(),
        "missing root face"
    );
    if let Some(reason) = own.get("unavailable") {
        ensure!(
            reason == "line differs from the natural line",
            "unexpected marker failure"
        );
        return Ok(own);
    }
    ensure!(
        own["family"] == FACE
            && positive(&own["size"])? == 16.
            && top["family"] == FACE
            && positive(&top["size"])? == 18.,
        "wrong marker face"
    );
    for unit in UNITS {
        let basis = positive(&own[unit])?;
        if let Some(local) = unit.strip_prefix('r') {
            ensure!(basis == positive(&top[local])?, "wrong root basis");
        }
    }
    Ok(own)
}
fn choices(c: &Case, screen: Screen, base: &V) -> Result<(Docs, Vec<V>)> {
    let doc = document(c, screen)?;
    let own = metrics(&doc, c, base)?;
    let expected = remove(&doc, c.property, "length:dp");
    let mut docs = Docs::new();
    let mut trials = vec![];
    for unit in forms() {
        let form = form(unit);
        let mut row =
            json!({"key":key(screen),"name":c.name,"property":c.property,"form":form,"reasons":[]});
        let mut copy = doc.clone();
        let d = styles(field_mut(&mut copy))?
            .iter_mut()
            .rfind(|d| d["property"] == c.property)
            .ok_or("missing declaration")?;
        ensure!(
            d["value"] == json!({"kind":"length","unit":"dp","value":c.amount}),
            "wrong starting length"
        );
        let n = f64::from(c.amount);
        let basis = if UNITS.contains(&unit) {
            if let Some(reason) = own.get("unavailable") {
                row["reasons"] = json!([reason]);
                trials.push(row);
                continue;
            }
            Some(positive(&own[unit])?)
        } else {
            None
        };
        d["value"] = if let Some(b) = basis {
            json!({"kind":"length","unit":unit,"value":numeric(n/b)})
        } else {
            sizing::equivalent(unit, n, 16., 18., screen)?
        };
        let off = remove(&copy, c.property, &form);
        ensure!(
            model::has(field(&copy), c.property, &form)
                && !model::has(field(&off), c.property, &form),
            "failed deletion {form}"
        );
        let collision = unit == "px" && model::has(field(&expected), c.property, &form);
        ensure!(collision || off == expected, "unrelated change {form}");
        let deleted = deletion(collision);
        if let Some(previous) = docs.get(deleted) {
            ensure!(previous == &off, "different deletion models");
        } else {
            docs.insert(deleted.into(), off);
        }
        docs.insert(form, copy);
        row["collision"] = json!(collision);
        row["basis"] = json!(basis.map(numeric));
        trials.push(row);
    }
    Ok((docs, trials))
}
fn deletion(collision: bool) -> &'static str {
    if collision {
        "default_removed"
    } else {
        "override_removed"
    }
}
pub(super) fn measure(dir: &Path, screen: Screen, renderer: &Renderer) -> Result<Vec<V>> {
    let key = key(screen);
    let sdk = dir.join("sdk").join(&key);
    let out = dir.join("dui").join(&key);
    let mut rows = vec![];
    for c in cases().into_iter().filter(|c| c.arm() && c.kind != "round") {
        let dest = dir.join("variants").join(&key).join(&c.name);
        let base = report(&out, &c.name)?;
        let omitted = format!("{}_omitted", c.kind);
        let omitted_report = report(&out, &omitted)?;
        let (docs, trials) = choices(&c, screen, &base)?;
        renderer.draw(&dest, screen, &docs)?;
        let target = image(&sdk, &c.name)?;
        let fallback = image(&sdk, &omitted)?;
        for mut row in trials {
            if row.get("collision").is_none() {
                rows.push(row);
                continue;
            }
            let form = word(&row["form"])?;
            let deleted = deletion(row["collision"] == true);
            let actual = image(&dest, form)?;
            let off = image(&dest, deleted)?;
            let mut reasons = vec![];
            for (reference, variant) in [(&base, form), (&omitted_report, deleted)] {
                if restored(reference, &report(&dest, variant)?).is_err() {
                    reasons.push(format!("{variant} report differs"));
                }
            }
            row["direct"] = json!(actual.diff(&target)?);
            row["removed"] = json!(off.diff(&fallback)?);
            row["effect"] = json!(actual.diff(&off)?);
            row["reasons"] = json!(reasons);
            rows.push(row);
        }
    }
    Ok(rows)
}

#[test]
fn variants_preserve_defaults_and_block_only_unavailable_units() -> Result<()> {
    let mut report =
        json!({"open":[],"unresolved":[],"unrenderable":[],"boxes":[{"id":"layout.0"}]});
    for (id, size) in [("root", 18), ("layout.0", 16)] {
        let mut metrics = json!({"family":FACE,"size":size});
        for unit in UNITS {
            metrics[unit] = json!(9);
        }
        report["fontUnits"][id] = metrics;
    }
    let mut arms = 0;
    for c in cases().into_iter().filter(|c| c.arm() && c.kind != "round") {
        arms += 1;
        let (docs, rows) = choices(&c, WINDOWS[0], &report)?;
        assert_eq!(rows.len(), 33);
        assert_eq!(
            docs.contains_key("default_removed"),
            c.marker() || c.stroke()
        );
        assert!(docs.contains_key("override_removed"));
        if c.marker() {
            let mut blocked = report.clone();
            blocked["fontUnits"]["layout.0"] =
                json!({"unavailable":"line differs from the natural line"});
            let (_, rows) = choices(&c, WINDOWS[0], &blocked)?;
            assert_eq!(
                rows.iter().filter(|r| r.get("collision").is_none()).count(),
                UNITS.len()
            );
        }
    }
    assert_eq!(arms, 12);
    Ok(())
}
