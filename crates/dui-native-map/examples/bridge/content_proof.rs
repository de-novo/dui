//! Verify the converter's JS value types and mutation contract through Wasm.
use serde_json::{Value, json};
/// Run each action on an empty record. A row holds the answer and the record.
fn run(cases: Value) -> Vec<Value> {
    let mut steps = Vec::new();
    for case in cases.as_array().expect("cases") {
        let given = case.get(3).cloned();
        let given = given.unwrap_or_else(|| json!({"$undefined":true}));
        let action = format!("content-host.ACTIONS.{}", case[0].as_str().expect("action"));
        let found = json!({"$ref":"found"});
        steps.push(json!(["$let", ["found",
            {"numbers":{},"slots":{},"style":[],"states":[],"children":[]}]]));
        steps.push(json!(["$call", [null, {"$export":action},
            [found, case[1], {"rule":case[2],"given":given}]]]));
        steps.push(json!(["$show", [found]]));
    }
    let replies = crate::calendar_proofs::run(steps);
    let rows = replies.chunks(3).map(|reply| {
        let answer = reply[1].get("value").expect("an answer");
        let silent = answer.get("$undefined").is_some();
        json!([if silent { &Value::Null } else { answer }, reply[2]])
    });
    rows.collect()
}
#[test]
fn items_accept_and_reject_without_losing_slot_updates() {
    let cases = json!([
    ["bounces","3",{"bounces":12}],["bounces",null,{"bounces":12}],["bounces",1.5,{"bounces":12}],
    ["bounces",6,{"bounces":12}],["turns",15,{"turns":12}],
    ["numberCell","1.25foo",{"numberCell":{"digits":"places"}},{"editing":true,"places":1}],
    ["widthOf",["17",10],{"widthOf":"width"}],
    ["shareOf",4,{"shareOf":"fraction"}],
    ["offsets",3,{"by":"side","offsets":{"top":"y"}},{"side":"Edge.top"}],
    ["equalWidths",true,{"equalWidths":"w"},{"w":0}],
    ["swatches",["#aAbB00","#bad"],{"swatches":"s"},{}],
    ["insets",{"top":4,"left":null},{"insets":"button"}],
    ["shadowOffset",{"type":"UILabel","arguments":{"shadowOffset":{"height":-3}}},{}],
    ["sharedItems",[{"type":"Foundation.URL","arguments":{"string":"https://example.com:9000/path"}}],{"sharedItems":"label"}],
    ["titleShadow",null,{},{}],
    ["attachedAt",[8,2,20,10],{},{}],
    ["insetBeside",3,{"insetBeside":"size"},{"size":true}],
    ["opensAt",[100,60],{"frame":"f","zoomed":"z"},{}],
    ["zoomsTo","Scene.fitToContent",{"frame":"f","zoomed":"z"},{"z":true}],
    ["paging",[{"type":"A"},{"type":"B"}],{"page":"p","direction":"d"},{"p":1,"d":"vertical"}],
    ["browse",[{"type":"AppKit.NSMatrix","arguments":{"cells":[{"type":"Cell"}],"selectedCell":{"type":"Cell"}}}],{"room":"r","focused":"f"},{"r":2,"f":true}]
    ]);
    let rows = run(cases);
    assert_eq!(rows.len(), 21);
    for (index, row) in rows.iter().enumerate() {
        if matches!(index, 0..=2 | 10 | 11) {
            assert_eq!(
                row,
                &json!([false,{"numbers":{},"slots":{},"style":[],"states":[],"children":[]}])
            );
        } else {
            assert!(row[0].is_null())
        }
    }
    assert_eq!(rows[3][1]["numbers"], json!({"pulsing":1,"bounce":0.5}));
    assert_eq!(rows[4][1]["numbers"]["turn"], 0.25);
    assert_eq!(rows[5][1]["slots"]["text"], json!(["1.3"]));
    assert_eq!(rows[5][1]["states"], json!(["focused"]));
    assert_eq!(rows[6][1]["numbers"]["width"], "17");
    assert_eq!(rows[7][1]["numbers"]["fraction"], 0.25);
    assert_eq!(rows[8][1]["style"][0][0], "y");
    assert_eq!(
        rows[9][1]["style"][2][1]["tracks"][0],
        json!({"value":0,"unit":"px"})
    );
    assert_eq!(rows[12][1]["numbers"], json!({"shadow-x":0,"shadow-y":-3}));
    assert_eq!(rows[13][1]["slots"]["label"], json!(["example.com:9000"]));
    assert_eq!(rows[15][1]["style"][2][1]["value"], 2);
    assert_eq!(rows[16][1]["style"][1], json!(["paddingStart", 3]));
    assert_eq!(rows[17][1]["style"][1], json!(["minWidth", "min-content"]));
    assert_eq!(rows[18][1]["style"][1], json!(["height", "max-content"]));
    assert_eq!(
        rows[19][1]["children"][1]["declares"][5],
        json!(["initialScrollTarget", "nearest"])
    );
    let columns = &rows[20][1]["slots"]["content"];
    assert_eq!(columns[0]["control"]["state"], json!(["focused"]));
    assert_eq!(columns[1]["control"]["numbers"]["empty"], 1);
}

#[path = "navigation_proof.rs"]
mod navigation;
