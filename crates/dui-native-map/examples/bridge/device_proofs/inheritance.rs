//! Read the innermost control through the same tree as the offline converter.
use super::*;
fn material(name: &str, args: V) -> V {
    node(&format!("material.{name}"), args)
}
fn data(args: V) -> V {
    material("ThemeData", args)
}
fn app(theme: V, home: V) -> V {
    material("MaterialApp", json!({"theme":data(theme),"home":home}))
}
fn inspect(tree: &V, control: &mut V, open: &mut Vec<V>) {
    if let Some(rows) = tree["unresolvedStyle"].as_array() {
        open.extend(rows.iter().map(|row| row["reason"].clone()))
    }
    if tree["control"].is_object() {
        *control = tree["control"].clone()
    }
    if let Some(children) = tree["children"].as_array() {
        for child in children {
            inspect(child, control, open)
        }
    }
}
fn shown(cases: Vec<V>) -> Vec<V> {
    let input = cases
        .into_iter()
        .map(|mut widget| {
            widget["platform"] = json!("flutter");
            widget["location"] = json!({"file":"app","line":1,"column":1});
            json!(["controlTree",[widget,{"$callback":{}}]])
        })
        .collect();
    run(input)
        .iter()
        .map(|tree| {
            let mut control = V::Null;
            let mut open = Vec::new();
            inspect(tree, &mut control, &mut open);
            assert!(control.is_object());
            json!([control["size"], control["numbers"], open])
        })
        .collect()
}
fn density(step: i32) -> V {
    json!({"density-horizontal":step,"density-vertical":step})
}
#[test]
fn nearest_theme_copy_and_explicit_fields() {
    let tile = material("ListTile", json!({"title":"One"}));
    let theme = json!({"visualDensity":"VisualDensity.compact","listTileTheme":material("ListTileThemeData",json!({"dense":true}))});
    let said = material(
        "ListTile",
        json!({"title":"One","dense":false,"visualDensity":material("VisualDensity",json!({"horizontal":0,"vertical":1}))}),
    );
    let within = |inner: V| {
        app(
            json!({"visualDensity":"VisualDensity.compact"}),
            material(
                "Theme",
                json!({"data":inner,"child":material("Checkbox",json!({"value":true}))}),
            ),
        )
    };
    let local = |kind| {
        material(
            "ListTileTheme",
            json!({"dense":true,"child":material(kind,json!({"visualDensity":"VisualDensity.compact","child":tile}))}),
        )
    };
    let rows = shown(vec![
        app(theme.clone(), tile.clone()),
        app(theme, said),
        within(data(json!({}))),
        within(material("ThemeData.copyWith", json!({}))),
        within(material(
            "ThemeData.copyWith",
            json!({"visualDensity":"VisualDensity.comfortable"}),
        )),
        local("ListTileTheme"),
        local("ListTileTheme.merge"),
        app(
            json!({"listTileTheme":material("ListTileThemeData",json!({"dense":true,"visualDensity":"VisualDensity.compact"}))}),
            material("ListTileTheme", json!({"child":tile})),
        ),
    ]);
    assert_eq!(rows[0], json!(["dense", density(-2), []]));
    assert_eq!(
        rows[1],
        json!([null,{"density-horizontal":0,"density-vertical":1},[]])
    );
    assert_eq!(rows[2][1], V::Null);
    assert_eq!(rows[3][1], density(-2));
    assert_eq!(rows[4][1], density(-1));
    assert_eq!(rows[5], json!([null, density(-2), []]));
    assert_eq!(rows[6], rows[0]);
    assert_eq!(rows[7], json!(["dense", null, []]));
}
#[test]
fn nested_styles_and_platform_defaults() {
    let style = |step: &str| {
        material(
            "ButtonStyle",
            json!({"visualDensity":format!("VisualDensity.{step}")}),
        )
    };
    let button = |args: V| {
        material(
            "FilledButtonTheme",
            json!({"data":material("FilledButtonThemeData",json!({"style":style("compact")})),"child":material("FilledButton",args)}),
        )
    };
    let field = |args: V| {
        app(
            json!({"inputDecorationTheme":material("InputDecorationThemeData",json!({"isDense":true,"floatingLabelBehavior":"FloatingLabelBehavior.never"}))}),
            material(
                "TextField",
                json!({"decoration":material("InputDecoration",args)}),
            ),
        )
    };
    let check = |theme| app(theme, material("Checkbox", json!({"value":false})));
    let rows = shown(vec![
        button(json!({"child":"OK"})),
        button(json!({"child":"OK","style":style("comfortable")})),
        field(json!({"labelText":"Name"})),
        field(json!({"isDense":false,"floatingLabelBehavior":"FloatingLabelBehavior.always"})),
        check(json!({"platform":"TargetPlatform.windows"})),
        check(
            json!({"platform":"TargetPlatform.windows","visualDensity":"VisualDensity.standard"}),
        ),
        check(
            json!({"platform":"TargetPlatform.android","visualDensity":"VisualDensity.adaptivePlatformDensity"}),
        ),
        check(json!({"visualDensity":"VisualDensity.adaptivePlatformDensity"})),
    ]);
    assert_eq!(rows[0][1], density(-2));
    assert_eq!(rows[1][1], density(-1));
    assert_eq!(rows[2], json!(["dense",{"label-raised":0},[]]));
    assert_eq!(rows[3], json!([null,{"label-raised":1},[]]));
    assert_eq!(rows[4][1], density(-2));
    assert_eq!(rows[5][1], V::Null);
    assert_eq!(rows[6], json!([null, null, []]));
    assert_eq!(
        rows[7][2],
        json!([
            "The argument visualDensity of material.Checkbox is not a known part of the control"
        ])
    );
}
#[test]
fn dark_scheme_selection_and_unknown_theme_facts() {
    let radio = material("Radio", json!({"value":1}));
    let themed = |mode: Option<&str>| {
        let mut args = json!({"theme":data(json!({})),"darkTheme":data(json!({"visualDensity":"VisualDensity.compact"})),"home":radio});
        if let Some(mode) = mode {
            args["themeMode"] = json!(mode)
        }
        material("MaterialApp", args)
    };
    let rows = shown(vec![
        themed(Some("ThemeMode.dark")),
        themed(Some("ThemeMode.light")),
        themed(None),
        app(json!({"useMaterial3":true}), radio.clone()),
        app(json!({"useMaterial3":false}), radio),
    ]);
    assert_eq!(rows[0][1], density(-2));
    assert_eq!(rows[1], json!([null, null, []]));
    assert_eq!(
        rows[2][2],
        json!(["The argument darkTheme of material.MaterialApp is not converted"])
    );
    assert_eq!(rows[3][2], json!([]));
    assert_eq!(
        rows[4][2],
        json!(["What theme.useMaterial3 does to material.MaterialApp is not converted"])
    );
}

mod flutter;
