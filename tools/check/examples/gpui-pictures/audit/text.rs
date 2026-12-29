use super::*;
use std::process::Command;
pub(super) const MASK: &str = "style.textMask=text";
pub(super) const END: &str = "style.truncationPosition=end";
const MIDDLE: &str = "style.truncationPosition=middle-balanced";
fn target(apple: bool, id: &str) -> &'static str {
    if !apple {
        MASK
    } else if id.ends_with("-middle") {
        MIDDLE
    } else {
        END
    }
}

fn diagnostics(s: &Scene, rows: &Value, tool: &Path) -> Result<()> {
    let out = s.dir.join("diagnostic");
    fs::create_dir_all(&out)?;
    let mut jobs = vec![];
    for r in array(rows)? {
        if r["verdict"] == "equal" {
            continue;
        }
        let id = string(&r["id"])?;
        let width = id
            .split('-')
            .next()
            .ok_or("missing width")?
            .parse::<usize>()?;
        require(
            matches!(width, 390 | 1440)
                && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "invalid diagnostic id",
        )?;
        let file = out.join(format!("{id}.json"));
        fs::write(
            &file,
            serde_json::to_vec(&without(&s.model(id)?, target(true, id))?)?,
        )?;
        let height = if width == 390 { 844 } else { 920 };
        jobs.push(format!(
            "{}\t{}\t{width}\t{height}\t{}\t{}",
            file.display(),
            file.with_extension("png").display(),
            s.scale,
            s.scale
        ));
    }
    if jobs.is_empty() {
        return Ok(());
    }
    let list = out.join("dui.tsv");
    fs::write(&list, jobs.join("\n"))?;
    let n = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .saturating_sub(2)
        .clamp(1, 4)
        .min(jobs.len());
    for i in 0..n {
        let share = list.with_extension(format!("tsv.{i}"));
        fs::write(
            &share,
            jobs.iter()
                .skip(i)
                .step_by(n)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n"),
        )?;
        let status = Command::new(tool)
            .arg(share)
            .current_dir(ROOT)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .status()?;
        require(
            status.success(),
            format!("{} failed: {status}", tool.display()),
        )?;
    }
    Ok(())
}

fn report(file: &Path) -> Result<Value> {
    let data = read(file.with_extension("png.json"))?;
    require(
        data["unresolved"] == json!([]) && data["unrenderable"] == json!([]),
        format!("{}: incomplete report", file.display()),
    )?;
    Ok(data)
}

fn verify(model: &Value, apple: bool, state: &str, line: &str) -> Result<Value> {
    let property = if apple {
        "truncationPosition"
    } else {
        "textMask"
    };
    let mut fields = vec![];
    let mut values = vec![];
    visit(&model["components"][0]["root"], &mut |node| {
        if node["tag"] == "input" {
            fields.push(node["props"]["value"]["value"].clone())
        }
        if let Some(style) = node["style"].as_array() {
            for d in style {
                if d["property"] == property {
                    values.push(d["value"]["value"].clone())
                }
            }
        }
    });
    let expected = if apple {
        require(line.contains('…'), "missing ellipsis")?;
        match state {
            "reset" => json!(["middle-balanced", "end"]),
            "middle" => json!(["middle-balanced"]),
            _ => json!(["end"]),
        }
    } else {
        require(fields == [json!("Lantern42")], "unexpected input value")?;
        require(
            state == "plain" || !line.contains("Lantern42"),
            "masked input exposed",
        )?;
        match state {
            "plain" => json!([]),
            "star" => json!(["\"•\"", "\"*\""]),
            _ => json!(["\"•\"", "\"#\""]),
        }
    };
    require(
        Value::Array(values) == expected,
        format!("{state}: unexpected style declarations"),
    )?;
    Ok(expected)
}

fn group(
    s: &Scene,
    rows: &Value,
    width: usize,
    suffix: &str,
    apple: bool,
    series: &mut Value,
) -> Result<bool> {
    let scale = s.scale;
    let name = |state: &str| format!("{width}{suffix}-{state}");
    let image = |path: &Path| -> Result<Image> {
        let img = Image::read(path)?;
        img.dimensions(width * scale, if width == 390 { 844 } else { 920 } * scale)?;
        require(
            (0..img.width * img.height).all(|i| img.alpha(i) == 255),
            format!("unexpected transparency in {}", path.display()),
        )?;
        Ok(img)
    };
    let states = if apple {
        ["middle", "end", "reset"]
    } else {
        ["plain", "star", "hash"]
    };
    let base = states[0];
    let before = image(&s.drawn(&name(base)))?;
    let original = image(&s.native(&name(base)))?;
    let mut different = false;
    for state in states {
        let id = name(state);
        let r = row(rows, &id)?;
        let verdict = string(&r["verdict"])?;
        require(r["open"] == json!([]), format!("{id}: open cells"))?;
        let file = s.drawn(&id);
        let data = report(&file)?;
        let model = s.model(&id)?;
        let actual = image(&file)?;
        let official = image(&s.native(&id))?;
        let line = array(&data["texts"])?
            .iter()
            .map(|item| string(&item["text"]))
            .collect::<Result<String>>()?;
        let values = verify(&model, apple, state, &line)?;
        different |= verdict != "equal";
        let rgb = actual.rgb_changes(&official)?;
        let sdk = official.rgb_changes(&original)?;
        let gpui = actual.rgb_changes(&before)?;
        let omission = if apple || state != base {
            let cell = target(apple, &id);
            let expected = without(&model, cell)?;
            let path = if verdict == "equal" {
                redraw(s.dir, &expected)?
            } else {
                let path = s.dir.join(format!("diagnostic/{id}.png"));
                require(
                    same(&read(path.with_extension("json"))?, &expected),
                    format!("{id}: wrong diagnostic model"),
                )?;
                path
            };
            report(&path)?;
            let removed = image(&path)?;
            let standalone = apple && state == "end";
            if state == base {
                require(
                    removed == image(&s.drawn(&name("end")))?
                        && official.rgb_changes(&image(&s.native(&name("end")))?)? > 0,
                    format!("{id}: middle control"),
                )?;
            } else {
                require(
                    &removed == if standalone { &actual } else { &before },
                    format!("{id}: wrong omission picture"),
                )?;
                require(sdk > 0 && gpui > 0, format!("{id}: no control effect"))?;
            }
            let changed = removed.rgb_changes(&actual)?;
            if !standalone {
                require(changed > 0, format!("{id}: ineffective omission"))?;
                series[cell][format!("{id}@{scale}x")] = json!(verdict);
            }
            format!("{changed}\t{}", removed.rgb_changes(&official)?)
        } else {
            "-\t-".to_owned()
        };
        if apple && state == "reset" {
            require(
                official.rgb_changes(&image(&s.native(&name("end")))?)? == 0
                    && actual.rgb_changes(&image(&s.drawn(&name("end")))?)? == 0,
                format!("{id}: reset differs from end"),
            )?;
        }
        let painted = if line.is_empty() { "-" } else { &line };
        println!(
            "{id}\t{scale}\t{verdict}\t{rgb}\t{sdk}\t{gpui}\t{}\t{}\t{values}\t{painted}\t{omission}",
            r["pixels"], r["text"]
        );
    }
    Ok(different)
}

