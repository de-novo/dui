use super::*;
mod dashes;
mod steps;
pub use steps::{ORDINARY, equivalent};
pub struct Window<'a> {
    renderer: &'a Renderer,
    inputs: &'a Inputs,
    screen: Screen,
    key: String,
    sdk: PathBuf,
    out: PathBuf,
    dest: PathBuf,
}

pub fn measure(renderer: &Renderer, mode: &str, dir: &Path) -> Result<()> {
    let resources = sizing()?;
    let res = dir.join("res");
    let before = if mode == "compare" {
        baseline(&res)?
    } else {
        Inputs::new()
    };
    let mut rows = vec![];
    let (folder, file) = match mode {
        "compare" => ("dui", "results"),
        "dashes" => ("variants", "dashes"),
        "steps" => ("steps", "steps"),
        "positions" => ("positions", "positions"),
        _ => return Err("unknown measurement".into()),
    };
    for z in [1, 2] {
        let inputs = convert(&res, &resources, Some(z))?;
        for screen in WINDOWS.into_iter().filter(|s| s.2 == z) {
            let key = key(screen);
            let window = Window {
                renderer,
                inputs: &inputs,
                screen,
                sdk: dir.join("sdk").join(&key),
                out: dir.join("dui").join(&key),
                dest: dir.join(folder).join(&key),
                key,
            };
            let next = match mode {
                "compare" => compare(&window, &resources, &before)?,
                "positions" => positions(&window, &resources)?,
                "steps" => steps::measure(&window)?,
                "dashes" => dashes::measure(&window)?,
                _ => return Err("unknown measurement".into()),
            };
            rows.extend(next);
            save(dir.join(format!("{file}.json")), &rows)?;
            println!("{} {} measurements", window.key, rows.len());
        }
    }
    Ok(())
}

fn details(dir: &Path, name: &str, z: u32) -> Result<V> {
    let r = report(dir, name)?;
    ready(&r)?;
    let b = list(&r["boxes"])?
        .iter()
        .find(|b| b["id"] == "layout.0")
        .ok_or("missing layout box")?;
    let mut lines = vec![];
    if !b["textLines"].is_null() {
        for line in list(&b["textLines"])? {
            let scale = |n: &V| -> Result<V> { Ok(numeric(number(n)? * f64::from(z))) };
            lines.push(json!({"text":line["text"],"size":scale(&line["style"]["font"]["size"])?,"advance":scale(&line["width"])?,"baseline":scale(&line["baseline"])?}));
        }
    }
    Ok(json!({"width":b["width"],"height":b["height"],"lines":lines}))
}

fn compare(win: &Window, resources: &Resources, before: &Inputs) -> Result<Vec<V>> {
    let mut docs = Docs::new();
    for (name, _) in &resources.layouts {
        if name.starts_with("invalid_") {
            continue;
        }
        let doc = model(win.inputs, name, win.screen)?;
        let short = name.strip_prefix("turn_").unwrap_or(name);
        if short.starts_with("dash_") || short.starts_with("gap_") {
            docs.insert(format!("{name}_context"), context(doc.clone())?);
        }
        if win.inputs.get(name) != before.get(name) {
            docs.insert(format!("{name}_before"), model(before, name, win.screen)?);
        }
        docs.insert(name.clone(), doc);
    }
    win.renderer.draw(&win.out, win.screen, &docs)?;
    let (w, h, z) = win.screen;
    let mut rows = vec![];
    for (name, _) in &resources.layouts {
        let file = win.sdk.join(format!("{name}.txt"));
        let metrics = if file.try_exists()? {
            fs::read_to_string(file)?.trim().to_owned()
        } else {
            String::new()
        };
        let mut row = json!({"screen":format!("{w}x{h}"),"z":z,"name":name,"metrics":metrics});
        if name.starts_with("invalid_") {
            ensure!(
                metrics.starts_with("java.lang.IllegalArgumentException:"),
                "expected SDK rejection {name}"
            );
        } else {
            let sdk = image(&win.sdk, name)?;
            sdk.screen(win.screen)?;
            let read = |id: &str| -> Result<V> {
                let mut v = details(&win.out, id, z)?;
                v["pixels"] = json!(sdk.diff(&image(&win.out, id)?)?);
                Ok(v)
            };
            let after = read(name)?;
            let old = format!("{name}_before");
            row["prior"] = if docs.contains_key(&old) {
                read(&old)?
            } else {
                after.clone()
            };
            row["after"] = after;
            let omitted = omission(name)?;
            row["changed"] = json!(sdk.diff(&image(&win.sdk, &omitted)?)?);
            row["effect"] = json!(image(&win.out, name)?.diff(&image(&win.out, &omitted)?)?);
        }
        rows.push(row);
    }
    Ok(rows)
}

