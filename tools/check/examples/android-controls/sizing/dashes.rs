use super::*;
// A missing gap is an explicit zero. Test an override separately from
// deleting the only declaration, which restores a renderer default instead.
fn overlay(win: &Window, v: &Version) -> Result<(V, V)> {
    let control = context(model(win.inputs, "turn_gap_omitted", win.screen)?)?;
    let property = "borderDashGap";
    let original = field(&control);
    let supplied = field(&v.copy);
    let gap = &original["style"][index(original, property)?];
    ensure!(
        gap["value"] == json!({"kind":"length","unit":"dp","value":0}),
        "unexpected gap default"
    );
    let others = |node: &V| -> Result<Vec<V>> {
        Ok(list(&node["style"])?
            .iter()
            .filter(|d| d["property"] != property)
            .map(|d| json!([d["property"], d["value"]]))
            .collect())
    };
    ensure!(
        others(original)? == others(supplied)?,
        "overlay changes other declarations"
    );
    let one = &supplied["style"][index(supplied, property)?];
    ensure!(one["value"]["unit"] == v.unit, "wrong overlay unit");
    let mut copy = control.clone();
    styles(field_mut(&mut copy))?.push(one.clone());
    let mut off = copy.clone();
    styles(field_mut(&mut off))?
        .retain(|d| d["property"] != property || d["value"]["unit"] != v.unit);
    ensure!(off == control, "default not restored");
    Ok((copy, off))
}
struct Trial {
    property: &'static str,
    phase: &'static str,
    id: String,
    name: String,
    unit: &'static str,
    basis: f64,
    value: f64,
    regular: String,
    regular_error: usize,
    omitted: String,
}

pub fn measure(win: &Window) -> Result<Vec<V>> {
    let mut docs = Docs::new();
    let mut trials = vec![];
    for (kind, property, _, _) in STROKES {
        let source = |p: &str| format!("turn_{kind}_{p}");
        let fallback = if win.screen.2 == 1 { "regular" } else { "thin" };
        for p in ["one", "two", "omitted", "zero"] {
            let name = source(p);
            let sdk = image(&win.sdk, &name)?;
            sdk.same(&image(&win.out, &name)?)?;
            sdk.same(&image(&win.out, &format!("{name}_context"))?)?;
        }
        let regular = source(fallback);
        let reference = image(&win.out, &regular)?;
        reference.same(&image(&win.out, &format!("{regular}_context"))?)?;
        let regular_error = reference.diff(&image(&win.sdk, &regular)?)?;
        image(&win.sdk, &source("omitted"))?.same(&image(&win.sdk, &source("zero"))?)?;
        let phases = ["one", "two", "omitted", fallback];
        for (i, p) in phases.iter().enumerate() {
            for q in &phases[..i] {
                image(&win.sdk, &source(p))?.effect(&image(&win.sdk, &source(q))?)?;
            }
        }
        for phase in ["one", "two"] {
            let name = source(phase);
            let doc = context(model(win.inputs, &name, win.screen)?)?;
            if phase == "one" {
                lengths::negatives(&mut docs, kind, &doc)?;
            }
            let versions = versions(
                &doc,
                property,
                &report(&win.out, &format!("{name}_context"))?,
            )?;
            ensure!(
                versions.iter().map(|v| v.unit).eq(UNITS),
                "missing metric variant"
            );
            for v in versions {
                let id = format!("{name}_{}", v.unit);
                if kind == "gap" {
                    let (over, off) = overlay(win, &v)?;
                    docs.insert(format!("{id}_overlay"), over);
                    docs.insert(format!("{id}_off"), off);
                }
                docs.insert(id.clone(), v.copy);
                docs.insert(format!("{id}_removed"), v.off);
                trials.push(Trial {
                    property,
                    phase,
                    id,
                    name: name.clone(),
                    unit: v.unit,
                    basis: v.basis,
                    value: v.value,
                    regular: regular.clone(),
                    regular_error,
                    omitted: source("omitted"),
                });
            }
        }
    }
    win.renderer.draw(&win.dest, win.screen, &docs)?;
    for (kind, property, _, _) in STROKES {
        lengths::validate_negatives(&docs, &win.dest, kind, property)?;
    }
    trials.into_iter().map(|t| score(win, t)).collect()
}

fn score(win: &Window, t: Trial) -> Result<V> {
    let restore = |base: &str, suffix: &str| {
        restored(
            &report(&win.out, &format!("{base}_context"))?,
            &report(&win.dest, &format!("{}{suffix}", t.id))?,
        )
    };
    restore(&t.name, "")?;
    restore(&t.regular, "_removed")?;
    let actual = image(&win.dest, &t.id)?;
    let off = image(&win.dest, &format!("{}_removed", t.id))?;
    let sdk = image(&win.sdk, &t.name)?;
    let direct = actual.diff(&sdk)?;
    actual.same(&sdk)?;
    off.same(&image(&win.out, &t.regular)?)?;
    let fallback = off.diff(&image(&win.sdk, &t.regular)?)?;
    ensure!(fallback == t.regular_error, "fallback changed");
    let omitted = image(&win.sdk, &t.omitted)?;
    let omission = off.diff(&omitted)?;
    let changed = actual.effect(&off)?;
    let mut default = V::Null;
    if t.property == "borderDashGap" {
        restore(&t.name, "_overlay")?;
        restore(&t.omitted, "_off")?;
        image(&win.dest, &format!("{}_overlay", t.id))?.same(&sdk)?;
        default = json!(image(&win.dest, &format!("{}_off", t.id))?.diff(&omitted)?);
        ensure!(default == 0, "gap default changed");
    }
    let mut errors = vec![];
    if fallback != 0 {
        errors.push("regular control differs from SDK");
    }
    if omission != 0 {
        errors.push("single deletion differs from SDK omission");
    }
    Ok(json!({
        "key": win.key, "property": t.property, "phase": t.phase, "unit": t.unit,
        "basis": numeric(t.basis), "value": numeric(t.value), "regularError": t.regular_error,
        "direct": direct, "fallback": fallback, "omission": omission, "changed": changed,
        "restoredDefault": default, "failure": errors.join(" and ")
    }))
}