pub(super) fn check(runs: &Path, host: &str, options: &[OsString]) -> Result<bool> {
    let apple = host == "appkit-values-truncation";
    require(apple || host == "flutter-text-mask", "expected a text host")?;
    let mut tool = Path::new(ROOT).join("adapters/render-gpui/target/debug/draw-models");
    let mut draw = false;
    let mut args = options.iter();
    while let Some(flag) = args.next() {
        if flag == "--draw-omissions" {
            draw = true
        } else if flag == "--tool" {
            tool = std::path::absolute(args.next().ok_or("expected a path after --tool")?)?
        } else {
            return Err("unknown text option".into());
        }
    }
    println!(
        "sample\tscale\tverdict\tRGB>2\tSDK change\tGPUI change\tcomparator\ttext\tvalues\tpainted\tomission change\tomission vs SDK"
    );
    let source = runs.join(host);
    let mut different = false;
    let mut series = json!({});
    for scale in [1, 2] {
        let dir = std::path::absolute(runs.join(format!("{host}-{scale}x")))?;
        let s = Scene {
            dir: &dir,
            source: &source,
            theme: "light",
            scale,
        };
        let rows = read(runs.join(format!("{host}-{scale}.json")))?;
        require(
            array(&rows)?.len() == if apple { 12 } else { 6 },
            "unexpected row count",
        )?;
        if apple && draw {
            diagnostics(&s, &rows, &tool)?
        }
        for suffix in ["", "-columns"].into_iter().take(if apple { 2 } else { 1 }) {
            for width in [390, 1440] {
                different |= group(&s, &rows, width, suffix, apple, &mut series)?
            }
        }
    }
    let ledger =
        read(Path::new(ROOT).join("adapters/render-gpui/fixtures/platform-verdicts.json"))?;
    for cell in if apple {
        &[MIDDLE, END][..]
    } else {
        &[MASK][..]
    } {
        require(
            series[*cell].is_object()
                && series[*cell] == ledger["series"][format!("{host} {cell}")],
            format!("{host} {cell}: series mismatch"),
        )?;
    }
    Ok(different)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mask_rejects_exposed_input_and_wrong_write_order() -> Result<()> {
        let mut model = json!({"components":[{"root":{"tag":"input","props":{"value":{"value":"Lantern42"}},"style":[
        {"property":"textMask","value":{"kind":"keyword","value":"\"•\""}},
        {"property":"textMask","value":{"kind":"keyword","value":"\"*\""}}
        ]}}]});
        verify(&model, false, "star", "")?;
        assert!(verify(&model, false, "star", "Lantern42").is_err());
        model["components"][0]["root"]["style"]
            .as_array_mut()
            .ok_or("missing style")?
            .reverse();
        assert!(verify(&model, false, "star", "").is_err());
        Ok(())
    }
    #[test]
    fn diagnostics_skip_equal_and_propagate_tool_failure() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let s = Scene {
            dir: dir.path(),
            source: dir.path(),
            scale: 2,
            theme: "light",
        };
        let tool = dir.path().join("missing-tool");
        let mut rows = json!([{"id":"390-middle","verdict":"equal"}]);
        diagnostics(&s, &rows, &tool)?;
        assert!(!s.dir.join("diagnostic/dui.tsv").exists());
        fs::create_dir(s.dir.join("expanded"))?;
        let model = json!({"components":[{"root":{"style":[{"property":"truncationPosition","value":{"kind":"keyword","value":"middle-balanced"}}]}}]});
        fs::write(
            s.dir.join("expanded/390-middle-light.json"),
            model.to_string(),
        )?;
        rows[0]["verdict"] = json!("near");
        assert!(diagnostics(&s, &rows, &tool).is_err());
        let list = fs::read_to_string(s.dir.join("diagnostic/dui.tsv.0"))?;
        assert!(list.ends_with("390-middle.png\t390\t844\t2\t2"));
        assert_eq!(
            read(s.dir.join("diagnostic/390-middle.json"))?,
            without(&model, MIDDLE)?
        );
        Ok(())
    }
}
