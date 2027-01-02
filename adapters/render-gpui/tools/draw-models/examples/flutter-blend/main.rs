//! Opt-in Flutter proof. Each source row is a set of resolved SDK fields from
//! a real widget or Paint. Only the native mapper emits style declarations.
mod scores;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const INPUT: &str = "facts.jsonl";

struct Row {
    location: Value,
    style: Value,
}

fn convert(line: &str, number: usize, start: usize) -> Result<Row> {
    let location =
        json!({"file":INPUT,"line":number,"column":1,"start":start,"end":start+line.len()});
    let mut facts: Vec<Value> = serde_json::from_str(line)?;
    for fact in &mut facts {
        fact["from"] = json!({"location":location,"text":line,"syntax":"inline"});
    }
    let mut child = Command::new("node")
        .arg("adapters/native-map/offline-styles.mts")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("no stdin")?
        .write_all(&serde_json::to_vec(&facts)?)?;
    let output = child.wait_with_output()?;
    if !output.status.success() {
        return Err(format!("conversion failed for {line}").into());
    }
    let node: Value = serde_json::from_slice(&output.stdout)?;
    if node["unresolvedStyle"] != json!([]) || !node["style"].is_array() {
        return Err(format!("incomplete conversion: {node}").into());
    }
    let mapped = node["style"]
        .as_array()
        .ok_or("styles")?
        .iter()
        .filter(|d| d["property"] == "blendMode")
        .count();
    let written = facts
        .iter()
        .filter(|f| f["path"] == "dart:ui.Paint.blendMode")
        .count();
    if mapped != written {
        return Err(format!("paint did not reach the layer: {node}").into());
    }
    Ok(Row {
        location,
        style: node["style"].clone(),
    })
}

fn element(node: &Value, rows: &[Row]) -> Result<Value> {
    let row = rows
        .get(node["row"].as_u64().ok_or("source row")? as usize)
        .ok_or("unknown row")?;
    let children = node["children"]
        .as_array()
        .ok_or("children")?
        .iter()
        .map(|n| element(n, rows))
        .collect::<Result<Vec<_>>>()?;
    Ok(
        json!({"kind":"element","tag":"div","id":node["id"],"location":row.location,
        "style":row.style,"children":children}),
    )
}

fn models(dir: &Path, cases: &Value) -> Result<()> {
    let path = dir.join("native").join(INPUT);
    let digest = Command::new("shasum")
        .args(["-a", "256"])
        .arg(&path)
        .output()?;
    if !digest.status.success() {
        return Err("no input digest".into());
    }
    let text = String::from_utf8(digest.stdout)?;
    let sha = text.split_whitespace().next().ok_or("digest")?;
    let mut start = 0;
    let mut rows = Vec::new();
    for (i, line) in fs::read_to_string(path)?.lines().enumerate() {
        rows.push(convert(line, i + 1, start)?);
        start += line.len() + 1;
    }
    for (name, case) in cases.as_object().ok_or("cases")? {
        let root = element(&case["root"], &rows)?;
        let model = json!({"schemaVersion":1,"extractor":{"name":"flutter-layer","version":"1"},
            "documentStyle":{"rootFontSize":{"value":case["fontSize"],"unit":"px"},
                "colorScheme":case["brightness"]},
            "files":[{"path":INPUT,"language":"json","sha256":sha}],
            "components":[{"id":"facts.jsonl#scene","name":"scene","location":root["location"],"root":root}]});
        let bytes = serde_json::to_vec(&model)?;
        let typed = serde_json::from_slice(&bytes)?;
        dui_core::source_model::validate(&typed).map_err(|e| format!("invalid model: {e:?}"))?;
        fs::write(dir.join(format!("{name}.json")), bytes)?;
    }
    Ok(())
}

fn render(dir: &Path, cases: &Value, w: usize, h: usize) -> Result<()> {
    fs::create_dir_all(dir.join("dui"))?;
    let list = dir.join("jobs.tsv");
    let mut jobs = String::new();
    for name in cases.as_object().ok_or("cases")?.keys() {
        for scale in [1, 2] {
            let model = dir.join(format!("{name}.json"));
            let png = dir.join(format!("dui/{name}-{scale}.png"));
            jobs.push_str(&format!(
                "{}\t{}\t{w}\t{h}\t{scale}\t1\n",
                model.display(),
                png.display()
            ));
        }
    }
    fs::write(&list, jobs)?;
    let tool = env::current_exe()?
        .parent()
        .and_then(Path::parent)
        .ok_or("run this example with cargo")?
        .join("draw-models");
    let status = Command::new(tool)
        .env("DUI_DRAW_BOXES", "1")
        .env("DUI_DRAW_RGBA", "1")
        .arg(&list)
        .status()?;
    if !status.success() {
        return Err("drawing failed".into());
    }
    Ok(())
}

fn main() -> Result<()> {
    let out = env::var("DUI_FLUTTER_BLEND_OUT")?;
    for (w, h) in [(390, 844), (1440, 920)] {
        let dir = Path::new(&out).join(format!("{w}x{h}"));
        let cases: Value = serde_json::from_slice(&fs::read(dir.join("native/cases.json"))?)?;
        models(&dir, &cases)?;
        render(&dir, &cases, w, h)?;
        scores::write(&dir, &cases, w, h)?;
    }
    Ok(())
}
