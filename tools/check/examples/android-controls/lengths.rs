use super::*;
fn row(g: Group, (w, h, z): Screen, result: Result<V>, limit: usize) -> V {
    let mut r = result
        .unwrap_or_else(|e| json!({"error":e.to_string().chars().take(limit).collect::<String>()}));
    r["w"] = json!(w);
    r["h"] = json!(h);
    r["z"] = json!(z);
    r["layout"] = json!(g.layout);
    r["property"] = json!(g.property);
    r
}

fn compare(
    g: Group,
    screen: Screen,
    sdk: &Path,
    out: &Path,
    originals: Option<&Path>,
) -> Result<V> {
    let images = PHASES
        .iter()
        .map(|p| image(sdk, &g.name(p)))
        .collect::<Result<Vec<_>>>()?;
    for img in &images {
        img.screen(screen)?;
    }
    if let Some(path) = originals {
        images[0].retained(&image(
            path,
            &format!("layout.{}-light@{}x", g.layout, screen.2),
        )?)?;
    }
    let mut issues = Vec::new();
    let mut delta = |name: String, i: usize| -> Result<usize> {
        let r = report(out, &name)?;
        if let Err(err) = ready(&r) {
            let mut found = false;
            for key in ["open", "unrenderable", "unresolved"] {
                for issue in list(&r[key])? {
                    found = true;
                    let text = issue.to_string();
                    if !issues.contains(&text) {
                        issues.push(text);
                    }
                }
            }
            if !found {
                return Err(err);
            }
        }
        images[i].diff(&image(out, &name)?)
    };
    let mut direct = vec![];
    for (i, p) in PHASES.iter().enumerate() {
        direct.push(delta(g.name(p), i)?);
    }
    let deleted = delta(g.name("original") + "-deleted", 2)?;
    let changed = [
        images[0].diff(&images[1])?,
        images[0].diff(&images[2])?,
        images[1].diff(&images[2])?,
    ];
    let mut measured = vec![];
    if g.property != "textFitStep" {
        for (i, p) in PHASES.iter().enumerate() {
            measured.push(delta(g.name(p) + "-context", i)?);
        }
    }
    let mut result =
        json!({"direct":direct,"deleted":deleted,"changed":changed,"measured":measured});
    if !issues.is_empty() {
        result["error"] = json!(issues.join(", "));
    }
    Ok(result)
}

pub fn direct(
    renderer: &Renderer,
    source: &Path,
    out: &Path,
    originals: Option<&Path>,
) -> Result<Vec<V>> {
    let inputs = convert(&source.join("res"), &lengths()?, None)?;
    let mut rows = vec![];
    for screen in WINDOWS {
        let dir = out.join(key(screen));
        let sdk = source.join("sdk").join(key(screen));
        let mut docs = Docs::new();
        for g in groups() {
            for phase in PHASES {
                let name = g.name(phase);
                let doc = model(&inputs, &name, screen)?;
                if phase == "original" {
                    specified(field(&doc), g.property)?;
                    docs.insert(format!("{name}-deleted"), without(&doc, g.property)?);
                }
                if g.property != "textFitStep" {
                    docs.insert(format!("{name}-context"), context(doc.clone())?);
                }
                docs.insert(name, doc);
            }
        }
        renderer.draw(&dir, screen, &docs)?;
        for g in groups() {
            rows.push(row(
                g,
                screen,
                compare(g, screen, &sdk, &dir, originals),
                320,
            ));
        }
    }
    save(out.join("direct.json"), &rows)?;
    Ok(rows)
}

pub fn negatives(docs: &mut Docs, prefix: &str, doc: &V) -> Result<()> {
    for id in IDS {
        for (tag, family, _) in NEGATIVES {
            docs.insert(format!("{prefix}{id}{tag}"), failing(doc, id, family)?);
        }
    }
    Ok(())
}

pub fn validate_negatives(docs: &Docs, out: &Path, prefix: &str, property: &str) -> Result<()> {
    for id in IDS {
        for (tag, _, reason) in NEGATIVES {
            let name = format!("{prefix}{id}{tag}");
            let r = report(out, &name)?;
            reject(&docs[&name], property, &r, id, reason)?;
            ensure!(
                versions(&docs[&name], property, &r).is_err(),
                "unverified face supplied a metric"
            );
        }
    }
    Ok(())
}

