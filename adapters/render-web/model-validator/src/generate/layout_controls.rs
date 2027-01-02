//! Block edge and balanced flex examples use the same stage as the other layout rows.
use super::{Value, color, json, keyword, px};

pub(super) fn table() -> Value {
    let items: Vec<_> = (0..5)
        .map(|i| {
            let fill = if i % 2 == 0 { "#d04020" } else { "#2060d0" };
            json!({"style":{"width":px(40.),"height":px(16.),"background":color(fill)}})
        })
        .collect();
    json!({"rows":{
        "marginTrim":{"scene":"trim","sample":keyword("block-start block-end"),"contrast":keyword("none"),"keywords":{"none":keyword("block-start")}},
        "balancedLineCount":{"scene":"balance","sample":{"kind":"number","value":3},"contrast":{"kind":"number","value":2},"numbers":[3,2]}
    },"scenes":{
        "trim":[{"target":true,"style":{"display":keyword("flow-root"),"width":px(120.),"background":color("#ddddff")},
            "children":[{"style":{"height":px(20.),"marginTop":px(16.),"marginBottom":px(24.),"background":color("#d04020")}}]}],
        "balance":[{"target":true,"style":{"display":keyword("flex"),"wrap":keyword("balance"),"width":px(150.),"background":color("#ddddff")},"children":items}]
    }})
}

#[test]
fn block_and_flex_rows_compare_distinct_edges_and_counts() -> crate::Result<()> {
    for (property, expected, contrast) in [
        (
            "marginTrim",
            "margin-trim: block-start block-end",
            "margin-trim: none",
        ),
        (
            "balancedLineCount",
            "flex-line-count: 3",
            "flex-line-count: 2",
        ),
    ] {
        let row = super::draw(
            &json!({"id":format!("style.{property}=token"),"property":property,"value":{"kind":"token"}}),
        )?;
        let view = &row["spec"]["views"][0];
        let reference = view["referenceHtml"].as_str().expect("reference");
        let baseline = view["baselineHtml"].as_str().expect("baseline");
        assert!(reference.contains(expected) && !baseline.contains(expected));
        assert!(baseline.contains(contrast));
        if property == "balancedLineCount" {
            assert!(reference.contains("flex-wrap: balance"));
            assert_eq!(reference.matches("width: 40px").count(), 5);
        }
    }
    Ok(())
}
