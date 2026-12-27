use super::*;

#[test]
fn links_and_dividers_preserve_order_and_omit_unmatched_kinds() {
    let links = plan(
        "foundLinks",
        json!({"flags":"web|phone","kinds":["email","web","phone"],"gives":"paint"}),
    );
    assert_eq!(
        links[0]["model"],
        json!({"property":"textDecorationLine","value":{"kind":"keyword","value":"underline"}})
    );
    assert_eq!(links[1], json!({"source":0,"path":"paint","on":"link-1"}));
    assert_eq!(links[3], json!({"source":1,"path":"paint","on":"link-2"}));
    assert_eq!(
        plan("foundLinks", json!({"flags":"phone","kinds":["web"]})),
        json!([])
    );
    let rows = plan(
        "plainRows",
        json!({"drawable":"shape","gives":"divider","on":"footer"}),
    );
    assert_eq!(
        rows[0],
        json!({"path":"divider","owner":"ListView","on":"footer","source":0,"solid":[0,0,0,0]})
    );
    assert_eq!(
        plan("plainRows", json!({"drawable":"picture"}))["error"],
        "The facts do not include the divider of the list"
    );
}

#[test]
fn a_collection_index_stays_with_the_winning_file() {
    let mut input = json!({"fields":[
        {"on":"first","path":"R.attr.font","value":"@font/regular"},
        {"on":"first","path":"R.attr.ttcIndex","value":"3"},
        {"on":"second","path":"R.attr.font","value":"@font/bold"},
        {"on":"second","path":"R.attr.fontWeight","value":500},
        {"on":"second","path":"R.attr.fontWeight","value":700}],
        "style":"bold","gives":"family"});
    let bold = plan("fontFile", input.clone());
    assert_eq!(
        bold[0],
        json!({"source":0,"path":"family","clearOn":true,"face":"@font/bold"})
    );
    input["weight"] = json!(400);
    assert_eq!(
        plan("fontFile", input.clone())[0]["face"],
        "@font/regular#3"
    );
    input["fields"] = json!([{"path":"R.attr.fontWeight","on":"first","value":700}]);
    assert_eq!(
        plan("fontFile", input)["error"],
        "The facts do not include the file of the font"
    );
}

#[test]
fn cursor_uses_only_a_solid_shape_and_the_locale_strut_only_extends() {
    let mut v =
        json!({"drawable":"shape","solid":true,"channels":[0,90,200,255],"width":3,"unit":"dp"});
    let cursor = plan("cursorBox", v.clone());
    assert_eq!(
        cursor[0]["model"],
        json!({"property":"caretColor","value":{"kind":"color","value":"#005ac8ff"}})
    );
    assert_eq!(
        cursor[1]["model"],
        json!({"property":"caretWidth","value":{"kind":"length","value":3,"unit":"dp"}})
    );
    v["channels"][0] = json!(300);
    assert!(
        plan("cursorBox", v.clone())[0]["model"]["value"]
            .get("value")
            .is_none()
    );
    v["drawable"] = json!("bitmap");
    assert_eq!(
        plan("cursorBox", v)["error"],
        "The text cursor is a picture, and the model has a cursor of one color"
    );
    let line = |locale| {
        plan(
            "languageLine",
            json!({"own":[9,3],"locale":locale,"size":10}),
        )
    };
    assert_eq!(line([8, 3]), json!([]));
    let strut = line([12, 4]);
    assert_eq!(strut[0]["model"]["value"]["value"], 1.6);
    assert_eq!(
        strut[1]["model"],
        json!({"property":"lineStrutLeadingDistribution","value":{"kind":"number","value":0.75}})
    );
    assert_eq!(strut[2]["model"]["value"]["value"], 0);
}

#[test]
fn window_color_precedence_requests_a_neutral_only_for_the_dark_scrim() {
    let mut v = json!({"rule":{"color":"supplied","on":"statusBar","gives":"paint"},
        "alpha":0,"contrast":true,"light":true});
    let light = plan("barBackground", v.clone());
    assert_eq!(light["drop"], json!(["supplied"]));
    assert_eq!(light["facts"][0]["value"], json!([255, 255, 255, 230]));
    v["alpha"] = json!(255);
    assert_eq!(plan("barBackground", v.clone()), json!({}));
    v["draws"] = json!(false);
    assert_eq!(
        plan("barBackground", v.clone())["facts"][0]["value"],
        json!([0, 0, 0, 255])
    );
    v["translucent"] = json!(true);
    assert_eq!(plan("barBackground", v.clone()), json!({"needDark":true}));
    v["dark"] = json!([1, 2, 3]);
    assert_eq!(
        plan("barBackground", v)["facts"][0]["value"],
        json!([1, 2, 3, 128])
    );
}

#[test]
fn window_parts_preserve_observed_paints_and_use_only_declared_defaults() {
    let divider = plan("barDivider", json!({"color":"paint","height":"height"}));
    assert_eq!(
        divider[0],
        json!({"path":"paint","source":0,"on":"navigationBar/divider"})
    );
    assert_eq!(
        divider[1],
        json!({"path":"height","value":1,"unit":"dp","on":"navigationBar/divider"})
    );
    assert_eq!(plan("behindWindow", json!({"gives":"back"})), json!({}));
    let paper = plan(
        "behindWindow",
        json!({"gives":"back","translucent":false,"wallpaper":true}),
    );
    assert_eq!(
        paper[0],
        json!({"source":0,"path":"back","on":"behindWindow"})
    );
    assert_eq!(
        plan("splitBar", json!({"gives":"v","narrow":false}))[0]["value"],
        "gone"
    );
    assert_eq!(
        plan("rightToLeft", json!({"gives":"d","supported":false}))[0]["value"],
        "ltr"
    );
    assert_eq!(
        plan("rightToLeft", json!({"gives":"d","supported":true}))[0]["source"],
        0
    );
}
