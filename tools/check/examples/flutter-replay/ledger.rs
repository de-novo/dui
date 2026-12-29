use super::*;
pub type Cells = BTreeMap<String, String>;
pub fn proofs_path() -> PathBuf {
    root().join("adapters/render-gpui/fixtures/platform-verdicts.json")
}
pub fn fixture(host: &str) -> Result<V> {
    read(root().join(format!("rules/controls/measured/{host}.v1.json")))
}
pub fn verify(host: &str, source: &Path, record: &V) -> Result {
    let mut files = BTreeMap::new();
    if host == "flutter-focus" {
        require!(
            record["cases"] == json!(focus::CASES),
            "changed Flutter cases"
        );
        for (w, h) in SIZES {
            let names: BTreeSet<_> = focus::CASES
                .iter()
                .flat_map(|[_, a, b, c, _]| [*a, *b, *c])
                .collect();
            for name in names {
                for suffix in [".json", ".boxes.json", "-1.png", "-2.png"] {
                    let key = format!("{w}x{h}/controls/{name}{suffix}");
                    files.insert(key.clone(), digest(source.join(key))?);
                }
            }
        }
    } else {
        for v in views() {
            for name in caret::EXAMPLES {
                for ext in ["json", "geometry.json", "png"] {
                    let key = format!("{}/{}/{name}.{ext}", v.size(), v.z);
                    files.insert(key.clone(), digest(source.join(key))?);
                }
            }
        }
    }
    require!(json!(files) == record["inputs"], "changed SDK inputs");
    Ok(())
}
pub fn eligible(cells: &Cells) -> Result {
    let web = read(root().join("rules/render/web.json"))?;
    let allowed: BTreeSet<_> = arr(&web["cells"])?
        .iter()
        .filter(|r| r["status"] == "unsupported" && r["reason"] == "no-official-renderer-proof")
        .filter_map(|r| r["cell"].as_str())
        .collect();
    for k in cells.keys() {
        require!(
            allowed.contains(k.as_str()),
            format!("not a host evidence gap: {k}")
        )
    }
    Ok(())
}
pub fn publish(file: &Path, host: &str, source: &V, cells: Cells) -> Result {
    let mut ledger = if file.try_exists()? {
        read(file)?
    } else {
        json!({"hosts":{},"cells":{}})
    };
    let original = ledger.clone();
    ledger["hosts"]
        .as_object_mut()
        .ok_or("invalid hosts")?
        .insert(
            host.to_owned(),
            json!({"host":host.strip_suffix("@metrics").unwrap_or(host),"source":source,"options":["--metric-lengths"]}),
        );
    let entries = ledger["cells"].as_object_mut().ok_or("invalid cells")?;
    let prefix = format!("{host} ");
    entries.retain(|k, _| !k.starts_with(&prefix));
    for (k, v) in cells {
        entries.insert(format!("{prefix}{k}"), json!(v));
    }
    if ledger == original {
        return Ok(());
    }
    save(file, &ledger)
}
pub fn replay(host: &str, run: &Run) -> Result {
    let record = fixture(host)?;
    verify(host, &run.source, &record)?;
    let cells = if host == "flutter-focus" {
        focus::run(run)?
    } else {
        require!(run.filter.is_none(), "requires the complete caret matrix");
        let scores = caret::proof(run)?;
        require!(
            same_numbers(
                &scores,
                &read(archive("flutter-caret-proof").join("scores.json"))?
            ),
            "changed cursor measurements"
        );
        caret::findings(&scores)?
    };
    if host == "flutter-caret" || run.proofs.is_some() {
        eligible(&cells)?
    }
    if let Some(path) = &run.proofs {
        publish(path, host, &record["source"], cells)?
    }
    Ok(())
}
