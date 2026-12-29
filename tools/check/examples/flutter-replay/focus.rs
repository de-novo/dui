use super::*;
pub type Case = [&'static str; 5];
pub const CASES: [Case; 6] = [
    [
        "lensFocusOffsetX",
        "focusRight",
        "focusZero",
        "focusLeft",
        "case.0.1",
    ],
    [
        "caretCornerRadius",
        "caretSmall",
        "caretSmallNone",
        "caretSmallOther",
        "case.0",
    ],
    [
        "caretCornerRadius",
        "caretRound",
        "caretRoundNone",
        "caretRoundOther",
        "case.0",
    ],
    [
        "caretWidth",
        "caret",
        "caretNoWidth",
        "caretOtherWidth",
        "case.0",
    ],
    [
        "caretHeight",
        "caret",
        "caretNoHeight",
        "caretOtherHeight",
        "case.0",
    ],
    [
        "scrollbarThickness",
        "left",
        "leftNoWidth",
        "leftOtherWidth",
        "case.0",
    ],
];
pub const VERIFIED: [Case; 2] = [CASES[0], CASES[4]];
pub fn folder(base: &Path, [p, g, ..]: Case) -> PathBuf {
    base.join(format!("{g}-{p}"))
}
pub fn classic(node: &V) -> bool {
    node["scrollbar"].is_object()
        || node["children"]
            .as_array()
            .is_some_and(|c| c.iter().any(classic))
}
pub fn controls(dir: &Path, [p, g, off, other, _]: Case) -> Result<Vec<V>> {
    let mut names = vec![g, other];
    if p != "scrollbarThickness" {
        names.push(off)
    }
    let raw = names
        .iter()
        .map(|n| read(file(dir, n, "json")))
        .collect::<Result<Vec<_>>>()?;
    let scrollbar = classic(&raw[0]["tree"]);
    require!(
        raw.iter().all(|i| classic(&i["tree"]) == scrollbar),
        "changed environment"
    );
    let mut trees = convert("Flutter", &raw)?;
    for t in &trees {
        element(t)?
    }
    let omitted = without(&trees[0], p, "length:dp");
    require!(
        trees[0] != omitted
            && trees[1] != trees[0]
            && trees[1..]
                .iter()
                .all(|t| without(t, p, "length:dp") == omitted),
        "invalid Flutter controls"
    );
    trees.insert(2, omitted);
    let source = json!({
        "path": "scripts/platforms/flutter-host/test/focus_controls_test.dart",
        "language": "dart",
        "sha256": host_hash("focus_controls")?
    });
    let mut docs = Vec::new();
    for tree in trees {
        let mut doc = model(&tree, "metric_controls")?;
        doc["files"]
            .as_array_mut()
            .ok_or("missing files")?
            .push(source.clone());
        if scrollbar {
            doc["environment"] = json!({
                "language": "en-US", "languageSource": "state", "scrollbar": {"type": "classic"}
            });
        }
        docs.push(doc);
    }
    Ok(docs)
}
const SIDES: [&str; 4] = ["direct", "changed", "omitted", "control"];
fn named(name: &str, v: View) -> String {
    format!("{name}-{}", v.z)
}
pub fn measure(native: &Path, dir: &Path, case: Case, v: View) -> Result<V> {
    let [p, g, off, other, _] = case;
    let load = |d: &Path, n: &str| v.image(file(d, &named(n, v), "png"));
    let supplied = load(native, g)?;
    let base = load(dir, "direct")?;
    let direct = supplied.diff(&base)?.0;
    let (change, host_change, drawn_change) = {
        let adjusted = load(native, other)?;
        let changed = load(dir, "changed")?;
        (
            adjusted.diff(&changed)?.0,
            supplied.diff(&adjusted)?.1,
            base.diff(&changed)?.1,
        )
    };
    let absent = load(native, off)?;
    let removed = load(dir, "omitted")?;
    let host_off = supplied.diff(&absent)?.1;
    let drawn_off = base.diff(&removed)?.1;
    drop((supplied, base));
    let control = if p == "scrollbarThickness" {
        V::Null
    } else {
        let control = load(dir, "control")?;
        if p != "caretWidth" {
            control.same(&removed)?
        }
        absent.diff(&control)?.0
    };
    Ok(json!({
        "property":p, "given":g, "width":v.w, "height":v.h, "scale":v.z,
        "direct":direct, "change":change, "omission":absent.diff(&removed)?.0,
        "control":control, "hostOff":host_off, "hostChange":host_change,
        "drawnOff":drawn_off, "drawnChange":drawn_change
    }))
}
fn reports(native: &Path, dir: &Path, [p, g, off, other, id]: Case, v: View) -> Result {
    let base = report(dir, &named("direct", v))?;
    for (side, n) in SIDES.into_iter().zip([g, other, off, off]) {
        if side == "control" && p == "scrollbarThickness" {
            continue;
        }
        let r = report(dir, &named(side, v))?;
        ready(&r)?;
        require!(
            same_numbers(
                &json!([rect(&r, "case")?, rect(&r, id)?]),
                &read(file(native, n, "boxes.json"))?
            ),
            format!("box mismatch {n}")
        );
        require!(base["fontUnits"] == r["fontUnits"], "changed font context");
        if p != "scrollbarThickness" {
            restored(&base, &r)?
        }
    }
    Ok(())
}
pub fn exact(r: &V) -> bool {
    ["direct", "change", "omission", "control"]
        .iter()
        .all(|k| r[k]["count"] == 0)
        && ["hostOff", "hostChange", "drawnOff", "drawnChange"]
            .iter()
            .all(|k| r[k].as_u64().is_some_and(|n| n > 8 && n < 1 << 53))
}
pub fn findings(direct: &[V], scores: &[V], selected: &[Case]) -> Result<ledger::Cells> {
    let mut expected = BTreeSet::new();
    for v in views() {
        for &[p, g, ..] in selected {
            let r = single(
                direct.iter().filter(|r| {
                    r["width"] == v.w
                        && r["height"] == v.h
                        && r["scale"] == v.z
                        && r["property"] == p
                        && r["given"] == g
                }),
                "missing or duplicate direct control",
            )?;
            require!(exact(r), "inexact Flutter comparison");
            for u in forms(p) {
                expected.insert(format!("{}/{}/{}/{p}/{g}/{}", v.w, v.h, v.z, label(u)));
            }
        }
    }
    let mut cells = ledger::Cells::new();
    for r in scores {
        let (p, g, f) = (
            string(&r["property"])?,
            string(&r["name"])?,
            string(&r["form"])?,
        );
        require!(
            expected.remove(&format!(
                "{}/{}/{}/{p}/{g}/{f}",
                r["width"], r["height"], r["scale"]
            )),
            "duplicate or unexpected replay"
        );
        let lens = p == "lensFocusOffsetX";
        let (original, other) = if lens { (40., -40.) } else { (14., 18.) };
        if f.strip_prefix("length:")
            .is_some_and(|u| UNITS.contains(&u))
        {
            let b = number(&r["basis"])?;
            require!(
                b > 0.
                    && number(&r["amount"])? == original / b
                    && number(&r["other"])? == other / b,
                "changed metric amount"
            );
        }
        if lens {
            cells.insert(
                format!("style.{p}=length:dp"),
                format!("shown in {g} (dark)"),
            );
        }
        cells.insert(
            format!("style.{p}={f}"),
            format!("same picture as the proven {g} (dark) with {original} dp"),
        );
    }
    require!(expected.is_empty(), "incomplete Flutter replay");
    Ok(cells)
}
pub fn amounts(a: &Variant, b: &Variant) -> Result<V> {
    require!(
        a.form == b.form && a.basis == b.basis,
        "mismatched variants"
    );
    match (a.basis, a.amount, b.amount) {
        (None, None, None) => Ok(json!({})),
        (Some(basis), Some(x), Some(y)) if x.is_finite() && y.is_finite() && x != y => {
            Ok(json!({"basis":basis,"amount":x,"other":y}))
        }
        _ => Err("invalid amount pair".into()),
    }
}
fn redraw(run: &Run, v: View, case: Case, docs: &[V]) -> Result<Vec<V>> {
    let [p, g, _, _, id] = case;
    let dir = folder(&run.out.join(v.size()), case);
    let out = dir.join(format!("equivalents-{}", v.z));
    fs::create_dir(&out)?;
    let mut jobs = vec![];
    let mut checks = vec![];
    let mut schedule = |name: String, d: &V, expected: &str| -> Result {
        let path = file(&out, &name, "json");
        save(&path, d)?;
        jobs.push(job(&path, &file(&out, &name, "png"), v, 1));
        if !expected.is_empty() {
            checks.push((name, named(expected, v)))
        }
        Ok(())
    };
    let mut lists = vec![];
    for (side, doc) in SIDES.iter().zip(docs).take(2) {
        let list = variants(doc, &docs[2], p, id, &report(&dir, &named(side, v))?, v)?;
        for item in &list {
            let key = format!("{side}-{}", item.form.replace(':', "-"));
            schedule(key.clone(), &item.doc, side)?;
            schedule(format!("{key}-omitted"), &item.removed, "omitted")?;
        }
        lists.push(list)
    }
    for (key, face, _) in NEGATIVES {
        schedule(key.into(), &wrong_face(&docs[0], id, face)?, "")?
    }
    run.draw(out.join("draw.tsv"), jobs)?;
    for (key, face, reason) in NEGATIVES {
        verify_negative(
            &wrong_face(&docs[0], id, face)?,
            &wrong_face(&docs[2], id, face)?,
            p,
            id,
            &report(&out, key)?,
            v,
            reason,
        )?
    }
    for (n, base) in checks {
        restored(&report(&dir, &base)?, &report(&out, &n)?)?;
        v.image(file(&dir, &base, "png"))?
            .same(&v.image(file(&out, &n, "png"))?)
            .map_err(|e| format!("Failed comparison for {n}: {e}"))?;
    }
    lists[0]
        .iter()
        .zip(&lists[1])
        .map(|(a, b)| {
            let mut row = amounts(a, b)?;
            for (k, val) in [
                ("property", json!(p)),
                ("name", json!(g)),
                ("width", json!(v.w)),
                ("height", json!(v.h)),
                ("scale", json!(v.z)),
                ("form", json!(a.form)),
            ] {
                row[k] = val
            }
            Ok(row)
        })
        .collect()
}
pub fn run(run: &Run) -> Result<ledger::Cells> {
    let selected: Vec<_> = VERIFIED
        .into_iter()
        .filter(|c| run.filter.as_ref().is_none_or(|f| f == c[1]))
        .collect();
    require!(!selected.is_empty(), "unknown Flutter scene");
    let mut jobs = vec![];
    let mut originals = BTreeMap::new();
    for (w, h) in SIZES {
        let size = format!("{w}x{h}");
        let base = run.out.join(&size);
        let native = base.join("controls");
        fs::create_dir_all(&native)?;
        for item in fs::read_dir(run.source.join(&size).join("controls"))? {
            let item = item?;
            if item.file_type()?.is_file() {
                fs::copy(item.path(), native.join(item.file_name()))?;
            }
        }
        for case in CASES {
            let dir = folder(&base, case);
            fs::create_dir(&dir)?;
            let docs = controls(&native, case)?;
            for (side, doc) in SIDES.into_iter().zip(&docs) {
                let path = file(&dir, side, "json");
                save(&path, doc)?;
                for z in [1, 2] {
                    let v = View { w, h, z };
                    jobs.push(job(&path, &file(&dir, &named(side, v), "png"), v, 1))
                }
            }
            originals.insert((w, case), docs);
        }
    }
    run.draw(run.out.join("jobs.tsv"), jobs)?;
    let mut direct = vec![];
    for v in views() {
        let base = run.out.join(v.size());
        let native = base.join("controls");
        for case in CASES {
            let dir = folder(&base, case);
            reports(&native, &dir, case, v)?;
            direct.push(measure(&native, &dir, case, v)?)
        }
    }
    let archive = archive("flutter-focus-controls");
    output::rows(run.out.join("direct.json"), &json!(direct))?;
    require!(
        json!(direct) == read(archive.join("direct.json"))?,
        "direct or negative control changed"
    );
    let mut scores = vec![];
    for v in views() {
        for &case in &selected {
            require!(
                direct.iter().any(|r| r["property"] == case[0]
                    && r["width"] == v.w
                    && r["scale"] == v.z
                    && exact(r)),
                "inexact Flutter comparison"
            );
            scores.extend(redraw(run, v, case, &originals[&(v.w, case)])?)
        }
    }
    output::rows(run.out.join("scores.json"), &json!(scores))?;
    let cells = findings(&direct, &scores, &selected)?;
    save(run.out.join("findings.json"), &json!(cells))?;
    if run.proofs.is_some() {
        require!(
            same_numbers(&json!(scores), &read(archive.join("scores.json"))?),
            "changed conversion evidence"
        )
    }
    Ok(cells)
}
