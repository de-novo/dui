use super::*;
use crate::platform::{Native, Styles, Values, json};

/// A document as the comparison of platforms reads one, and back.
fn read(value: &Value) -> Result<json::Json> {
    json::parse(&value.to_string())
}
fn value(document: &json::Json) -> Result<Value> {
    Ok(serde_json::from_str(&document.text())?)
}
/// The tree that the comparison of platforms makes of the facts of one element.
fn tree(platform: &str, tree: Value) -> Result<Value> {
    let repo = Path::new(ROOT);
    let native = &Native::new(repo);
    let one = read(&json!({ "tree": tree }))?;
    value(
        &Styles {
            repo,
            native,
            dimensions: crate::platform::dimensions,
        }
        .fact_tree(platform, &one, Some("light"))?,
    )
}

fn keywords(node: &Value, property: &str) -> Result<Vec<Value>> {
    resolved(node)?;
    Ok(array(&node["style"])?
        .iter()
        .filter(|d| d["property"] == property)
        .map(|d| d["value"]["value"].clone())
        .collect())
}

#[test]
fn editable_text_honors_obscuring_in_either_order() -> Result<()> {
    let hidden = |value: bool| json!({"path":"widgets.EditableText.obscureText","value":value});
    let sign = json!({"path":"widgets.EditableText.obscuringCharacter","value":"*"});
    let field = |facts: Value| {
        tree(
            "Flutter",
            json!({"tag":"input","value":"Lantern42","facts":facts}),
        )
    };
    let given = [
        json!([hidden(true)]),
        json!([hidden(false), sign]),
        json!([hidden(true), sign]),
        json!([sign, hidden(true)]),
    ];
    let [bullet, shown, first, last] = given.map(field);
    let (bullet, shown) = (bullet?, shown?);
    assert_eq!(keywords(&bullet, "textMask")?.last(), Some(&json!("\"•\"")));
    assert!(keywords(&shown, "textMask")?.is_empty());
    for mut node in [first?, last?] {
        assert_eq!(keywords(&node, "textMask")?.last(), Some(&json!("\"*\"")));
        remove(&mut node, text::MASK);
        assert!(keywords(&node, "textMask")?.is_empty());
        assert_eq!(node["props"]["value"]["value"], "Lantern42");
    }
    Ok(())
}

#[test]
fn end_reset_preserves_middle_and_both_ellipsis_writes() -> Result<()> {
    let native = Native::new(Path::new(ROOT));
    let frame = native.ask(
        "scripts/platforms/value-cases/given.mts#rect",
        read(&json!([0, 0, 220, 52]))?,
    )?;
    let values = Values::new(&native, "appkit")?;
    let node = |modes: &[&str]| -> Result<Value> {
        let mut facts = vec![json!(["QuartzCore.CALayer.frame", value(&frame)?])];
        let mode = |mode| json!(["QuartzCore.CATextLayer.truncationMode", mode]);
        facts.extend(modes.iter().map(mode));
        let text = "Archive-2026-incoming-documents.pdf";
        let root = json!({"view":"CATextLayer","text":text,"facts":facts});
        let measured = read(&json!({"cases":{"sample":{"size":[220,52],"root":root}}}))?;
        let case = &values.cases(&measured)?["cases"]["sample"];
        let white = "#ffffff".into();
        let model = values.model("sample", case, false, (220, 52), (0.0, &white))?;
        Ok(value(&model)?["components"][0]["root"]["children"][0]["children"][0].take())
    };
    let pos = "truncationPosition";
    assert_eq!(keywords(&node(&["middle"])?, pos)?, ["middle-balanced"]);
    let mut reset = node(&["middle", "end"])?;
    assert_eq!(keywords(&reset, pos)?, ["middle-balanced", "end"]);
    remove(&mut reset, text::END);
    assert_eq!(keywords(&reset, pos)?, ["middle-balanced"]);
    assert_eq!(
        keywords(&reset, "inlineTruncation")?,
        ["ellipsis", "ellipsis"]
    );
    let mut end = node(&["end"])?;
    remove(&mut end, text::END);
    assert!(keywords(&end, pos)?.is_empty());
    Ok(())
}

#[test]
fn only_macos_balances_middle() -> Result<()> {
    for (platform, path, position) in [
        (
            "macOS",
            "QuartzCore.CATextLayer.truncationMode",
            "middle-balanced",
        ),
        ("iOS", "QuartzCore.CATextLayer.truncationMode", "middle"),
        ("Android", "R.attr.ellipsize", "middle"),
    ] {
        let node = json!({"tag":"div","facts":[{"path":path,"value":"middle"}]});
        let tree = tree(platform, node)?;
        assert_eq!(keywords(&tree, "truncationPosition")?, [position]);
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
