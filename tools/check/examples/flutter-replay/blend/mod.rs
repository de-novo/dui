//! Compare every omission against its own SDK tile. The rest of the screen must be unchanged.
use super::*;
mod scene;
#[cfg(test)]
mod tests;
const HOST: &str = "flutter-layers";
const CHECK: &str = "node adapters/render-gpui/scripts/compare-platform-pictures.mjs --host flutter-layers --filter modes --check-ledger";
const TARGETS: [(&str, &str); 13] = [
    ("clear", "clear"),
    ("src", "source"),
    ("dst", "destination"),
    ("srcIn", "source-in"),
    ("dstIn", "destination-in"),
    ("srcOut", "source-out"),
    ("dstOut", "destination-out"),
    ("srcATop", "source-atop"),
    ("dstATop", "destination-atop"),
    ("dstOver", "destination-over"),
    ("xor", "xor"),
    ("plus", "plus"),
    ("modulate", "modulate"),
];
fn cell(mode: &str) -> String {
    format!("style.blendMode={mode}")
}
fn entry() -> V {
    json!({"host":HOST,"source":"Flutter 3.50.4 Canvas.saveLayer from .github/pr-evidence/flutter-layer-blend/{390x844,1440x920}/native at 1x and 2x","options":[]})
}
fn inputs() -> Result<V> {
    let mut files = BTreeMap::new();
    for (w, h) in SIZES {
        for name in [
            "cases.json",
            "facts.jsonl",
            "modes-1.png",
            "omitted-1.png",
            "modes-2.png",
            "omitted-2.png",
        ] {
            let key = format!(".github/pr-evidence/flutter-layer-blend/{w}x{h}/native/{name}");
            files.insert(key.clone(), digest(root().join(key))?);
        }
    }
    Ok(json!(files))
}
fn findings(rows: &V) -> Result<ledger::Cells> {
    let mut expected = BTreeSet::new();
    let mut cells = ledger::Cells::new();
    for v in views() {
        for (_, mode) in TARGETS {
            expected.insert((v.w as u64, v.h as u64, v.z as u64, cell(mode)));
            cells.insert(cell(mode), "shown in modes (both widths and scales)".into());
        }
    }
    for row in arr(rows)? {
        let int = |k: &str| row[k].as_u64().ok_or("invalid layer score");
        require!(
            expected.remove(&(
                int("width")?,
                int("height")?,
                int("scale")?,
                string(&row["cell"])?.to_owned()
            )),
            "duplicate or unexpected result"
        );
        require!(
            (1..1 << 53).contains(&int("changed")?)
                && (9..1 << 53).contains(&int("visible")?)
                && int("maxRGB")? <= 2
                && int("controlMaxRGB")? <= 2,
            "invalid layer effect"
        );
    }
    require!(expected.is_empty(), "incomplete layer evidence");
    Ok(cells)
}
fn check(record: &V, ledger: &V) -> Result {
    require!(
        record["check"] == CHECK && record["inputs"] == inputs()?,
        "changed layer inputs"
    );
    require!(
        ledger["hosts"][HOST] == entry()
            && ledger["hosts"]
                .as_object()
                .ok_or("missing hosts")?
                .values()
                .filter(|h| h["host"] == HOST)
                .count()
                == 1,
        "wrong layer host"
    );
    let actual: BTreeMap<_, _> = ledger["cells"]
        .as_object()
        .ok_or("missing cells")?
        .iter()
        .filter_map(|(k, v)| k.strip_prefix("flutter-layers ").map(|key| (key, v)))
        .collect();
    require!(
        json!(actual) == json!(findings(&record["scores"])?),
        "changed layer findings"
    );
    Ok(())
}
fn check_boxes(r: &V, boxes: &V) -> Result {
    require!(
        r.get("error").is_none()
            && ["open", "unresolved", "unrenderable"]
                .iter()
                .all(|k| r[k] == json!([])),
        "rendering diagnostics"
    );
    let expected = boxes.as_object().ok_or("missing geometry")?;
    require!(arr(&r["boxes"])?.len() == expected.len(), "missing boxes");
    for (id, b) in expected {
        require!(same_numbers(&rect(r, id)?, b), format!("wrong box {id}"))
    }
    Ok(())
}
fn gap(a: &[u8], b: &[u8]) -> Result<u8> {
    require!(a[3] == b[3], "alpha differs");
    Ok(a[0]
        .abs_diff(b[0])
        .max(a[1].abs_diff(b[1]))
        .max(a[2].abs_diff(b[2])))
}
fn compare(v: View, tile: &V, images: [&Image; 4]) -> Result<V> {
    let (w, h) = (v.w * v.z, v.h * v.z);
    for im in images {
        require!(
            (im.w, im.h, im.data.len()) == (w, h, w * h * 4),
            "wrong scene size"
        )
    }
    let [sdk, off, base, removed] = images;
    let physical = |n: &V| -> Result<usize> {
        let x = number(n)? * v.z as f64;
        require!(
            x >= 0. && x.fract() == 0. && x <= w.max(h) as f64,
            "invalid tile"
        );
        Ok(x as usize)
    };
    let (x, y, tw, th) = (
        physical(&tile[0])?,
        physical(&tile[1])?,
        physical(&tile[2])?,
        physical(&tile[3])?,
    );
    require!(
        tw > 0 && th > 0 && x + tw <= w && y + th <= h,
        "tile outside window"
    );
    let (mut changed, mut max, mut control, mut visible) = (0usize, 0u8, 0u8, 0usize);
    for i in 0..w * h {
        let p = |im: &Image| -> [u8; 4] { im.data.as_chunks::<4>().0[i] };
        let (a, b, c, d) = (p(sdk), p(off), p(base), p(removed));
        max = max.max(gap(&a, &c)?);
        let effect = gap(&c, &d)? != 0;
        if !(x..x + tw).contains(&(i % w)) || !(y..y + th).contains(&(i / w)) {
            require!(!effect, format!("different region at pixel {i}"));
            continue;
        }
        require!(effect == (gap(&a, &b)? != 0), "different pixels");
        control = control.max(gap(&b, &d)?);
        if effect {
            changed += 1;
            visible += usize::from(base.outside(i, &d) || removed.outside(i, &c))
        }
    }
    require!(max <= 2, "full GPUI scene differs");
    require!(control <= 2, "omitted layer differs");
    require!(visible > 8, "no visible effect");
    Ok(json!({"changed":changed,"visible":visible,"maxRGB":max,"controlMaxRGB":control}))
}
fn replay(run: &Run) -> Result<V> {
    let mut scores = vec![];
    for (w, h) in SIZES {
        let size = format!("{w}x{h}");
        let native = run.source.join(&size).join("native");
        let dir = run.out.join(size);
        fs::create_dir(&dir)?;
        let cases = read(native.join("cases.json"))?;
        let boxes = &cases["modes"]["boxes"];
        let doc = scene::build(
            &fs::read_to_string(native.join("facts.jsonl"))?,
            &cases,
            w,
            h,
        )?;
        let mut jobs = vec![];
        for (id, mode) in [("modes", "")].into_iter().chain(TARGETS) {
            let mut input = doc.clone();
            if !mode.is_empty() {
                *tree_mut(&mut input) = without(tree(&doc), "blendMode", mode)
            }
            let path = file(&dir, id, "json");
            save(&path, &input)?;
            for z in [1, 2] {
                jobs.push(job(
                    &path,
                    &dir.join(format!("{id}-{z}.png")),
                    View { w, h, z },
                    1,
                ))
            }
        }
        run.draw(dir.join("jobs.tsv"), jobs)?;
        for z in [1, 2] {
            let v = View { w, h, z };
            let draw = |id: &str| -> Result<Image> {
                let name = format!("{id}-{z}");
                check_boxes(&report(&dir, &name)?, boxes)?;
                v.image(file(&dir, &name, "png"))
            };
            let sdk = v.image(native.join(format!("modes-{z}.png")))?;
            let off = v.image(native.join(format!("omitted-{z}.png")))?;
            let base = draw("modes")?;
            for (id, mode) in TARGETS {
                let mut row = compare(v, &boxes[id], [&sdk, &off, &base, &draw(id)?])?;
                row["width"] = json!(w);
                row["height"] = json!(h);
                row["scale"] = json!(z);
                row["cell"] = json!(cell(mode));
                scores.push(row)
            }
        }
    }
    Ok(json!(scores))
}
fn fresh(path: &Path, v: &V) -> Result {
    use std::io::Write;
    writeln!(fs::File::create_new(path)?, "{v:#}")?;
    Ok(())
}
pub fn run(args: &[String], tool: PathBuf) -> Result {
    let flag = |k: &str| args.iter().position(|s| s == k);
    let value = |k: &str| {
        flag(k)
            .and_then(|i| args.get(i + 1))
            .filter(|s| !s.starts_with("--"))
    };
    for k in [
        "--seed", "--look", "--color", "--pixels", "--near", "--scale",
    ] {
        require!(
            flag(k).is_none(),
            format!("fixed comparison settings, remove {k}")
        )
    }
    require!(
        flag("--filter").is_none() || value("--filter").is_some_and(|s| s == "modes"),
        "expected --filter modes"
    );
    for k in ["--out", "--json"] {
        require!(
            flag(k).is_none() || value(k).is_some(),
            format!("expected a path after {k}")
        )
    }
    let base = value("--out").map(PathBuf::from).unwrap_or_else(|| {
        root().join("adapters/render-gpui/target/platform-pictures/flutter-layers")
    });
    fs::create_dir_all(&base)?;
    let out = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(base)?
        .keep();
    let staged = out.join("proofs.json");
    let proof = value("--proofs")
        .map(PathBuf::from)
        .unwrap_or_else(|| staged.clone());
    let scores = value("--json")
        .map(PathBuf::from)
        .unwrap_or_else(|| out.join("scores.json"));
    require!(
        std::path::absolute(&proof)? != std::path::absolute(&scores)?
            && !proof.try_exists()?
            && !scores.try_exists()?,
        "expected separate new outputs"
    );
    let run = Run {
        source: archive("flutter-layer-blend"),
        out,
        tool,
        fonts: root().join("adapters/render-gpui/fonts"),
        proofs: None,
        filter: None,
    };
    let rows = replay(&run)?;
    let cells = findings(&rows)?;
    let record = json!({"check":CHECK,"inputs":inputs()?,"scores":rows});
    if flag("--check-ledger").is_some() {
        let saved = read(run.source.join("attribution.json"))?;
        check(&saved, &read(ledger::proofs_path())?)?;
        require!(record == saved, "Flutter layer measurements changed")
    }
    fresh(&run.out.join("attribution.json"), &record)?;
    fresh(&scores, &rows)?;
    let entries: BTreeMap<_, _> = cells
        .into_iter()
        .map(|(k, v)| (format!("{HOST} {k}"), v))
        .collect();
    let ledger = json!({"hosts":{(HOST):entry()},"cells":entries});
    fresh(&staged, &ledger)?;
    if proof != staged {
        fresh(&proof, &ledger)?
    }
    println!(
        "flutter-layers: 13 cells, 52 individual omissions verified {} {}",
        scores.display(),
        proof.display()
    );
    Ok(())
}
