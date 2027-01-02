//! A fraction switches from text to compact style. A superscript exercises
//! the font's script scale and cramped shift, with depth set on the exponent.
use super::{Value, json, keyword, px};
pub(super) fn table() -> Value {
    let part = |depth: &str, text: &str| {
        json!({"tag":"mn","text":text,"style":{
        "fontSize":keyword("math"),"mathStyle":keyword("compact"),"mathDepth":keyword(depth)}})
    };
    let number = |value: i32| json!({"kind":"number","value":value});
    let formula = |tag: &str, depth: bool| {
        let mut style = json!({"fontSize":px(28.)});
        if depth {
            style["mathStyle"] = json!(keyword("compact"));
        }
        style["fontFamily"] = json!(keyword("DuiCellMath"));
        style["mathDepth"] = number(0);
        let first = json!({"tag":"mn","style":{},"text":"1"});
        let children = if tag == "mfrac" {
            json!([part("auto-add", "1"), part("auto-add", "2")])
        } else if depth {
            json!([first,{"tag":"mn","text":"2","target":true,"style":{"fontSize":keyword("math"),"mathStyle":keyword("compact")}}])
        } else {
            json!([first, part("add(1)", "2")])
        };
        json!([{"tag":"math","target":!depth,"style":style,"children":[{"tag":tag,"style":{"fontSize":keyword("math")},"children":children}]}])
    };
    json!({"rows":{
        "mathStyle":{"sample":keyword("normal"),"contrast":keyword("compact"),"scene":"fraction","css":"math-style"},
        "mathShift":{"sample":keyword("compact"),"contrast":keyword("normal"),"scene":"script","css":"math-shift"},
        "mathDepth":{"sample":keyword("add(2)"),"contrast":number(0),"numbers":[2,4],"scene":"level","css":"math-depth"}
    },"scenes":{"fraction":formula("mfrac",false),"script":formula("msup",false),"level":formula("msup",true)}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Result, adapter_root, read_json};

    #[test]
    fn script_depth_inherits_the_computed_level_without_stepping_again() -> Result<()> {
        let row = super::super::draw(&json!({
            "id":"style.mathDepth=inherit","property":"mathDepth","value":{"kind":"inherit"}
        }))?;
        for view in row["spec"]["views"]
            .as_array()
            .ok_or("missing formula views")?
        {
            let reference = view["referenceHtml"].as_str().ok_or("reference")?;
            assert_eq!(reference.matches("math-depth: add(2)").count(), 1);
            assert!(reference.contains("math-depth: 0; math-depth: inherit"));
            assert!(
                !view["baselineHtml"]
                    .as_str()
                    .ok_or("baseline")?
                    .contains("math-depth: inherit")
            );
        }
        Ok(())
    }

    #[test]
    fn whole_formulas_use_the_recorded_math_face() -> Result<()> {
        let models = read_json(&adapter_root().join("fixtures/pictures/style.display.json"))?;
        let pictures = super::super::formula_pictures()?;
        let files = pictures["files"].as_object().ok_or("formula pictures")?;
        assert_eq!(files.len(), 24);
        for (file, content) in files {
            let name = file.strip_suffix(".json").ok_or("picture file")?;
            let model: Value = serde_json::from_str(content.as_str().ok_or("picture model")?)?;
            assert_eq!(
                model["documentStyle"]["fontFaces"][0]["family"],
                "DuiCellMath"
            );
            assert_eq!(model, models["models"][name], "{name}");
        }
        Ok(())
    }
}
