use super::*;
pub(super) fn geometry(r: &V) -> Result<V> {
    require!(
        r.get("error").is_none()
            && ["open", "unresolved", "unrenderable"]
                .iter()
                .all(|k| r[k] == json!([])),
        "invalid draw report"
    );
    let rect = rect(r, "case.0")?;
    let mut lines = vec![];
    for b in arr(&r["boxes"])? {
        if let Some(items) = b.get("textLines") {
            for f in arr(items)? {
                let text = string(&f["text"])?;
                if text.trim().is_empty() {
                    continue;
                }
                let origin = number(&b["y"])? - number(&rect[1])? + number(&f["baseline"])?;
                let offset = &f["style"]["font"]["glyphs"]["inkOffset"];
                let baseline = origin
                    - if offset.is_null() {
                        0.
                    } else {
                        number(offset)?
                    };
                lines.push(json!({"text":text,"width":f["width"],"height":f["height"],"baseline":baseline,"origin":origin}))
            }
        }
    }
    require!(
        lines.len() == 3
            && lines
                .iter()
                .zip(["xxxx", "xxx", "xx"])
                .all(|(l, t)| l["text"] == t),
        "unexpected text fragments"
    );
    Ok(json!({"rect":rect,"lines":lines}))
}
pub(super) fn delta(a: &V, b: &V) -> Result<V> {
    for v in [a, b] {
        require!(
            arr(&v["rect"])?.len() == 4 && arr(&v["lines"])?.len() == 3,
            "incomplete geometry"
        )
    }
    let mut result = json!({});
    let mut equal = true;
    for i in 0..4 {
        equal &= (number(&a["rect"][i])? - number(&b["rect"][i])?).abs() < 0.001
    }
    result["rect"] = json!(equal);
    for k in ["baseline", "height", "width", "advances"] {
        let mut count = 0;
        for i in usize::from(k == "advances")..3 {
            let get = |r: &V| -> Result<f64> {
                let lines = &r["lines"];
                if k == "advances" {
                    Ok(number(&lines[i]["baseline"])? - number(&lines[i - 1]["baseline"])?)
                } else {
                    number(&lines[i][k])
                }
            };
            count += usize::from((get(a)? - get(b)?).abs() < 0.001)
        }
        result[k] = json!(count)
    }
    Ok(result)
}
pub(super) fn score(out: &Path, p: &str, v: View) -> Result<V> {
    let dir = out.join(v.size());
    let host = |phase: &str| capture(&dir, p, phase);
    let stem = |phase: &str| format!("{p}-{phase}-{}", v.z);
    let load = |side: &str, phase: &str| v.image(file(&dir.join(side), &stem(phase), "png"));
    let mut row = json!({"w":v.w,"h":v.h,"probe":p,"scale":v.z});
    for phase in DRAW {
        row[phase] = geometry(&report(&dir.join("dui"), &stem(phase))?)?
    }
    load("native", "before")?.same(&load("native", "restored")?)?;
    require!(
        host("given")?["tree"] == host("cold")?["tree"],
        "different cold tree"
    );
    for (k, a, b) in [
        ("control", "before", "before"),
        ("set", "given", "given"),
        ("fresh", "cold", "given"),
        ("absentVsOmitted", "absent", "omitted"),
        ("sdkChange", "before", "given"),
        ("sdkColdChange", "before", "cold"),
        ("sdkAbsent", "absent", "given"),
        ("directChange", "omitted", "given"),
        ("orderedChange", "removed", "ordered"),
        ("precedence", "ordered", "given"),
        ("reset", "removed", "before"),
        ("fallback", "omitted", "before"),
    ] {
        let pair = matches!(k, "control" | "set" | "fresh" | "absentVsOmitted");
        let native = k.starts_with("sdk");
        let (pixels, visible) = load(if pair || native { "native" } else { "dui" }, a)?
            .diff(&load(if native { "native" } else { "dui" }, b)?)?;
        let mut stats = if pair {
            delta(&host(a)?, &row[b])?
        } else {
            json!({})
        };
        stats["visible"] = json!(visible);
        stats["changed"] = pixels["count"].clone();
        stats["gt2"] = pixels["gt2"].clone();
        stats["peak"] = pixels["peak"].clone();
        row[k] = stats;
    }
    Ok(row)
}
