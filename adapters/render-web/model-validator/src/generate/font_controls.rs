//! Font controls use the supplied palette face and a box face without small caps.
//! Size adjustment uses the ordinary text scene and its existing font metrics.
use super::{Result, Value, color, css, json, keyword, px};
use crate::shown::font::{BOXES, PALETTE};

pub(super) fn table() -> Value {
    let face = |family: &str, small: bool| {
        let mut style =
            json!({"fontFamily":keyword(family),"fontSize":px(30.),"lineHeight":px(40.)});
        if small {
            style["fontVariantCaps"] = json!(keyword("small-caps"));
        }
        json!([{"target":true,"style":style,"text":"Ab 1e"}])
    };
    let ratio = |n: f64| json!({"kind":"number","value":n});
    let words = |metric: bool| {
        let mut style =
            json!({"fontSize":px(30.),"lineHeight":px(40.),"background":color("#eeeeee")});
        if metric {
            style["fontSizeAdjust"] = ratio(0.7);
        }
        json!([{"target":true,"style":style,"text":"Ag jy Moon"}])
    };
    json!({"rows":{
        "fontPalette":{"scene":"palette","sample":keyword("dark"),"contrast":keyword("normal")},
        "fontSynthesisSmallCaps":{"scene":"caps","sample":keyword("none"),"contrast":keyword("auto")},
        "fontSizeAdjust":{"scene":"ratio","sample":ratio(0.7),"contrast":ratio(0.4),"numbers":[0.7,0.4]},
        "fontSizeAdjustMetric":{"scene":"metric","sample":keyword("cap-height"),"contrast":keyword("ex-height")}
    },"scenes":{
        "palette":face(PALETTE.family,false),"caps":face(BOXES.family,true),
        "ratio":words(false),"metric":words(true)
    }})
}

// A metric and its ratio share one declaration. The parent of an inherited
// metric has no ratio, so only the child can write the pair.
pub(super) fn adjust(p: &str, value: &Value, all: &Value, out: &mut Vec<String>) -> Result<()> {
    let (ratio, metric) = if p == "fontSizeAdjust" {
        (value, &all["fontSizeAdjustMetric"])
    } else {
        (&all["fontSizeAdjust"], value)
    };
    if ratio.is_null() {
        return Ok(());
    }
    let amount = if ratio["kind"] == "number" {
        ratio["value"].to_string()
    } else {
        css(ratio)?
    };
    let prefix = if metric.is_null() || amount == "none" {
        String::new()
    } else {
        format!("{} ", css(metric)?)
    };
    out.push(format!("font-size-adjust: {prefix}{amount}"));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metric_inheritance_keeps_the_contrast_on_the_baseline() -> Result<()> {
        let row = super::super::draw(&json!({
            "id":"style.fontSizeAdjustMetric=inherit","property":"fontSizeAdjustMetric",
            "value":{"kind":"inherit"}
        }))?;
        let view = &row["spec"]["views"][0];
        let reference = view["referenceHtml"].as_str().expect("reference");
        let baseline = view["baselineHtml"].as_str().expect("baseline");
        assert_eq!(
            reference
                .matches("font-size-adjust: cap-height 0.7")
                .count(),
            2
        );
        assert_eq!(
            baseline.matches("font-size-adjust: ex-height 0.7").count(),
            2
        );
        assert!(!baseline.contains("cap-height"));
        Ok(())
    }

    #[test]
    fn font_controls_use_their_own_test_faces() -> Result<()> {
        for (property, face) in [("fontPalette", PALETTE), ("fontSynthesisSmallCaps", BOXES)] {
            let row = super::super::draw(&json!({"id":format!("style.{property}=token"),
                "property":property,"value":{"kind":"token"}}))?;
            assert_eq!(
                row["model"]["documentStyle"]["fontFaces"][0]["family"],
                face.family
            );
            let html = row["spec"]["views"][0]["referenceHtml"]
                .as_str()
                .expect("reference");
            assert!(html.contains(&format!("font-family: {}", face.reference)));
        }
        Ok(())
    }
}
