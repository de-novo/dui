use super::*;
pub const ORDINARY: [&str; 22] = [
    "px", "rem", "em", "pt", "dp", "vw", "vh", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "vmin",
    "vmax", "cqw", "cqh", "cqi", "cqb", "cqmin", "cqmax", "clamp",
];
pub fn equivalent(unit: &str, n: f64, font: f64, root: f64, (w, h, _): Screen) -> Result<V> {
    let amount = match unit {
        "px" | "dp" | "sp" => n,
        "pt" => n * 0.75,
        "rem" => n / root,
        "em" => n / font,
        "clamp" => {
            let bound = json!({"value":numeric(n),"unit":"px"});
            return Ok(json!({"kind":"clamp","min":bound,"max":bound,"preferred":bound}));
        }
        _ => {
            let extent = match unit {
                "vw" | "svw" | "lvw" | "dvw" | "cqw" | "cqi" => w,
                "vh" | "svh" | "lvh" | "dvh" | "cqh" | "cqb" => h,
                "vmin" | "cqmin" => w.min(h),
                "vmax" | "cqmax" => w.max(h),
                _ => return Err("unknown length unit".into()),
            };
            n / f64::from(extent) * 100.
        }
    };
    ensure!(amount.is_finite(), "invalid length basis");
    Ok(json!({"kind":"length","unit":unit,"value":numeric(amount)}))
}

fn control(dir: &Path, name: &str, index: usize) -> Result<f64> {
    let text = fs::read_to_string(dir.join(format!("{name}.txt")))?;
    let n = text
        .trim()
        .split(' ')
        .nth(index)
        .ok_or("missing metric")?
        .parse::<f64>()?;
    ensure!(n.is_finite(), "invalid SDK metric");
    Ok(n)
}
struct Trial {
    base: String,
    property: &'static str,
    form: String,
    id: String,
    removed: String,
    reference: String,
}

fn add(
    docs: &mut Docs,
    trials: &mut Vec<Trial>,
    mut doc: V,
    base: &str,
    property: &'static str,
    form: String,
    value: V,
) -> Result<()> {
    let node = field_mut(&mut doc);
    let i = index(node, property)?;
    node["style"][i]["value"] = value;
    let off = without(&doc, property)?;
    let removed = format!("{base}_removed");
    let id = format!("{base}_{}", form.replace(':', "_"));
    if let Some(prior) = docs.get(&removed) {
        ensure!(prior == &off, "inconsistent deletion");
    } else {
        docs.insert(removed.clone(), off);
    }
    docs.insert(id.clone(), doc);
    let reference = if form == "auto" {
        omission(base)?
    } else {
        base.into()
    };
    trials.push(Trial {
        base: base.into(),
        property,
        form,
        id,
        removed,
        reference,
    });
    Ok(())
}

pub fn measure(win: &Window) -> Result<Vec<V>> {
    let mut docs = Docs::new();
    let mut trials = vec![];
    let mut missing = vec![];
    let z = win.screen.2;
    for width in [104, 132] {
        for phase in ["one", "two"] {
            let base = format!("step_{width}_{phase}");
            let doc = model(win.inputs, &base, win.screen)?;
            let n = control(&win.sdk, &base, 1)? / f64::from(z);
            ensure!(
                specified(field(&doc), "textFitStep")?
                    == &json!({"kind":"length","unit":"sp","value":numeric(n)}),
                "wrong step"
            );
            let mode = format!("mode_{width}_none");
            let size = control(&win.sdk, &mode, 4)?;
            ensure!(
                size == number(&details(&win.out, &mode, z)?["lines"][0]["size"])?,
                "wrong font size"
            );
            let root = positive(&doc["documentStyle"]["rootFontSize"]["value"])?;
            for unit in ORDINARY {
                let value = equivalent(unit, n, size / f64::from(z), root, win.screen)?;
                let form = if unit == "clamp" {
                    "clamp".into()
                } else {
                    format!("length:{unit}")
                };
                add(
                    &mut docs,
                    &mut trials,
                    doc.clone(),
                    &base,
                    "textFitStep",
                    form,
                    value,
                )?;
            }
            let r = report(&win.out, &base)?;
            for unit in UNITS {
                let id = if unit.starts_with('r') {
                    "root"
                } else {
                    "layout.0"
                };
                let reason = word(&r["fontUnits"][id]["unavailable"])?;
                missing.push(json!({"key":win.key,"base":base,"property":"textFitStep","form":format!("length:{unit}"),"reason":reason}));
            }
            for (prefix, property) in [("step", "textFitStep"), ("preset", "textFitSizes")] {
                let name = format!("{prefix}_{width}_{phase}");
                add(
                    &mut docs,
                    &mut trials,
                    model(win.inputs, &name, win.screen)?,
                    &name,
                    property,
                    "auto".into(),
                    json!({"kind":"keyword","value":"auto"}),
                )?;
            }
        }
    }
    win.renderer.draw(&win.dest, win.screen, &docs)?;
    let mut rows = vec![];
    for t in trials {
        let actual = image(&win.dest, &t.id)?;
        let off = image(&win.dest, &t.removed)?;
        let size = details(&win.dest, &t.id, z)?["lines"][0]["size"].take();
        number(&size)?;
        rows.push(json!({
            "key": win.key, "base": t.base, "property": t.property, "form": t.form, "size": size,
            "expected": numeric(control(&win.sdk, &t.reference, 4)?),
            "pixels": actual.diff(&image(&win.sdk, &t.reference)?)?,
            "model": actual.diff(&image(&win.out, &t.reference)?)?,
            "deleted": off.diff(&image(&win.sdk, &omission(&t.base)?)?)?,
            "changed": actual.diff(&off)?
        }));
    }
    rows.extend(missing);
    Ok(rows)
}
