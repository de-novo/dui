use super::*;
fn selected(v: &V, tag: &str) -> Vec<bool> {
    descendants(v)
        .into_iter()
        .filter(|row| row["tag"] == tag)
        .map(|row| rows(&row["control"]["state"]).any(|s| s == "selected"))
        .collect()
}
fn page(v: &V) -> V {
    list(&v["content"])
        .iter()
        .map(|row| row["content"][0].clone())
        .collect()
}
#[test]
fn clock_and_inherited_tab_controller() {
    let picker = node(
        "material.TimePickerDialog",
        json!({"initialTime":node("TimeOfDay",json!({"hour":15,"minute":30}))}),
    );
    let mut cases = vec![];
    for language in ["en", "de"] {
        for setting in [None, Some(false), Some(true)] {
            let child=setting.map_or_else(||picker.clone(),|value|node("widgets.MediaQuery",json!({"data":node("widgets.MediaQueryData",json!({"alwaysUse24HourFormat":value})),"child":picker})));
            cases.push(convert(
                "widgets.Localizations",
                json!({"locale":node("Locale",json!({"languageCode":language})),"child":child}),
            ));
        }
    }
    let tabs = ["One", "Two"].map(|name| node("material.Tab", json!({"text":name})));
    let bar = node("material.TabBar", json!({"tabs":tabs}));
    let own = node(
        "material.TabBar",
        json!({"tabs":tabs,"controller":node("material.TabController",json!({"index":0}))}),
    );
    let view = node(
        "material.TabBarView",
        json!({"children":[text("a"),text("b")]}),
    );
    let under = |children: V, initial: bool| {
        let mut args =
            json!({"length":2,"child":node("widgets.Column",json!({"children":children}))});
        if initial {
            args["initialIndex"] = json!(1);
        }
        convert("material.DefaultTabController", args)
    };
    cases.extend([
        under(json!([bar, view]), true),
        under(json!([own]), true),
        under(json!([view]), false),
    ]);
    let r = run(cases);
    for (v, expected) in r.iter().zip([
        "pm",
        "pm",
        "twenty-four",
        "twenty-four",
        "twenty-four",
        "twenty-four",
    ]) {
        assert!(
            descendants(v).iter().all(|n| n.get("open").is_none()),
            "{v}"
        );
        let picker = descendants(v)
            .into_iter()
            .find(|n| n["control"]["kind"] == "time-picker")
            .expect("picker");
        assert_eq!(picker["control"]["variant"], expected);
    }
    assert_eq!(selected(&r[6], "material.Tab"), [false, true]);
    assert!(selected(&r[6], "tab").is_empty());
    assert_eq!(selected(&r[7], "material.Tab"), [true, false]);
    for (i, letter) in [(6, "b"), (8, "a")] {
        let view = descendants(&r[i])
            .into_iter()
            .find(|v| v["tag"] == "material.TabBarView")
            .expect("view");
        assert_eq!(page(view), json!([letter]));
    }
}
#[test]
fn cupertino_controller_selection_and_fallback() {
    let items =
        ["One", "Two"].map(|label| node("widgets.BottomNavigationBarItem", json!({"label":label})));
    let mut cases = vec![];
    let controller = |args| node("cupertino.CupertinoTabController", args);
    for (control, index) in [
        (Some(controller(json!({"initialIndex":1}))), false),
        (
            Some(controller(
                json!({"index":{"$undefined":true},"initialIndex":1}),
            )),
            false,
        ),
        (
            Some(controller(json!({"index":null,"initialIndex":0}))),
            true,
        ),
        (Some(controller(json!({"initialIndex":0,"index":1}))), false),
        (None, true),
        (None, false),
        (Some(json!("tabs")), false),
    ] {
        let mut bar = json!({"items":items});
        if index {
            bar["currentIndex"] = json!(1);
        }
        let mut args = json!({"tabBar":node("cupertino.CupertinoTabBar",bar),"tabBuilder":{"result":[text("a"),text("b")]}});
        if let Some(control) = control {
            args["controller"] = control;
        }
        cases.push(convert("cupertino.CupertinoTabScaffold", args));
    }
    let r = run(cases);
    for row in &r[..5] {
        assert_eq!(
            selected(row, "widgets.BottomNavigationBarItem"),
            [false, true]
        );
        assert_eq!(page(row), json!(["b"]));
        assert!(row.get("open").is_none());
    }
    assert_eq!(page(&r[5]), json!(["a"]));
    assert!(
        r[6]["open"][0]
            .as_str()
            .expect("reason")
            .contains("controller")
    );
}
#[test]
fn counters_count_graphemes_and_honor_the_builder() {
    let controller = node("widgets.TextEditingController", json!({"text":"Te👩‍🍳"}));
    let mut cases = vec![];
    for mut args in [
        json!({"maxLength":10}),
        json!({"maxLength":-1}),
        json!({"maxLength":"TextField.noMaxLength"}),
        json!({}),
        json!({"maxLength":2}),
        json!({"maxLength":10,"buildCounter":{"result":text("3 of 10")}}),
        json!({"maxLength":10,"buildCounter":{"result":null}}),
        json!({"maxLength":10,"buildCounter":"count"}),
        json!({"maxLength":10,"decoration":node("material.InputDecoration",json!({"counterText":"own"}))}),
    ] {
        args["controller"] = controller.clone();
        cases.push(convert("material.TextField", args));
    }
    cases.push(convert(
        "material.TextFormField",
        json!({"initialValue":"Tea","maxLength":5}),
    ));
    let r = run(cases);
    for (i, s) in [(0, "3/10"), (1, "3"), (2, "3"), (8, "own"), (9, "3/5")] {
        assert_eq!(r[i]["slots"]["counter"], json!([s]));
    }
    for i in [3, 6] {
        assert!(r[i]["slots"].get("counter").is_none());
    }
    assert_eq!(r[4]["control"]["state"], json!(["error"]));
    assert_eq!(r[5]["slots"]["counter"][0]["content"][0], "3 of 10");
    assert!(
        r[7]["open"][0]
            .as_str()
            .expect("reason")
            .contains("buildCounter")
    );
}
#[test]
fn app_state_and_step_controls_use_actual_results() {
    let chip = |state| short(json!({"type":"Chip","result":text(state)}));
    let steps = ["One", "Two"].map(|title| {
        node(
            "material.Step",
            json!({"title":title,"content":title,"isActive":true}),
        )
    });
    let stepper = |builder: V| {
        convert(
            "material.Stepper",
            json!({"currentStep":1,"controlsBuilder":builder,"steps":steps}),
        )
    };
    let button = |value: V| json!(["convertCase",[{"platform":"Flutter","facts":[["material.ButtonStyle.backgroundColor",value]],"around":[]}]]);
    let r = run(vec![
        chip("isPressed"),
        chip("isSelected"),
        short(json!({"type":"StateChip"})),
        stepper(json!({"result":text("Step 2 of 2")})),
        stepper(json!("controls")),
        button(node(
            "widgets.WidgetStatePropertyAll",
            json!({"value":"#336699"}),
        )),
        button(json!("#336699")),
    ]);
    assert_eq!(r[0]["content"][0], "isPressed");
    assert_eq!(r[1]["content"][0], "isSelected");
    assert_eq!(
        r[2]["open"],
        json!(["What StateChip of the app builds is not known"])
    );
    let content = list(&r[3]["content"]);
    assert_eq!(content.len(), 2);
    assert!(content[0]["slots"].get("controls").is_none());
    assert_eq!(
        content[1]["slots"]["controls"][0]["content"][0],
        "Step 2 of 2"
    );
    assert!(gaps(&r[4])[0].contains("controlsBuilder"));
    assert_eq!(list(&r[5][0]["style"]), list(&r[6][0]["style"]));
}
