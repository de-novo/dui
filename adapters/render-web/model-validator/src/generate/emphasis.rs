//! Emphasis marks need room above and below the text. Orientation and
//! combined digits use a vertical line with a horizontal digit pair.
use super::{Value, color, json, keyword, px};

pub(super) fn table() -> Value {
    let marked = |circle: bool| {
        let mut style =
            json!({"fontSize":px(30.),"lineHeight":px(56.),"background":color("#eeeeee")});
        if circle {
            style["textEmphasisMark"] = json!(keyword("filled circle"));
        }
        json!([{"target":true,"style":style,"text":"Agj xy"}])
    };
    json!({"rows":{
        "textEmphasisMark":{"css":"text-emphasis-style","scene":"mark","sample":keyword("filled dot"),"contrast":keyword("open triangle")},
        "textEmphasisPosition":{"css":"text-emphasis-position","scene":"circle","sample":keyword("under right"),"contrast":keyword("over right"),"keywords":{"under left":keyword("over right")}},
        "textEmphasisColor":{"css":"text-emphasis-color","scene":"circle","sample":color("#ff0000"),"contrast":color("#0000ff")},
        "verticalGlyphOrientation":{"css":"text-orientation","scene":"vertical","sample":keyword("upright"),"contrast":keyword("sideways")},
        "combinedUprightText":{"css":"text-combine-upright","scene":"digits","sample":keyword("all"),"contrast":keyword("none")}
    },"scenes":{
        "mark":marked(false),"circle":marked(true),
        "vertical":[{"target":true,"style":{"fontSize":px(30.),"lineHeight":px(40.),"background":color("#eeeeee"),
            "writingMode":keyword("vertical-rl"),"height":px(90.)},"text":"Ab 12"}],
        "digits":[{"style":{"writingMode":keyword("vertical-rl"),"height":px(90.),"background":color("#ddddff")},"children":[
            {"tag":"span","style":{},"text":"ab"},
            {"target":true,"tag":"span","style":{"background":color("#ffdddd")},"text":"12"},
            {"tag":"span","style":{},"text":"cd"}
        ]}]
    }})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Result, unproven::Unproven};

    #[test]
    fn marks_and_vertical_digits_have_distinct_reference_inputs() -> Result<()> {
        let mark = super::super::draw(&json!({
            "id":"style.textEmphasisMark=text","property":"textEmphasisMark","value":{"kind":"text"}
        }))?;
        let html = mark["spec"]["views"][0]["referenceHtml"]
            .as_str()
            .expect("reference");
        assert!(html.contains("text-emphasis-style: &quot;*&quot;"));
        let combined = super::super::draw(&json!({
            "id":"style.combinedUprightText=all","property":"combinedUprightText",
            "value":{"kind":"keyword","keyword":"all"}
        }))?;
        let view = &combined["spec"]["views"][0];
        let html = view["referenceHtml"].as_str().expect("reference");
        assert_eq!(html.matches("writing-mode: vertical-rl").count(), 4);
        assert!(html.contains("text-combine-upright: all"));
        assert!(
            !view["baselineHtml"]
                .as_str()
                .expect("baseline")
                .contains("text-combine-upright: all")
        );
        let lists = Unproven::load()?;
        assert!(lists.unparsed("style.combinedUprightText=all").is_none());
        for count in 2..=4 {
            let value = format!("digits {count}");
            let id = format!("style.combinedUprightText={value}");
            assert_eq!(
                lists.unparsed(&id),
                Some(&json!(["text-combine-upright", value]))
            );
        }
        Ok(())
    }
}
