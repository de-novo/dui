use super::*;
pub fn fingerprints(dir: &Path) -> Result<V> {
    let mut files = json!({});
    let mut add = |key: String| -> Result<()> {
        files[&key] = json!(hash(&fs::read(dir.join(&key))?));
        Ok(())
    };
    for g in groups() {
        for phase in PHASES {
            let name = g.name(phase);
            add(format!("res/layout/{name}.xml"))?;
            if g.drawable.is_some() {
                add(format!("res/drawable/{name}.xml"))?;
            }
            for screen in WINDOWS {
                add(format!("sdk/{}/{name}.png", key(screen)))?;
            }
        }
    }
    Ok(files)
}

fn complete(rows: &[V], g: Group, valid: impl Fn(&V) -> bool) -> bool {
    let selected: Vec<_> = rows
        .iter()
        .filter(|r| r["layout"] == g.layout && r["property"] == g.property)
        .collect();
    selected.len() == 4
        && WINDOWS.into_iter().all(|(w, h, z)| {
            let mut found = selected
                .iter()
                .filter(|r| r["w"] == w && r["h"] == h && r["z"] == z);
            found
                .next()
                .is_some_and(|r| r.get("error").is_none() && valid(r))
                && found.next().is_none()
        })
}

pub fn exact(rows: &[V], g: Group) -> bool {
    complete(rows, g, |r| {
        r["deleted"] == 0
            && r["direct"] == json!([0, 0, 0])
            && r["measured"] == json!([0, 0, 0])
            && r["changed"].as_array().is_some_and(|a| {
                a.len() == 3 && a.iter().all(|n| n.as_f64().is_some_and(|x| x > 8.))
            })
    })
}

fn proven(rows: &[V], g: Group, unit: &str, amounts: [f64; 2]) -> bool {
    complete(rows, g, |r| {
        if !r["changed"].as_array().is_some_and(|a| {
            a.len() == 3
                && a.iter().all(|n| {
                    n.as_u64()
                        .is_some_and(|x| (9..=9007199254740991).contains(&x))
                })
        }) {
            return false;
        }
        let Some(scores) = r["scores"].as_array() else {
            return false;
        };
        let mut basis = None;
        for (phase, n) in [("original", amounts[0]), ("alternate", amounts[1])] {
            let mut found = scores
                .iter()
                .filter(|s| s["p"] == phase && s["unit"] == unit);
            let Some(s) = found.next() else {
                return false;
            };
            let Ok(b) = positive(&s["basis"]) else {
                return false;
            };
            let expected = (if unit == "percent" { 100. * n } else { n }) / b;
            if found.next().is_some()
                || s.get("error").is_some()
                || basis.is_some_and(|v| v != b)
                || s["value"].as_f64() != Some(expected)
            {
                return false;
            }
            basis = Some(b);
        }
        true
    })
}

pub fn findings(direct: &[V], scores: &[V], inputs: &Inputs) -> Result<V> {
    let mut cells = json!({});
    for g in groups().into_iter().filter(|g| exact(direct, *g)) {
        let amount = |p| -> Result<f64> {
            let data = &inputs.get(&g.name(p)).ok_or("missing group")?.0;
            let v = specified(&data["node"], g.property)?;
            ensure!(v["unit"] == "dp", "expected dp");
            positive(&v["value"])
        };
        let amounts = [amount("original")?, amount("alternate")?];
        for unit in UNITS.into_iter().chain(g.offset().then_some("percent")) {
            let cell = format!("style.{}=length:{unit}", g.property);
            if cells.get(&cell).is_none() && proven(scores, g, unit, amounts) {
                cells[cell] = json!(format!(
                    "same picture as the proven layout.{} (light) with {} dp",
                    g.layout, amounts[0]
                ));
            }
        }
    }
    let web = read(root().join("rules/render/web.json"))?;
    let allowed: BTreeSet<_> = list(&web["cells"])?
        .iter()
        .filter(|r| r["status"] == "unsupported" && r["reason"] == "no-official-renderer-proof")
        .filter_map(|r| r["cell"].as_str())
        .collect();
    for cell in cells.as_object().ok_or("invalid cells")?.keys() {
        ensure!(
            allowed.contains(cell.as_str()),
            "not a host evidence gap: {cell}"
        );
    }
    Ok(cells)
}

pub fn publish(path: &Path, cells: &V) -> Result<()> {
    let entries = cells.as_object().ok_or("invalid findings")?;
    ensure!(!entries.is_empty(), "no findings");
    let mut ledger = if path.exists() {
        read(path)?
    } else {
        json!({"hosts":{},"cells":{}})
    };
    ensure!(ledger["hosts"].is_object(), "invalid hosts");
    ledger["hosts"]["android-lengths"] = json!({"host":"android-lengths","source":"Android 17 layoutlib 17.1.1, scripts/platforms/android-host/src/dui/host/LengthWindows.java","options":["--metric-lengths"]});
    let values = ledger["cells"].as_object_mut().ok_or("invalid ledger")?;
    values.retain(|key, _| !key.starts_with("android-lengths "));
    for (k, v) in entries {
        values.insert(format!("android-lengths {k}"), v.clone());
    }
    // Preserve the proof writer's field order independently of JSON map ordering.
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Host {
        host: String,
        source: String,
        options: V,
        #[serde(flatten)]
        extra: BTreeMap<String, V>,
    }
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Ledger {
        hosts: BTreeMap<String, Host>,
        cells: V,
        #[serde(flatten)]
        other: BTreeMap<String, V>,
    }
    save(path, &serde_json::from_value::<Ledger>(ledger)?)
}
