//! Validate the actual GPUI observations independently from the CLI graph.
//! Compare each entry point to its own cold run at the same scale. The two
//! viewers have different tools and zoom policies, so their pixels need not
//! coincide with each other.
use super::{Path, Result, Value, bounded, digest, fs, json, list, read};
use sha2::{Digest, Sha256};
use std::io::Cursor;

fn pixels(file: &Path, [w, h]: [u32; 2], scale: u32) -> Result<Value> {
    let input = bounded(file, 32 * 1024 * 1024)?;
    let mut decoder = png::Decoder::new(Cursor::new(&input)).read_info()?;
    if !matches!(scale, 1 | 2)
        || decoder.info().size() != (w * scale, h * scale)
        || decoder.info().bit_depth != png::BitDepth::Eight
        || decoder.info().animation_control.is_some()
    {
        return Err("unexpected GPUI image dimensions or format".into());
    }
    let mut frame = vec![0; decoder.output_buffer_size().ok_or("invalid GPUI image")?];
    let info = decoder.next_frame(&mut frame)?;
    let stride = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale | png::ColorType::Indexed | png::ColorType::GrayscaleAlpha => {
            return Err("expected an RGB screenshot".into());
        }
    };
    if info.buffer_size() != frame.len()
        || frame.len() != ((w * scale) * (h * scale)) as usize * stride
    {
        return Err("incomplete GPUI frame".into());
    }
    // Avoid the title (including the fresh run ID) and the left tool strip.
    // Hash every RGB byte in the remaining map, including unverified labels.
    let mut map = Sha256::new();
    let mut marks = 0usize;
    for line in frame
        .chunks_exact((w * scale) as usize * stride)
        .skip((80 * scale) as usize)
    {
        for pixel in line.chunks_exact(stride).skip((112 * scale) as usize) {
            if stride == 4 && pixel[3] != 255 {
                return Err("transparent GPUI screenshot".into());
            }
            map.update(&pixel[..3]);
            marks += usize::from(pixel[..3].iter().all(|v| *v < 160));
        }
    }
    if marks < 100 {
        return Err("no visible GPUI map content".into());
    }
    Ok(
        json!({"sha256":format!("{:x}",Sha256::digest(&input)),"mapSha256":format!("{:x}",map.finalize()),"scale":scale,"marks":marks}),
    )
}

fn pair(value: &Value, [width, height]: [u32; 2]) -> bool {
    value.as_array().is_some_and(|s| s.len() == 2)
        && value[0].as_f64() == Some(width.into())
        && value[1].as_f64() == Some(height.into())
}

fn desktop(state: &Value, size: [u32; 2]) -> Result<(u32, Value)> {
    let summary = &state["summary"];
    let cards = &summary["modelCards"];
    let [card] = list(&cards["cards"], "desktop cards")? else {
        return Err("expected one desktop card".into());
    };
    let scale = u32::try_from(
        state["pixelWidth"]
            .as_u64()
            .ok_or("no desktop pixel width")?,
    )? / size[0];
    if !matches!(scale, 1 | 2)
        || state["pixelWidth"] != size[0] * scale
        || state["pixelHeight"] != size[1] * scale
        || state["ok"] != true
        || state["renderer"] != "wgpu"
        || summary["runs"] != 1
        || cards["paintedFrom"]["expanded"] != 1
        || card["model"] != "expanded"
        || card["screen"] != "route:/"
        || !pair(&card["viewport"], size)
    {
        return Err("desktop did not paint the expanded model".into());
    }
    let unresolved = list(&card["report"]["unresolved"], "desktop unresolved")?.len();
    let unrenderable = list(&card["report"]["unrenderable"], "desktop unrenderable")?.len();
    if cards["reportIssues"] != unresolved + unrenderable
        || cards["unverified"] != usize::from(unresolved + unrenderable > 0)
    {
        return Err("desktop report totals differ".into());
    }
    Ok((
        scale,
        json!({"unresolved":unresolved,"unrenderable":unrenderable}),
    ))
}

fn web(state: &Value, size: [u32; 2]) -> Result<(u32, Value)> {
    if state["ready"] != true
        || state["renderer"] != "gpui"
        || state["theme"] != "light"
        || !state["error"].is_null()
        || state["painted"] != 1
        || state["reported"] != 1
        || state["blank"] != 0
        || state["inexact"] != 0
        || state["waiting"] != 0
        || state["cards"] != 1
        || state["inView"] != json!(["route:/"])
        || !state["pendingCard"].is_null()
        || !pair(&state["viewport"], size)
        || state["width"].as_f64() != Some(size[0].into())
        || state["height"].as_f64() != Some(size[1].into())
        || !state["unresolved"].is_u64()
        || !state["unrenderable"].is_u64()
    {
        return Err("the WebAssembly viewer has no matching GPUI paint".into());
    }
    Ok((
        1,
        json!({"unresolved":state["unresolved"],"unrenderable":state["unrenderable"],
            "firstUnrenderable":state["firstUnrenderable"]}),
    ))
}

