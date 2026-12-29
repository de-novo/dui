use super::*;
pub const EXAMPLES: [&str; 3] = ["empty-default", "empty-6", "empty-10"];
pub const STATES: [&str; 4] = ["empty", "filled", "idle", "disabled"];
pub const AMOUNTS: [&str; 3] = ["default", "6", "10"];
pub fn widgets(inputs: &[V]) -> Result<Vec<V>> {
    let mut raw = vec![];
    for i in inputs {
        require!(
            i["type"] == "material.TextField",
            "expected material.TextField"
        );
        raw.push(json!({"tree":{"type":i["type"],"arguments":i["arguments"],"facts":i["facts"]}}))
    }
    convert("Flutter", &raw)
}
pub fn controls(children: &[V]) -> Result {
    require!(
        children.len() == 3 && writes(&children[0], "caretWidth")?.is_empty(),
        "unexpected default width"
    );
    for (node, width) in children[1..].iter().zip([6, 10]) {
        require!(
            declaration(node, "caretWidth")?["value"]
                == json!({"kind":"length","unit":"dp","value":width})
                && without(node, "caretWidth", "length:dp") == children[0],
            "wrong author width or removal"
        )
    }
    Ok(())
}
pub fn material(input: &V, child: &V, v: View) -> Result<V> {
    let location = &child["location"];
    let mut color = String::from("#");
    for c in arr(&input["surface"])? {
        color.push_str(&format!(
            "{:02x}",
            u8::try_from(c.as_u64().ok_or("invalid color")?)?
        ))
    }
    let say = |p: &str, value: V| json!({"property":p,"value":value,"from":{"syntax":"inline","text":"host","location":location}});
    let px = |p: &str, n: usize| say(p, json!({"kind":"length","unit":"px","value":n}));
    let word = |p: &str, s: &str| say(p, json!({"kind":"keyword","value":s}));
    let mut style = vec![
        word("boxSizing", "border-box"),
        px("width", v.w),
        px("height", v.h),
        say("background", json!({"kind":"color","value":color})),
        word("direction", "column"),
        word("alignItems", "start"),
    ];
    for edge in ["Top", "Bottom", "Start", "End"] {
        style.push(px(&format!("padding{edge}"), 32))
    }
    let root = json!({"kind":"element","id":"root","tag":"div","location":location,"style":style,"children":[child]});
    Ok(json!({
        "schemaVersion": 1,
        "extractor": {"name":"flutter-caret", "version":"1"},
        "files": [{"path":"host", "language":"dart", "sha256":host_hash("material_caret")?}],
        "components": [{"id":"host#field", "name":"field", "location":location, "root":root}],
        "documentStyle": {"rootFontSize":{"value":13, "unit":"px"}, "colorScheme":"light"}
    }))
}
pub fn fields(dir: &Path, v: View) -> Result<Vec<V>> {
    let inputs = EXAMPLES
        .iter()
        .map(|n| read(file(dir, n, "json")))
        .collect::<Result<Vec<_>>>()?;
    let children = widgets(&inputs)?;
    controls(&children)?;
    let columns: Vec<_> = inputs.iter().map(|i| json!({
        "tree": {"tag":"Column", "facts":[{"path":"widgets.DefaultTextStyle.style","value":i["ambient"]}]}
    })).collect();
    let ambient = convert("Flutter", &columns)?;
    let mut docs = vec![];
    for ((input, child), font) in inputs.iter().zip(children).zip(ambient) {
        let mut doc = material(input, &child, v)?;
        let field = &mut tree_mut(&mut doc)["children"][0];
        if field["children"].is_null() {
            field["children"] = json!([])
        }
        require!(field["children"] == json!([]), "expected empty field");
        let fonts: Vec<_> = arr(&font["style"])?
            .iter()
            .filter(|d| d["property"] == "fontFamily" || d["property"] == "fontSize")
            .cloned()
            .collect();
        require!(fonts.len() == 2, "missing ambient font");
        style(tree_mut(&mut doc))?.extend(fonts);
        doc["documentStyle"]["rootFontSize"]["value"] =
            input["ambient"]["fontSize"]["value"].clone();
        docs.push(doc)
    }
    for doc in &docs[1..] {
        let mut copy = doc.clone();
        *tree_mut(&mut copy) = without(tree(doc), "caretWidth", "length:dp");
        require!(copy == docs[0], "author removal differs from SDK omission")
    }
    Ok(docs)
}
pub fn findings(scores: &V) -> Result<ledger::Cells> {
    let scores = arr(scores)?;
    require!(scores.len() == 4, "incomplete caret matrix");
    let mut cells = ledger::Cells::new();
    for v in views() {
        let group = single(
            scores
                .iter()
                .filter(|r| r["w"] == v.w && r["h"] == v.h && r["z"] == v.z),
            "missing or duplicate viewport",
        )?;
        let visible = arr(&group["visible"])?;
        require!(
            visible.len() == 3
                && visible
                    .iter()
                    .all(|n| n.as_u64().is_some_and(|n| n > 8 && n < 1 << 53)),
            "invisible width change"
        );
        let rows = arr(&group["rows"])?;
        require!(rows.len() == 2, "missing width");
        for (row, n) in rows.iter().zip([6., 10.]) {
            require!(arr(row)?.len() == UNITS.len(), "missing unit");
            for (i, u) in UNITS.iter().enumerate() {
                let basis = number(&row[i]["basis"])?;
                require!(
                    row[i]["unit"] == *u
                        && basis > 0.
                        && number(&row[i]["value"])? == n / basis
                        && basis == number(&rows[0][i]["basis"])?,
                    "invalid width conversion"
                );
                cells.insert(
                    format!("style.caretWidth=length:{u}"),
                    "same picture as the proven material.TextField.empty-10 (light) with 10 dp"
                        .into(),
                );
            }
        }
    }
    Ok(cells)
}
fn draw(run: &Run, out: &Path, v: View, docs: &[(String, V)]) -> Result {
    let mut jobs = vec![];
    let mut pairs = vec![];
    for (n, d) in docs {
        let path = file(out, n, "json");
        let expanded = file(out, n, "expanded");
        serde_json::to_writer(fs::File::create_new(&path)?, d)?;
        jobs.push(job(&expanded, &file(out, n, "png"), v, v.z));
        pairs.extend([path, expanded]);
    }
    expand(pairs, None)?;
    run.draw(out.join("jobs.tsv"), jobs)
}
pub fn proof(run: &Run) -> Result<V> {
    let mut scores = vec![];
    for v in views() {
        let dir = run.source.join(v.key());
        let out = run.out.join(v.key());
        fs::create_dir_all(&out)?;
        let docs = fields(&dir, v)?;
        let mut direct: Vec<_> = EXAMPLES
            .iter()
            .zip(&docs)
            .map(|(n, d)| (n.to_string(), d.clone()))
            .collect();
        for (tag, face, _) in NEGATIVES {
            for id in ["case", "root"] {
                direct.push((format!("{tag}{id}"), wrong_face(&docs[2], id, face)?))
            }
        }
        draw(run, &out, v, &direct)?;
        let mut images = vec![];
        for (n, width) in EXAMPLES.into_iter().zip([2., 6., 10.]) {
            let image = v.image(file(&dir, n, "png"))?;
            image.same(&v.image(file(&out, n, "png"))?)?;
            images.push(image);
            let r = report(&out, n)?;
            ready(&r)?;
            let bar = single(bars(&r)?.into_iter(), "expected one caret")?;
            let sdk = read(file(&dir, n, "geometry.json"))?;
            require!(
                number(&bar["width"])? == width
                    && number(&sdk["width"])? == width
                    && number(&sdk["cursor"][2])? == width,
                "wrong caret width"
            )
        }
        for (tag, face, reason) in NEGATIVES {
            for id in ["case", "root"] {
                let r = report(&out, &format!("{tag}{id}"))?;
                require!(
                    r["fontUnits"][id] == json!({"unavailable":reason}),
                    "wrong font failure"
                );
                let bad = wrong_face(&docs[2], id, face)?;
                require!(
                    variants(
                        &bad,
                        &wrong_face(&docs[0], id, face)?,
                        "caretWidth",
                        "case",
                        &r,
                        v
                    )
                    .is_err_and(|e| e.to_string() == "unverified face or glyphs"),
                    "accepted missing face or glyphs"
                )
            }
        }
        let visible = [
            images[2].diff(&images[0])?.1,
            images[2].diff(&images[1])?.1,
            images[1].diff(&images[0])?.1,
        ];
        require!(visible.iter().all(|n| *n > 8), "no visible effect");
        let mut rows = vec![];
        let mut cases = vec![];
        let mut checks = vec![];
        for i in 1..3 {
            let base = EXAMPLES[i];
            let mut row = vec![];
            for item in variants(
                &docs[i],
                &docs[0],
                "caretWidth",
                "case",
                &report(&out, base)?,
                v,
            )? {
                let unit = item.form.trim_start_matches("length:");
                let name = format!("{base}-{unit}");
                for (n, d, expected) in [
                    (name.clone(), item.doc, base),
                    (format!("{name}-removed"), item.removed, EXAMPLES[0]),
                ] {
                    checks.push((n.clone(), expected));
                    cases.push((n, d))
                }
                row.push(json!({"unit":unit,"value":item.amount,"basis":item.basis}))
            }
            rows.push(row)
        }
        draw(run, &out, v, &cases)?;
        for (n, base) in checks {
            restored(&report(&out, base)?, &report(&out, &n)?)?;
            v.image(file(&out, base, "png"))?
                .same(&v.image(file(&out, &n, "png"))?)
                .map_err(|e| format!("Failed {n} at {}: {e}", out.display()))?
        }
        scores.push(json!({"w":v.w,"h":v.h,"z":v.z,"visible":visible,"rows":rows}))
    }
    let scores = json!(scores);
    output::rows(run.out.join("scores.json"), &scores)?;
    Ok(scores)
}
pub fn compare(run: &Run, prior: &Path) -> Result {
    let mut jobs = vec![];
    for v in views() {
        let dir = run.source.join(v.key());
        let names: Vec<_> = STATES
            .iter()
            .flat_map(|s| AMOUNTS.map(|a| format!("{s}-{a}")))
            .collect();
        let inputs = names
            .iter()
            .map(|n| read(file(&dir, n, "json")))
            .collect::<Result<Vec<_>>>()?;
        let children = widgets(&inputs)?;
        for chunk in children.chunks(3) {
            controls(chunk)?
        }
        for mode in ["before", "after"] {
            let out = run.out.join(mode).join(v.key());
            fs::create_dir_all(&out)?;
            let mut pairs = vec![];
            for ((n, i), child) in names.iter().zip(&inputs).zip(&children) {
                let path = file(&out, n, "json");
                let expanded = file(&out, n, "json.expanded");
                save(&path, &material(i, child, v)?)?;
                jobs.push(job(&expanded, &file(&out, n, "png"), v, v.z));
                pairs.extend([path, expanded]);
            }
            expand(pairs, (mode == "before").then_some(prior))?
        }
    }
    run.draw(run.out.join("jobs.tsv"), jobs)?;
    let mut rows = vec![];
    for v in views() {
        for state in STATES {
            rows.extend(score(run, v, state)?)
        }
    }
    output::rows(run.out.join("material.json"), &json!(rows))
}
fn score(run: &Run, v: View, state: &str) -> Result<Vec<V>> {
    let dir = run.source.join(v.key());
    let before = run.out.join("before").join(v.key());
    let after = run.out.join("after").join(v.key());
    let image = |folder: &Path, a: &str| v.image(file(folder, &format!("{state}-{a}"), "png"));
    let normal = image(&dir, "default")?;
    let old = image(&before, "default")?;
    let base = image(&after, "default")?;
    require!(old.count(&base)? == 0, "default pixels changed");
    let focused = matches!(state, "empty" | "filled");
    let mut rows = vec![];
    for (amount, width) in AMOUNTS.into_iter().zip([2., 6., 10.]) {
        let name = format!("{state}-{amount}");
        let sdk = read(file(&dir, &name, "geometry.json"))?;
        require!(
            number(&sdk["width"])? == width && number(&sdk["cursor"][2])? == width,
            "unexpected SDK width"
        );
        let height = number(&sdk["cursor"][3])?;
        let prior = report(&before, &name)?;
        let mut now = report(&after, &name)?;
        for (r, w) in [(&prior, 2.), (&now, width)] {
            ready(r)?;
            let parts = bars(r)?;
            require!(
                parts.len() == usize::from(focused),
                "wrong number of carets"
            );
            if focused {
                require!(
                    number(&parts[0]["width"])? == w && number(&parts[0]["height"])? == height,
                    "wrong caret geometry"
                )
            }
        }
        for b in now["boxes"].as_array_mut().ok_or("missing boxes")? {
            if string(&b["id"])?.ends_with("-caret") {
                b["width"] = json!(2)
            }
        }
        require!(
            prior["texts"] == now["texts"] && same_numbers(&prior["boxes"], &now["boxes"]),
            "unrelated layout changed"
        );
        let native = image(&dir, amount)?;
        let a = image(&before, amount)?;
        let b = image(&after, amount)?;
        let initial = native.diff(&a)?.0;
        let result = native.diff(&b)?.0;
        let changed = a.count(&b)?;
        let expected = if focused {
            (width - 2.) * height * (v.z * v.z) as f64
        } else {
            0.
        };
        require!(
            old.count(&a)? == 0
                && changed as f64 == expected
                && normal.count(&native)? == changed
                && base.count(&b)? == changed,
            "changed pixel area mismatch"
        );
        require!(
            state != "empty" || result["count"] == 0,
            "empty field mismatch"
        );
        require!(
            if changed > 0 {
                number(&result["count"])? < number(&initial["count"])?
            } else {
                result == initial
            },
            "unexpected regression"
        );
        rows.push(json!({"w":v.w,"h":v.h,"z":v.z,"state":state,"amount":amount,"initial":initial,"result":result,"changed":changed}))
    }
    Ok(rows)
}
