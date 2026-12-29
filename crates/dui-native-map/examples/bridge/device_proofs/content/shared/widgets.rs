use super::*;
fn flutter(kind: &str, args: V) -> V {
    root("flutter", kind, args)
}
#[test]
fn class_override_and_absent_arguments() {
    let prepare = |kind: &str| json!(["adapters/native-map/content-host.mts#content",["widgets.prepare",{"platform":"gtk","type":kind,"arguments":{"icon-name":"go-home"}}]]);
    let missing = json!({"$undefined":true});
    let outer = json!({"initialIndex":2});
    let tabs = node("material.TabBarView", json!({"controller":missing}));
    let controller = node(
        "material.DefaultTabController",
        json!({"initialIndex":missing}),
    );
    let data = node(
        "widgets.MediaQueryData",
        json!({"alwaysUse24HourFormat":missing}),
    );
    let query = node("widgets.MediaQuery", json!({"data":data}));
    let mut expected = tabs.clone();
    expected["arguments"]["initialIndex"] = json!(2);
    expected["environment"] = outer.clone();
    let mut inherited = controller.clone();
    inherited["environment"] = outer.clone();
    let mut cases = vec![
        prepare("GtkButton"),
        prepare("GtkStackPage"),
        json!(["adapters/native-map/proof-host.mts#proofPorts", []]),
    ];
    for (widget, environment, expected) in [
        (tabs, outer.clone(), expected),
        (controller, outer, inherited),
        (query.clone(), json!({}), query),
    ] {
        let i = cases.len();
        cases.push(json!([
            "adapters/native-map/content-host.mts#content",
            ["widgets.place", widget, environment, "flutter"]
        ]));
        // A missing key and a key whose value is undefined serialize alike.
        cases.push(json!(["invoke",[{"$reply":[2,"same"]},{"$reply":[i]},expected]]));
    }
    let r = run(cases);
    assert_eq!(
        r[0]["arguments"]["icon-name"],
        node("GtkImage", json!({"icon-name":"go-home"}))
    );
    assert_eq!(r[1]["arguments"]["icon-name"], "go-home");
    for i in [4, 6, 8] {
        assert_eq!(r[i], true, "{}", r[i - 1]);
    }
}
#[test]
fn adaptive_custom_and_unknown_glyphs() {
    let mut cases = vec![];
    for apple in [Some(true), Some(false), None] {
        let mut input = flutter("widgets.Icon", json!({"icon":"Icons.adaptive.share"}));
        if let Some(apple) = apple {
            input["apple"] = json!(apple);
        }
        cases.push(input);
    }
    let custom = node(
        "widgets.IconData",
        json!({"codePoint":0xe900,"fontFamily":"Brand","fontPackage":"brand_icons"}),
    );
    cases.extend([
        flutter("widgets.Icon",json!({"icon":custom})),
        root("winui","FontIcon",json!({"Glyph":"\u{e80f}"})),
        root("winui","FontIcon",json!({"Glyph":"A","FontFamily":"/Assets/a.ttf#Brand"})),
        flutter("widgets.Icon",json!({"icon":"Icons.no_such_icon"})),
        root("gtk","GtkStackPage",json!({"icon-name":"go-next-symbolic","child":node("GtkLabel",json!({"label":"inside"}))})),
        root("gtk","GtkIconPaintable",json!({"icon-name":"go-next-symbolic"})),
        root("gtk","GtkFixed",json!({"icon-name":"go-next-symbolic"}))
    ]);
    let r = trees(cases);
    assert_eq!(r[0]["symbol"]["name"], "ios_share");
    assert_eq!(r[1]["symbol"]["name"], "share");
    assert_eq!(list(&r[2]["unresolvedStyle"]).len(), 1);
    assert_eq!(
        r[3]["symbol"],
        json!({"set":"custom","name":"U+E900","glyph":{"character":"\u{e900}","families":["packages/brand_icons/Brand"]}})
    );
    assert_eq!(
        r[4]["symbol"]["glyph"]["families"],
        json!(["Segoe Fluent Icons", "Segoe MDL2 Assets"])
    );
    assert_eq!(r[5]["symbol"]["glyph"]["families"], json!(["Brand"]));
    assert!(r[6].get("symbol").is_none());
    assert_eq!(list(&r[6]["unresolvedStyle"]).len(), 1);
    assert_eq!(
        r[6]["unresolvedStyle"][0]["reason"],
        "The argument icon of widgets.Icon is not converted"
    );
    assert_eq!(texts(&r[7]), ["inside"]);
    assert!(r[7].get("unresolvedStyle").is_none());
    assert_eq!(r[8]["symbol"]["name"], "go-next-symbolic");
    assert!(
        r[9]["unresolvedStyle"][0]["reason"]
            .as_str()
            .expect("reason")
            .contains("argument icon-name of GtkFixed")
    );
}
#[test]
fn provider_sources_and_displayed_children() {
    let asset = node(
        "painting.AssetImage",
        json!({"assetName":"images/logo.png"}),
    );
    let resize = node(
        "painting.ResizeImage",
        json!({"imageProvider":asset,"width":20}),
    );
    let remote = node("ImageSource", json!({"uri":"https://example.com/a.png"}));
    let span = node(
        "painting.TextSpan",
        json!({"text":"bold","children":[node("TextSpan",json!({"text":"er"}))]}),
    );
    let rich = node("painting.TextSpan", json!({"text":"a ","children":[span]}));
    let delegate = node(
        "widgets.SliverChildListDelegate",
        json!({"children":["a","b"]}),
    );
    let r = trees([
        flutter("widgets.Image", json!({"image":asset})),
        flutter("widgets.Image", json!({"image":resize})),
        root("react-native", "Image", json!({"source":remote})),
        root(
            "winui",
            "BitmapIcon",
            json!({"UriSource":"ms-appx:///a.png"}),
        ),
        flutter("widgets.RichText", json!({"text":rich})),
        flutter(
            "widgets.IndexedStack",
            json!({"index":1,"children":["a","b","c"]}),
        ),
        flutter(
            "widgets.IndexedStack",
            json!({"index":null,"children":["a"]}),
        ),
        flutter("widgets.Visibility", json!({"child":"a","replacement":"b"})),
        flutter(
            "widgets.Visibility",
            json!({"visible":false,"child":"a","replacement":"b"}),
        ),
        flutter(
            "widgets.AnimatedCrossFade",
            json!({"firstChild":"a","secondChild":"b","crossFadeState":"CrossFadeState.showSecond"}),
        ),
        flutter(
            "widgets.NavigationToolbar",
            json!({"$ordered":[["trailing","c"],["leading","a"],["middle","b"]]}),
        ),
        flutter("widgets.ListView", json!({"childrenDelegate":delegate})),
        root(
            "gtk",
            "GtkCenterBox",
            json!({"$ordered":[["end-widget","c"],["center-widget","b"],["start-widget","a"]]}),
        ),
    ]);
    for (row, path) in r.iter().zip([
        "images/logo.png",
        "images/logo.png",
        "https://example.com/a.png",
        "ms-appx:///a.png",
    ]) {
        assert_eq!(row["role"], "image");
        assert_eq!(row["props"]["src"]["value"], path);
    }
    assert_eq!(texts(&r[4]), ["a ", "bold", "er"]);
    assert_eq!(styles(&r[4]["children"][0])["display"], "inline");
    for i in [5, 8, 9] {
        assert_eq!(texts(&r[i]), ["b"]);
    }
    assert!(texts(&r[6]).is_empty());
    assert_eq!(texts(&r[7]), ["a"]);
    for i in [10, 12] {
        assert_eq!(texts(&r[i]), ["a", "b", "c"]);
    }
    assert_eq!(texts(&r[11]), ["a", "b"]);
}
#[test]
fn field_dialog_lists_and_table_slots() {
    let icon = node("widgets.Icon", json!({"icon":"Icons.person"}));
    let decoration = node(
        "material.InputDecoration",
        json!({"labelText":"Name","hintText":"Ada","prefixIcon":icon,"errorText":"Required"}),
    );
    let items = ["en", "ko"].map(|value| {
        node(
            "material.DropdownMenuItem",
            json!({"value":value,"child":value.to_uppercase()}),
        )
    });
    let model = node("GtkStringList", json!({"strings":["one","two"]}));
    let columns = ["Name", "Age"].map(|label| node("material.DataColumn", json!({"label":label})));
    let cells = ["Ada", "36"].map(|child| node("material.DataCell", json!({"child":child})));
    let row = node("material.DataRow", json!({"cells":cells,"selected":true}));
    let r = trees([
        flutter("material.TextField", json!({"decoration":decoration})),
        flutter(
            "material.AboutDialog",
            json!({"applicationName":"App","applicationVersion":"1.2"}),
        ),
        root(
            "gtk",
            "GtkAlertDialog",
            json!({"message":"Delete?","detail":"Forever","buttons":["Cancel","Delete"]}),
        ),
        root("gtk", "GtkAlertDialog", json!({"buttons":["OK"]})),
        root(
            "gtk",
            "GtkEntry",
            json!({"buffer":node("GtkEntryBuffer",json!({"text":"abc"}))}),
        ),
        flutter(
            "material.DropdownButton",
            json!({"items":items,"value":"ko","hint":"Language"}),
        ),
        root("gtk", "GtkDropDown", json!({"model":model,"selected":1})),
        flutter(
            "material.DataTable",
            json!({"rows":[row],"columns":columns}),
        ),
    ]);
    assert_eq!(list(&r[0]["control"]["slots"]["leading-icon"]).len(), 1);
    assert_eq!(slots(&r[0])["label"], json!(["Name"]));
    assert_eq!(r[0]["control"]["state"], json!(["error"]));
    assert_eq!(slots(&r[1]), json!({"title":["App"],"version":["1.2"]}));
    assert_eq!(
        slots(&r[2]),
        json!({"actions":["Cancel","Delete"],"text":["Forever"],"title":["Delete?"]})
    );
    assert_eq!(r[3]["children"][0]["control"]["look"], "adwaita");
    assert_eq!(slots(&r[4]), json!({"text":["abc"]}));
    assert_eq!(texts(&r[5]), ["Language", "KO"]);
    assert_eq!(texts(&r[6]), ["two"]);
    let cells: V = rows(&r[7]["children"])
        .map(|node| {
            let c = &node["control"];
            json!([c["kind"], c["variant"], c["state"]])
        })
        .collect();
    assert_eq!(
        cells,
        json!([
            ["table-row", "header", null],
            ["table-row", null, ["selected"]]
        ])
    );
    assert_eq!(texts(&r[7]), ["Name", "Age", "Ada", "36"]);
}
#[test]
fn stock_glyphs_and_control_slots() {
    let r = trees([
        flutter("widgets.Icon", json!({"icon":"Icons.home"})),
        flutter("widgets.Icon", json!({"icon":"Icons.arrow_back"})),
        root("winui", "SymbolIcon", json!({"Symbol":"Home"})),
        root("gtk", "GtkImage", json!({"icon-name":"go-home-symbolic"})),
        root("gtk", "GtkButton", json!({"icon-name":"list-add-symbolic"})),
        root(
            "winui",
            "AppBarButton",
            json!({"Icon":"Accept","Label":"Done"}),
        ),
    ]);
    assert_eq!(
        r[0]["symbol"],
        json!({"set":"material-icons","name":"home","glyph":{"character":"\u{e318}","families":["MaterialIcons"]}})
    );
    assert_eq!(styles(&r[0])["fontSize"], 24);
    assert!(r[0].get("unresolvedStyle").is_none());
    assert_eq!(styles(&r[1])["contentMirroring"], "rtl");
    assert_eq!(
        r[2]["symbol"]["glyph"]["character"]
            .as_str()
            .expect("glyph")
            .chars()
            .next()
            .map(u32::from),
        Some(57615)
    );
    assert_eq!(
        r[3]["symbol"],
        json!({"set":"freedesktop","name":"go-home-symbolic"})
    );
    assert_eq!(r[4]["children"][0]["symbol"]["name"], "list-add-symbolic");
    assert_eq!(r[5]["children"][0]["symbol"]["name"], "Accept");
}
#[test]
fn selected_items_and_active_icons() {
    let icon = |name: &str| node("Icon", json!({"icon":name}));
    let items = ["a", "b"].map(|label| {
        node(
            "widgets.BottomNavigationBarItem",
            json!({"label":label,"icon":icon("Icons.home"),"activeIcon":icon("Icons.star")}),
        )
    });
    let segments = ["day", "week"].map(|value| {
        node(
            "material.ButtonSegment",
            json!({"value":value,"label":value}),
        )
    });
    let radio = |group: &str| {
        flutter(
            "material.Radio",
            json!({"value":"a","groupValue":group,"onChanged":"f"}),
        )
    };
    let r = trees([
        flutter(
            "material.BottomNavigationBar",
            json!({"items":items,"currentIndex":1}),
        ),
        flutter(
            "material.SegmentedButton",
            json!({"segments":segments,"selected":["week"]}),
        ),
        flutter(
            "cupertino.CupertinoSegmentedControl",
            json!({"children":{"a":"A","b":"B"},"groupValue":"a"}),
        ),
        radio("a"),
        radio("b"),
    ]);
    for (i, selected) in [1, 1, 0].into_iter().enumerate() {
        let children = list(&r[i]["children"]);
        assert_eq!(children.len(), 2);
        for (index, child) in children.iter().enumerate() {
            let state = &child["control"]["state"];
            if selected == index {
                assert_eq!(state, &json!(["selected"]));
            } else {
                assert!(state.is_null() || state == &json!([]));
            }
        }
    }
    for (i, name) in ["home", "star"].into_iter().enumerate() {
        assert_eq!(r[0]["children"][i]["children"][0]["symbol"]["name"], name);
    }
    assert_eq!(r[3]["control"]["state"], json!(["checked"]));
    assert!(r[4]["control"].get("state").is_none());
}
