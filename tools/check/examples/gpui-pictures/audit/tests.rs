use super::*;
use std::{
    io::Write,
    process::{Command, Stdio},
};

// Keep callbacks and converter object identities in the existing Node/Wasm host.
fn replies(batch: Value) -> Result<Value> {
    let mut child = Command::new("node")
        .current_dir(ROOT)
        .arg("adapters/native-map/widget-proofs.mts")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("missing stdin")?
        .write_all(&serde_json::to_vec(&batch)?)?;
    let output = child.wait_with_output()?;
    require(
        output.status.success(),
        "build native-map first with npm run build:native-map",
    )?;
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn keywords(node: &Value, property: &str) -> Result<Vec<Value>> {
    resolved(node)?;
    Ok(array(&node["style"])?
        .iter()
        .filter(|d| d["property"] == property)
        .map(|d| d["value"]["value"].clone())
        .collect())
}

const TREE: &str = "adapters/render-gpui/scripts/style-cases.mjs#factTree";
#[test]
fn editable_text_honors_obscuring_in_either_order() -> Result<()> {
    let hidden = |value: bool| json!({"path":"widgets.EditableText.obscureText","value":value});
    let sign = json!({"path":"widgets.EditableText.obscuringCharacter","value":"*"});
    let field = |facts: Value| json!(["invoke",[{"$reply":[0]},{"tree":{"tag":"input","value":"Lantern42","facts":facts}},"light"]]);
    let trees = replies(json!([
        [TREE, ["Flutter"]],
        field(json!([hidden(true)])),
        field(json!([hidden(false), sign])),
        field(json!([hidden(true), sign])),
        field(json!([sign, hidden(true)]))
    ]))?;
    assert_eq!(
        keywords(&trees[1], "textMask")?.last(),
        Some(&json!("\"•\""))
    );
    assert!(keywords(&trees[2], "textMask")?.is_empty());
    for mut node in [trees[3].clone(), trees[4].clone()] {
        assert_eq!(keywords(&node, "textMask")?.last(), Some(&json!("\"*\"")));
        remove(&mut node, text::MASK);
        assert!(keywords(&node, "textMask")?.is_empty());
        assert_eq!(node["props"]["value"]["value"], "Lantern42");
    }
    Ok(())
}

#[test]
fn end_reset_preserves_middle_and_both_ellipsis_writes() -> Result<()> {
    let mut batch = vec![
        json!([
            "scripts/platforms/value-cases/given.mts#rect",
            [0, 0, 220, 52]
        ]),
        json!(["adapters/render-gpui/scripts/value-models.mjs#valueModel",["appkit",0,{"$callback":"#ffffff"}]]),
    ];
    for modes in [&["middle"][..], &["middle", "end"], &["end"]] {
        let mut facts = vec![json!(["QuartzCore.CALayer.frame",{"$reply":[0]}])];
        facts.extend(
            modes
                .iter()
                .map(|mode| json!(["QuartzCore.CATextLayer.truncationMode", mode])),
        );
        let root = json!({"view":"CATextLayer","text":"Archive-2026-incoming-documents.pdf","facts":facts});
        let index = batch.len();
        batch.push(json!(["adapters/render-gpui/scripts/value-models.mjs#valueCases",["appkit",{"cases":{"sample":{"size":[220,52],"root":root}}}]]));
        batch.push(json!(["invoke",[{"$reply":[1]},"sample",{"$reply":[index,"cases","sample"]},"light",220,52]]));
    }
    let models = replies(Value::Array(batch))?;
    let node = |i: usize| models[i]["components"][0]["root"]["children"][0]["children"][0].clone();
    let pos = "truncationPosition";
    assert_eq!(keywords(&node(3), pos)?, ["middle-balanced"]);
    let mut reset = node(5);
    assert_eq!(keywords(&reset, pos)?, ["middle-balanced", "end"]);
    remove(&mut reset, text::END);
    assert_eq!(keywords(&reset, pos)?, ["middle-balanced"]);
    assert_eq!(
        keywords(&reset, "inlineTruncation")?,
        ["ellipsis", "ellipsis"]
    );
    let mut end = node(7);
    remove(&mut end, text::END);
    assert!(keywords(&end, pos)?.is_empty());
    Ok(())
}

#[test]
fn only_macos_balances_middle() -> Result<()> {
    let mut batch = vec![];
    for platform in ["macOS", "iOS", "Android"] {
        let path = if platform == "Android" {
            "R.attr.ellipsize"
        } else {
            "QuartzCore.CATextLayer.truncationMode"
        };
        let index = batch.len();
        batch.push(json!([TREE, [platform]]));
        batch.push(json!(["invoke",[{"$reply":[index]},{"tree":{"tag":"div","facts":[{"path":path,"value":"middle"}]}},"light"]]));
    }
    let trees = replies(Value::Array(batch))?;
    for (i, value) in [(1, "middle-balanced"), (3, "middle"), (5, "middle")] {
        assert_eq!(keywords(&trees[i], "truncationPosition")?, [value]);
    }
    Ok(())
}

#[test]
fn recorded_mobile_comparisons() -> Result<()> {
    let load = |folder: &str, file: &str| {
        Image::read(
            Path::new(ROOT).join(format!(".github/pr-evidence/{folder}/390x844/{file}.png")),
        )
    };
    let corner = |name| load("continuous-corners", name);
    let continuous = corner("continuous")?;
    let omitted = corner("without-top-left")?;
    assert_eq!(omitted.quadrants(&continuous)?, [114, 0, 0, 0]);
    assert_eq!(omitted.rgb_changes(&continuous)?, 360);
    assert_eq!(continuous.rgb_changes(&corner("swiftui")?)?, 1140);
    let table = |name| load("table-stripes", name);
    let on = table("appkit-on-light-host")?;
    assert_eq!(on.rgb_changes(&table("appkit-reset-light-host")?)?, 148104);
    assert_eq!(
        table("swiftui-on-light-host")?.rgb_changes(&table("swiftui-on-light-gpui")?)?,
        107640
    );
    let text = |name| load("text-effects", name);
    let star = text("star-gpui")?;
    assert_eq!(star.rgb_changes(&text("star-sdk")?)?, 43);
    assert_eq!(star.rgb_changes(&text("plain-gpui")?)?, 1586);
    Ok(())
}

#[test]
fn redraw_requires_the_whole_model_and_numeric_filename() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let folder = dir.path().join("without");
    fs::create_dir(&folder)?;
    let model = json!({"components":[{"root":{"style":[{"property":"rowStripeColor","value":{"kind":"keyword","value":"auto"}},{"property":"rowStripeColor","value":{"kind":"keyword","value":"none"}}]}},{"root":{"id":"other"}}]});
    let expected = without(&model, "style.rowStripeColor=none")?;
    assert_eq!(
        keywords(&expected["components"][0]["root"], "rowStripeColor")?,
        ["auto"]
    );
    assert!(without(&expected, "style.rowStripeColor=none").is_err());
    let mut wrong = expected.clone();
    wrong["components"][1]["root"]["id"] = json!("changed");
    fs::write(folder.join("1.json"), wrong.to_string())?;
    fs::write(folder.join("ignored.json"), expected.to_string())?;
    assert!(redraw(dir.path(), &expected).is_err());
    fs::write(folder.join("2.json"), expected.to_string())?;
    assert_eq!(redraw(dir.path(), &expected)?, folder.join("2.png"));
    Ok(())
}