fn trial(renderer: &Renderer, inputs: &Inputs, dir: &Path, g: Group, screen: Screen) -> Result<V> {
    let phase = |p| g.name(p) + "-context";
    let name = phase("original");
    let output = dir.join("redraw").join(&name);
    let off = phase("omitted");
    let a = image(dir, &name)?;
    let b = image(dir, &phase("alternate"))?;
    let c = image(dir, &off)?;
    let changed = [a.effect(&b)?, a.effect(&c)?, b.effect(&c)?];
    let mut docs = Docs::new();
    let mut trials = vec![];
    for p in ["original", "alternate"] {
        let doc = context(model(inputs, &g.name(p), screen)?)?;
        if p == "original" {
            negatives(&mut docs, "", &doc)?;
        }
        for v in versions(&doc, g.property, &report(dir, &phase(p))?)? {
            let key = format!("{p}-{}", v.unit);
            docs.insert(format!("{key}-removed"), v.off);
            docs.insert(key.clone(), v.copy);
            trials.push((p, key, v.unit, v.basis, v.value));
        }
    }
    renderer.draw(&output, screen, &docs)?;
    validate_negatives(&docs, &output, "", g.property)?;
    let mut scores = vec![];
    for (p, key, unit, basis, value) in trials {
        let check = || -> Result<()> {
            for (reference, test) in [
                (phase(p), key.clone()),
                (off.clone(), format!("{key}-removed")),
            ] {
                restored(&report(dir, &reference)?, &report(&output, &test)?)?;
                image(dir, &reference)?.same(&image(&output, &test)?)?;
            }
            Ok(())
        };
        scores.push(match check(){
Ok(())=>json!({"p":p,"unit":unit,"basis":numeric(basis),"value":numeric(value)}),
Err(e)=>json!({"p":p,"unit":unit,"error":e.to_string().chars().take(200).collect::<String>()})
});
    }
    Ok(json!({"changed":changed,"scores":scores}))
}

pub fn replay(renderer: &Renderer, source: &Path, out: &Path, rows: &[V]) -> Result<Vec<V>> {
    let inputs = convert(&source.join("res"), &lengths()?, None)?;
    let mut scores = vec![];
    for screen in WINDOWS {
        for g in groups().into_iter().filter(|g| ledger::exact(rows, *g)) {
            scores.push(row(
                g,
                screen,
                trial(renderer, &inputs, &out.join(key(screen)), g, screen),
                300,
            ));
        }
    }
    save(out.join("scores.json"), &scores)?;
    Ok(scores)
}

pub fn check(args: &[String]) -> Result<()> {
    let archive = root().join(ARCHIVE);
    let mut source = archive.join("source");
    let mut base = PathBuf::from("target/android-lengths");
    let mut proofs = None;
    let mut tool = None;
    let mut flags = args.iter().peekable();
    while let Some(flag) = flags.next() {
        let value = |s: Option<&String>| -> Result<PathBuf> {
            Ok(s.filter(|v| !v.starts_with("--"))
                .ok_or_else(|| format!("expected a path after {flag}"))?
                .into())
        };
        match flag.as_str() {
            "--metric-lengths" => (),
            "--host" => ensure!(
                flags.next().is_some_and(|v| v == "android-lengths"),
                "expected android-lengths"
            ),
            "--host-data" => source = value(flags.next())?,
            "--out" => base = value(flags.next())?,
            "--tool" => tool = Some(std::path::absolute(value(flags.next())?)?),
            "--proofs" => {
                proofs = Some(if flags.peek().is_some_and(|f| !f.starts_with("--")) {
                    value(flags.next())?
                } else {
                    root().join(LEDGER)
                })
            }
            _ => return Err(format!("unexpected option {flag}").into()),
        }
    }
    let manifest = read(root().join("rules/controls/measured/android-lengths.v1.json"))?;
    ensure!(
        ledger::fingerprints(&source)? == manifest["inputs"],
        "Android host inputs changed"
    );
    fs::create_dir_all(&base)?;
    let out = tempfile::Builder::new()
        .prefix("proof-")
        .tempdir_in(base)?
        .keep();
    println!("Android control proof directory {}", out.display());
    let fonts = out.join("fonts");
    fs::create_dir(&fonts)?;
    for file in ["DroidSansFallback.ttf", "RobotoMono.ttf"] {
        fs::copy(root().join(GPUI).join("fonts").join(file), fonts.join(file))?;
    }
    fs::copy(
        platform().join("fonts/Roboto-Regular.ttf"),
        fonts.join("Roboto-Regular.ttf"),
    )?;
    let renderer = Renderer {
        tool,
        fonts: Some(fonts),
    };
    let rows = direct(&renderer, &source, &out, None)?;
    ensure!(
        rows == *list(&read(archive.join("direct.json"))?)?,
        "direct comparison changed"
    );
    let scores = replay(&renderer, &source, &out, &rows)?;
    ensure!(
        scores == *list(&read(archive.join("scores.json"))?)?,
        "equivalence results changed"
    );
    let cells = ledger::findings(
        &rows,
        &scores,
        &convert(&source.join("res"), &lengths()?, None)?,
    )?;
    ensure!(
        cells == read(archive.join("findings.json"))?,
        "findings changed"
    );
    println!(
        "{} verified Android lengths",
        cells.as_object().ok_or("invalid findings")?.len()
    );
    if let Some(path) = proofs {
        ledger::publish(&path, &cells)?;
    }
    Ok(())
}
