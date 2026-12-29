//! Diagnostic comparisons. Residuals here never enter the host proof ledger.
use super::*;
fn names(dir: &Path, suffix: &str, count: usize) -> Result<Vec<String>> {
    let mut names = vec![];
    for entry in fs::read_dir(dir)? {
        if let Some(name) = entry?
            .file_name()
            .to_str()
            .and_then(|n| n.strip_suffix(suffix))
        {
            names.push(name.to_string())
        }
    }
    names.sort();
    require!(
        names.len() == count,
        format!("expected {count} {suffix} files in {}", dir.display())
    );
    Ok(names)
}
fn schedule(out: &Path, v: View, jobs: &mut Vec<String>, n: &str, d: &V) -> Result {
    let path = file(out, n, "json");
    save(&path, d)?;
    jobs.push(job(&path, &file(out, n, "png"), v, v.z));
    Ok(())
}
pub fn editable(run: &Run) -> Result {
    let mut jobs = vec![];
    for v in views() {
        let dir = run.source.join(v.key());
        let out = run.out.join(v.key());
        fs::create_dir_all(&out)?;
        let ids = names(&dir, ".png", 58)?;
        let raw = ids
            .iter()
            .map(|n| read(file(&dir, n, "json")))
            .collect::<Result<Vec<_>>>()?;
        for (n, t) in ids.iter().zip(convert("Flutter", &raw)?) {
            element(&t)?;
            let mut add = |name: &str, tree: &V| {
                schedule(&out, v, &mut jobs, name, &model(tree, "caret_controls")?)
            };
            add(n, &t)?;
            if n.ends_with("-wide") {
                add(
                    &format!("{n}-delete"),
                    &without(&t, "caretWidth", "length:dp"),
                )?
            }
            if n.ends_with("-over") {
                add(
                    &format!("{n}-delete"),
                    &without(&t, "caretLayer", "above-text"),
                )?
            }
        }
    }
    run.draw(run.out.join("jobs.tsv"), jobs)?;
    let mut tsv = String::from(
        "width\theight\tdpr\tmodel\treference\tutf16\tsdkField\tsdkCursor\tduiField\tdifferent\toverTwo\tpeak\n",
    );
    let mut square = vec![];
    for v in views() {
        let dir = run.source.join(v.key());
        let out = run.out.join(v.key());
        for n in names(&out, ".png", 66)? {
            let scene = n
                .replace("-wide-delete", "-default")
                .replace("-over-delete", "-implicit");
            let sdk = read(file(&dir, &scene, "geometry.json"))?;
            require!(number(&sdk["dpr"])? == v.z as f64, "wrong SDK dpr");
            let selection = &read(file(&dir, &scene, "json"))?["selection"];
            require!(
                selection["baseOffset"] == selection["extentOffset"],
                "expected collapsed selection"
            );
            let r = report(&out, &n)?;
            ready(&r)?;
            let a = v.image(file(&dir, &scene, "png"))?;
            let b = v.image(file(&out, &n, "png"))?;
            let delta = a.diff(&b)?.0;
            if n.ends_with("-square") {
                square.push(delta["count"].clone())
            }
            if let Some(prefix) = n.strip_suffix("-under") {
                for (folder, image) in [(&dir, &a), (&out, &b)] {
                    require!(
                        image.count(&v.image(file(
                            folder,
                            &format!("{prefix}-implicit"),
                            "png"
                        ))?)?
                            == 0
                            && image.count(&v.image(file(
                                folder,
                                &format!("{prefix}-over"),
                                "png"
                            ))?)?
                                > 0,
                        "wrong layer effect"
                    )
                }
            }
            let csv = |v: &V| -> Result<String> {
                Ok(arr(v)?
                    .iter()
                    .map(|n| number(n).map(|x| x.to_string()))
                    .collect::<Result<Vec<_>>>()?
                    .join(","))
            };
            tsv.push_str(&format!(
                "{}\t{}\t{}\t{n}\t{scene}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                v.w,
                v.h,
                v.z,
                number(&selection["extentOffset"])?,
                csv(&sdk["field"])?,
                csv(&sdk["cursor"])?,
                csv(&rect(&r, "case.0")?)?,
                delta["count"],
                delta["gt2"],
                delta["peak"]
            ));
        }
    }
    fs::write(run.out.join("editable.tsv"), tsv)?;
    require!(
        square.len() == 8 && square.iter().all(|n| n == 0),
        "square control differs"
    );
    Ok(())
}
pub fn widget_layer(mut tree: V, defaults: &V) -> Result<V> {
    let layer = declaration(defaults, "caretLayer")?;
    require!(
        layer["value"] == json!({"kind":"keyword","value":"below-text"}),
        "wrong widget default"
    );
    let field = &mut tree["children"][0];
    let own = declaration(field, "caretLayer")?;
    if own != layer {
        require!(
            own["value"] == json!({"kind":"keyword","value":"above-text"}),
            "unexpected layer"
        );
        let decls = style(field)?;
        let i = decls
            .iter()
            .position(|d| d["property"] == "caretLayer")
            .ok_or("missing layer")?;
        decls.insert(i, layer.clone())
    }
    Ok(tree)
}
pub fn layers(run: &Run) -> Result {
    let mut rows = vec![];
    let phases = ["implicit", "under", "over", "removed", "bare"];
    for v in views() {
        let dir = run.source.join(v.key());
        let out = run.out.join(v.key());
        fs::create_dir_all(&out)?;
        let samples = names(&dir, "-implicit.png", 8)?;
        let mut inputs =
            vec![json!({"tree":{"tag":"input","facts":read(dir.join("defaults.json"))?}})];
        for name in &samples {
            for phase in &phases[..3] {
                inputs.push(read(file(&dir, &format!("{name}-{phase}"), "json"))?)
            }
        }
        let trees = convert("Flutter", &inputs)?;
        let mut jobs = vec![];
        for (name, chunk) in samples.iter().zip(trees[1..].as_chunks::<3>().0.iter()) {
            for t in chunk {
                element(t)?
            }
            let bare = without(&chunk[2], "caretLayer", "above-text");
            let mut cases = chunk
                .iter()
                .cloned()
                .map(|t| widget_layer(t, &trees[0]))
                .collect::<Result<Vec<_>>>()?;
            let removed = without(&cases[2], "caretLayer", "above-text");
            require!(
                cases[0] == cases[1] && cases[0] == removed,
                "widget removal lost default"
            );
            cases.extend([removed, bare]);
            for (phase, t) in phases.iter().zip(cases) {
                schedule(
                    &out,
                    v,
                    &mut jobs,
                    &format!("{name}-{phase}"),
                    &model(&t, "caret_layers")?,
                )?
            }
        }
        run.draw(out.join("jobs.tsv"), jobs)?;
        for name in samples {
            let get = |dir: &Path, p: &str| v.image(file(dir, &format!("{name}-{p}"), "png"));
            let off = get(&dir, "implicit")?;
            let on = get(&dir, "over")?;
            off.same(&get(&dir, "under")?)?;
            get(&out, "removed")?.same(&get(&out, "implicit")?)?;
            let mut differences = vec![];
            for p in phases {
                ready(&report(&out, &format!("{name}-{p}"))?)?;
                let base = if p == "over" { &on } else { &off };
                differences.push(base.count(&get(&out, p)?)?)
            }
            rows.push(json!({"w":v.w,"h":v.h,"z":v.z,"name":name,"changed":on.count(&off)?,"differences":differences}))
        }
    }
    output::rows(run.out.join("layers.json"), &json!(rows))
}
pub fn coverage(r: usize, x: usize, y: usize) -> f64 {
    let r = r as f64;
    (0..128)
        .map(|i| {
            let dy = r - y as f64 - (i as f64 + 0.5) / 128.;
            ((r * r - dy * dy).sqrt() - (r - x as f64 - 1.)).clamp(0., 1.)
        })
        .sum::<f64>()
        / 128.
}
fn fact<'a>(tree: &'a V, path: &str) -> Result<&'a V> {
    Ok(&single(
        arr(&tree["facts"])?.iter().filter(|f| f["path"] == path),
        "missing or duplicate fact",
    )?["value"])
}
fn corner(dir: &Path, out: &Path, name: &str, v: View) -> Result<V> {
    let a = v.image(file(dir, name, "png"))?;
    let b = v.image(file(out, name, "png"))?;
    let tree = &read(file(dir, name, "json"))?["tree"];
    let field = &tree["children"][0];
    let ink = number(&fact(field, "material.TextField.cursorColor")?[0])?;
    let bg = number(&fact(tree, "widgets.Container.color")?[0])?;
    let radius = fact(field, "widgets.EditableText.cursorRadius")?;
    require!(
        radius["x"] == radius["y"] && radius["x"]["unit"] == "dp",
        "expected circular dp radius"
    );
    let physical = |n: &V| -> Result<usize> {
        let x = number(n)? * v.z as f64;
        require!(
            x.fract() == 0. && x >= 0. && x <= a.w.max(a.h) as f64,
            "invalid physical coordinate"
        );
        Ok(x as usize)
    };
    let r = physical(&radius["x"]["value"])?;
    let cursor = &read(file(dir, name, "geometry.json"))?["cursor"];
    let (left, top, w, h) = (
        physical(&cursor[0])?,
        physical(&cursor[1])?,
        physical(&cursor[2])?,
        physical(&cursor[3])?,
    );
    require!(
        2 * r <= w.min(h) && left + w <= a.w && top + h <= a.h,
        "invalid cursor bounds"
    );
    let (mut asymmetric, mut pixels, mut painted, mut area) = (0usize, 0u64, 0u64, 0u64);
    for y in 0..r {
        for x in 0..r {
            let mut samples = BTreeSet::new();
            let expected = (bg + (ink - bg) * coverage(r, x, y)).round() as u8;
            for col in [x, w - 1 - x] {
                for row in [y, h - 1 - y] {
                    let i = 4 * ((top + row) * a.w + left + col);
                    let red = a.data[i];
                    samples.insert(red);
                    pixels += u64::from(a.data[i..i + 4] != b.data[i..i + 4]);
                    painted += u64::from(red.abs_diff(b.data[i]));
                    area += u64::from(red.abs_diff(expected))
                }
            }
            asymmetric += usize::from(samples.len() > 1)
        }
    }
    require!(pixels == a.count(&b)?, "residual outside the four corners");
    Ok(
        json!({"w":v.w,"h":v.h,"z":v.z,"name":name,"r":r,"pixels":pixels,"asymmetric":asymmetric,"paintedRedError":painted,"areaRedError":area}),
    )
}
pub fn corners(run: &Run) -> Result {
    let mut rows = vec![];
    for v in views() {
        let dir = run.source.join(v.key());
        let out = run.out.join(v.key());
        for size in [23, 32] {
            let n = format!("{size}-square.png");
            v.image(dir.join(&n))?.same(&v.image(out.join(&n))?)?;
            for kind in ["round", "smaller"] {
                rows.push(corner(&dir, &out, &format!("{size}-{kind}"), v)?)
            }
        }
    }
    output::rows(run.out.join("corners.json"), &json!(rows))
}
pub fn other(run: &Run) -> Result {
    fs::create_dir_all(&run.out)?;
    let mut jobs = vec![];
    let mut cases = vec![];
    for (platform, scene) in [
        ("GTK", "style-caret_color"),
        ("GTK", "style-caret_ratio"),
        ("Compose", "style.caret_color-focused"),
        ("Flutter", "style.caret_size-material3"),
        ("Flutter", "style.caret_under_text-material3"),
        ("Flutter", "style.caret_over_text-material3"),
    ] {
        let source = root().join(format!(
            "rules/controls/measured/{}-styles.v1.json",
            platform.to_lowercase()
        ));
        let child = &convert(platform, &[read(&source)?["cases"][scene].clone()])?[0];
        for (w, h) in SIZES {
            let raw = read(run.source.join(format!("{w}x{h}/1/empty-default.json")))?;
            let widget = &caret::widgets(std::slice::from_ref(&raw))?[0];
            for z in [1, 2] {
                let v = View { w, h, z };
                let mut doc = caret::material(&raw, widget, v)?;
                tree_mut(&mut doc)["children"] = json!([child]);
                doc["files"][0]["sha256"] = json!(digest(&source)?);
                let n = format!("{platform}-{scene}-{w}-{z}");
                schedule(&run.out, v, &mut jobs, &n, &doc)?;
                cases.push((v, n))
            }
        }
    }
    run.draw(run.out.join("jobs.tsv"), jobs)?;
    let mut results = vec![];
    for (v, n) in cases {
        let r = report(&run.out, &n)?;
        ready(&r)?;
        let image = v.image(file(&run.out, &n, "png"))?;
        results.push(json!({"name":format!("{n}.png"),"pixels":format!("{:x}",Sha256::digest(image.data)),"boxes":r["boxes"],"texts":r["texts"]}))
    }
    output::rows(run.out.join("other.json"), &json!(results))
}
