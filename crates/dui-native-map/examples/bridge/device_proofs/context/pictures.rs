//! Recorded UIKit picture sizing, placement and directional insets.
use super::*;
fn picture(rows: V) -> V {
    let facts:Vec<_>=rows.as_array().expect("facts").iter().map(|row|{
 let mut fact=json!({"platform":"iOS","path":format!("UIKit.{}",row[0].as_str().expect("path")),"value":row[1],"from":{"syntax":"inline","text":"test","location":{"file":"test","line":1,"column":1,"start":0,"end":4}}});
 if let Some(unit)=row.get(2){fact["unit"]=unit.clone()}
 fact
 }).collect();
    json!(["convertElement", [facts]])
}
fn plain(row: &V) -> V {
    assert_eq!(row["unresolvedStyle"], json!([]));
    let mut out = json!({});
    for property in row["style"].as_array().expect("style") {
        out[property["property"].as_str().expect("property")] = property["value"]["value"].clone()
    }
    out
}
#[test]
fn picture_reservations_and_zero_dimension_limits() {
    let reserved = json!(["UIButton.Configuration.imageReservation", 60, "dp"]);
    let size = |name: &str, w| picture(json!([[name,{"width":dp(w),"height":dp(0)}]]));
    let rows = run(vec![
        picture(json!([reserved])),
        picture(json!([
            ["UIButton.Configuration.imagePlacement", "top"],
            reserved
        ])),
        size(
            "UIListContentConfiguration.ImageProperties.reservedLayoutSize",
            80,
        ),
        size("UIListContentConfiguration.ImageProperties.maximumSize", 20),
        size(
            "UIContentUnavailableConfiguration.ImageProperties.maximumSize",
            20,
        ),
    ]);
    for (row, expected) in rows
        .iter()
        .zip([json!({"minWidth":60}), json!({"minHeight":60})])
    {
        let icon = row["parts"]
            .as_array()
            .expect("parts")
            .iter()
            .find(|part| part["on"] == "icon")
            .expect("icon");
        assert_eq!(plain(icon), expected)
    }
    assert_eq!(plain(&rows[2]), json!({"minWidth":80,"minHeight":"auto"}));
    for row in &rows[3..] {
        assert_eq!(plain(row), json!({"maxWidth":20,"maxHeight":"none"}))
    }
}
#[test]
fn directional_margins_and_button_order() {
    let margins = |edge: V| json!(["convertCase",[{"platform":"iOS","facts":[["UIKit.UIBackgroundConfiguration.edgesAddingLayoutMarginsToBackgroundInsets",[edge],{"direction":"ltr"}]],"around":[["UIKit.UIView.directionalLayoutMargins",{"top":8,"leading":8,"bottom":8,"trailing":8}]]}]]);
    let mut cases = vec![];
    for edge in ["leading", "trailing", "top", "bottom"] {
        let name = json!({"api":format!("UIKit.UIDirectionalRectEdge.{edge}")});
        cases.push(picture(json!([[
            "UIButton.Configuration.imagePlacement",
            name
        ]])));
        cases.push(margins(name));
    }
    cases.push(margins(json!("sideways")));
    let rows = run(cases);
    for (i, dir) in ["row", "row-reverse", "column", "column-reverse"]
        .iter()
        .enumerate()
    {
        assert_eq!(plain(&rows[i * 2]), json!({"direction":dir}));
        let mut expected = [0; 4];
        expected[i] = 8;
        assert_eq!(
            values(&rows[i * 2 + 1], "", &["left", "right", "top", "bottom"]),
            json!(expected)
        )
    }
    assert!(reason(&rows[8]).contains("The edge \"sideways\" is not known"))
}