// A frame can carry one known Web-only font substitution. An unreported
// paint failure with the same count cannot stand in for that observation.
fn gaps(desktop: &Value, web: &Value, font: Option<&Value>) -> Result<Value> {
    if desktop["unresolved"] != web["unresolved"] || desktop["unrenderable"] != 0 {
        return Err("unexpected desktop or unresolved viewer issues".into());
    }
    let first = &web["firstUnrenderable"];
    if web["unrenderable"] == 0 && first.is_null() {
        return Ok(json!([]));
    }
    if web["unrenderable"] == 1 && !first.is_null() && font == Some(first) {
        return Ok(json!([{"viewer":"web","issue":first}]));
    }
    Err("unexpected Web paint or rendering issue".into())
}

fn observation(dir: &Path, pass: &str, size: [u32; 2], font: Option<&Value>) -> Result<Value> {
    let (home, name) = if pass == "clean" {
        ("cold", "clean.json")
    } else {
        ("home", "model.json")
    };
    let model = dir.join(name);
    let mut result = json!({});
    for viewer in ["desktop", "web"] {
        let stem = format!("{viewer}-{pass}");
        let record = read(dir.join(format!("{stem}.json")))?;
        let project = record["project"].as_str().ok_or("no GPUI project")?;
        let run = record["run"].as_str().ok_or("no GPUI run")?;
        if ![project, run].iter().all(|s| {
            !s.is_empty()
                && s.len() < 160
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        }) {
            return Err("invalid archive key".into());
        }
        let folder = dir
            .join(home)
            .join(".dui/projects")
            .join(project)
            .join("runs")
            .join(run)
            .canonicalize()?;
        let root = dir.canonicalize()?;
        if !folder.starts_with(root) {
            return Err("unexpected archive directory".into());
        }
        let snapshot = read(folder.join("snapshot.json"))?;
        if snapshot["id"] != run
            || snapshot["projectId"] != project
            || record["openMs"].as_u64().is_none_or(|n| n == 0)
            || digest(folder.join("expanded-model.json"))? != digest(&model)?
            || (viewer == "web" && record["modelBytes"] != fs::metadata(&model)?.len())
        {
            return Err("missing or stale GPUI archive".into());
        }
        let (scale, issues) = if viewer == "desktop" {
            desktop(&record["state"], size)?
        } else {
            web(&record["state"], size)?
        };
        let image = pixels(&dir.join(format!("{stem}.png")), size, scale)?;
        result[viewer] = json!({"issues":issues,"image":image,"openMs":record["openMs"],"project":project,"run":run});
    }
    result["knownGaps"] = gaps(&result["desktop"]["issues"], &result["web"]["issues"], font)?;
    for key in ["project", "run"] {
        if result["desktop"][key] != result["web"][key] {
            return Err(format!("GPUI viewers disagree on {key}").into());
        }
    }
    Ok(result)
}

pub(super) fn compare(dir: &Path, size: [u32; 2], font: Option<&Value>) -> Result<Value> {
    let replay = observation(dir, "replay", size, font)?;
    let clean = observation(dir, "clean", size, font)?;
    let mut differences = vec![];
    for viewer in ["desktop", "web"] {
        if replay[viewer]["issues"] != clean[viewer]["issues"]
            || replay[viewer]["image"]["mapSha256"] != clean[viewer]["image"]["mapSha256"]
        {
            differences.push(viewer);
        }
    }
    Ok(json!({"replay":replay,"clean":clean,"differences":differences}))
}

#[cfg(test)]
mod tests {
    use super::{gaps, json};

    #[test]
    fn a_count_alone_cannot_prove_the_known_font_gap() {
        let clear = json!({"unresolved":0,"unrenderable":0});
        let font = json!({"property":"fontFamily","text":"system-ui","reason":"substituted"});
        let mut web = json!({"unresolved":0, "unrenderable":1, "firstUnrenderable":font});
        let known = Some(&font);
        assert_eq!(gaps(&clear, &clear, known).expect("no gaps"), json!([]));
        assert_eq!(
            gaps(&clear, &web, known).expect("reported")[0]["issue"],
            font
        );
        assert!(gaps(&clear, &web, None).is_err());
        assert!(gaps(&web, &web, known).is_err());
        web["unrenderable"] = json!(2);
        assert!(gaps(&clear, &web, known).is_err());
        web["unrenderable"] = json!(1);
        web["unresolved"] = json!(1);
        assert!(gaps(&clear, &web, known).is_err());
        web["unresolved"] = json!(0);
        web["firstUnrenderable"]["reason"] = json!("cannot measure");
        assert!(gaps(&clear, &web, known).is_err());
        web.as_object_mut()
            .expect("web")
            .remove("firstUnrenderable");
        assert!(gaps(&clear, &web, known).is_err());
    }
}