fn omission(name: &str) -> Result<String> {
    Ok(format!(
        "{}_omitted",
        name.rsplit_once('_').ok_or("missing phase")?.0
    ))
}

fn positions(win: &Window, resources: &Resources) -> Result<Vec<V>> {
    let mut docs = Docs::new();
    let mut trials = vec![];
    let pixel = ("glyphPlacement", "pixel");
    let gray = ("glyphSmoothing", "grayscale");
    let hinted = ("glyphHinting", "full");
    for (name, _) in &resources.layouts {
        if ![
            "fixed_",
            "device_",
            "preset_132_omitted",
            "step_132_omitted",
        ]
        .iter()
        .any(|s| name.starts_with(s))
        {
            continue;
        }
        let doc = model(win.inputs, name, win.screen)?;
        for (mode, changes) in [
            ("pixel", &[pixel][..]),
            ("gray", &[gray]),
            ("hinted", &[hinted]),
            ("pixelHinted", &[pixel, hinted]),
            ("pixelGray", &[pixel, gray]),
        ] {
            let mut copy = doc.clone();
            let style = styles(field_mut(&mut copy))?;
            for (property, value) in changes {
                let mut d = style.first().ok_or("missing style")?.clone();
                d["property"] = json!(property);
                d["value"] = json!({"kind":"keyword","value":value});
                style.push(d);
            }
            let id = format!("{name}_{mode}");
            docs.insert(id.clone(), copy);
            trials.push((name, id, mode));
        }
    }
    win.renderer.draw(&win.dest, win.screen, &docs)?;
    let mut rows = vec![];
    for (name, id, mode) in trials {
        let r = report(&win.dest, &id)?;
        let mut issues = vec![];
        for k in ["open", "unresolved", "unrenderable"] {
            issues.extend_from_slice(list(&r[k])?);
        }
        let lines = if issues.is_empty() {
            details(&win.dest, &id, win.screen.2)?["lines"].take()
        } else {
            V::Null
        };
        let positions = fs::read_to_string(win.sdk.join(format!("{name}.txt.positions")))?;
        rows.push(json!({
            "key": win.key, "name": name, "mode": mode, "positions": positions.trim(),
            "issues": issues, "lines": lines, "pixels": image(&win.sdk, name)?.diff(&image(&win.dest, &id)?)?
        }));
    }
    Ok(rows)
}

pub fn reuse(saved: &Path, fresh: &Path) -> Result<()> {
    ensure!(
        sizing()?
            .layouts
            .iter()
            .filter(|(name, _)| !name.starts_with("fixed_"))
            .count()
            == 99,
        "unexpected baseline"
    );
    let mut pairs = vec![];
    for screen in WINDOWS {
        let dir = Path::new("sdk").join(key(screen));
        let previous = saved.join(&dir);
        let current = fresh.join(dir);
        let names = |path: &Path| -> Result<BTreeSet<String>> {
            fs::read_dir(path)?
                .map(|e| Ok(e?.file_name().into_string().map_err(|_| "invalid name")?))
                .collect()
        };
        let files = names(&previous)?;
        let mut expected = names(&current)?;
        expected.retain(|n| !n.starts_with("fixed_") && !n.ends_with(".positions"));
        ensure!(files == expected, "SDK file set changed");
        for name in files {
            let a = previous.join(&name);
            let b = current.join(&name);
            ensure!(fs::read(&a)? == fs::read(&b)?, "changed SDK file {name}");
            pairs.push((a, b));
        }
    }
    ensure!(pairs.len() == 616, "expected 616 SDK files");
    for (a, b) in pairs {
        fs::copy(a, b)?;
    }
    println!("Reused 616 identical SDK files");
    Ok(())
}
