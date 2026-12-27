use super::{
    super::{
        classification::{Role, classify},
        tests::row,
    },
    Index,
};
use serde_json::json;

#[test]
fn gtk_owner_kind_and_c_symbol_disambiguate_callable_and_accessor() {
    let mut idx = Index::default();
    let mut doc = row("GTK", "method", "Box.set_spacing", "");
    doc.attributes = json!({"cSymbol":"gtk_box_set_spacing"});
    idx.insert(&doc);
    let mut sdk = row(
        "GTK",
        "gir-method",
        "Box.set_spacing",
        "class/Box.set_spacing",
    );
    sdk.attributes = json!({"setProperty":"spacing","identifier":"other_box_set_spacing"});
    assert!(idx.candidates(&sdk).is_empty());
    assert_eq!(classify(&sdk).role, Role::Unclassified);
    sdk.attributes["identifier"] = json!("gtk_box_set_spacing");
    assert_eq!(idx.candidates(&sdk), [doc.id]);
    sdk.attributes["setPair"] = true.into();
    assert_eq!(classify(&sdk).role, Role::Alias);
    sdk.kind = "gir-virtual-method".into();
    assert!(idx.candidates(&sdk).is_empty());
    sdk.kind = "gir-method".into();
    sdk.path = "Grid.set_spacing".into();
    assert!(idx.candidates(&sdk).is_empty());
}

#[test]
fn dartdoc_joins_distinguish_callable_paths_from_parameters_and_constants() {
    for (kind, raw, doc_kind, expected, attr) in [
        (
            "dart-method",
            "ui.Point.==",
            10,
            "ui.Point.operator ==",
            json!({"operator":true}),
        ),
        (
            "dart-constructor",
            "widgets.Box.new",
            2,
            "widgets.Box.Box.new",
            json!({}),
        ),
        (
            "dart-constructor",
            "widgets.Box.from",
            2,
            "widgets.Box.Box.from",
            json!({}),
        ),
        (
            "dart-field",
            "widgets.Box.zero",
            1,
            "widgets.Box.zero",
            json!({"const":true,"static":true}),
        ),
        (
            "dart-class",
            "widgets.Box",
            11,
            "widgets.Box",
            json!({"kind":"mixin"}),
        ),
        (
            "dart-variable",
            "painting.size",
            19,
            "painting.size",
            json!({"const":true}),
        ),
        (
            "dart-library-getter",
            "painting.size",
            20,
            "painting.size",
            json!({}),
        ),
        (
            "dart-class",
            "painting.Size",
            5,
            "painting.Size",
            json!({"kind":"enum"}),
        ),
        (
            "dart-function",
            "painting.draw",
            8,
            "painting.draw",
            json!({}),
        ),
        (
            "dart-alias",
            "painting.Callback",
            21,
            "painting.Callback",
            json!({}),
        ),
    ] {
        let mut idx = Index::default();
        let doc = row(
            "Flutter",
            &format!("dartdoc-{doc_kind}"),
            expected,
            "source",
        );
        idx.insert(&doc);
        let mut sdk = row("Flutter", kind, raw, "lib/source.dart#L12");
        sdk.attributes = attr;
        assert_eq!(idx.candidates(&sdk), [doc.id], "{expected}");
        sdk.kind = "dart-parameter".into();
        assert!(idx.candidates(&sdk).is_empty());
        sdk.kind = kind.into();
        sdk.path = format!("unrelated.{raw}");
        assert!(idx.candidates(&sdk).is_empty());
    }
}

#[test]
fn only_the_anonymous_type_of_an_unambiguous_qt_item_group_is_joined() {
    let mut idx = Index::default();
    let doc = row("Qt", "property", "Item.layer.enabled", "");
    idx.insert(&doc);
    let mut group = row("Qt", "qml-property", "Widget.layer", "qt#1");
    group.attributes = json!({"type":"Layer","receivers":["QtQuick/Item"]});
    idx.observe(&group);
    let mut child = row("Qt", "qml-property", "Layer.enabled", "qt#2");
    assert_eq!(idx.candidates(&child), [doc.id]);
    child.attributes = json!({"receivers":["Other/Layer"]});
    assert!(idx.candidates(&child).is_empty());
    child.attributes = json!({});
    group.path = "Widget.anchors".into();
    idx.observe(&group);
    assert!(idx.candidates(&child).is_empty());
}

#[test]
fn a_winui_identifier_can_match_its_own_name_but_not_the_named_property() {
    let mut idx = Index::default();
    let prop = row("WinUI", "member", "Control.X", "");
    idx.insert(&prop);
    let sdk = row(
        "WinUI",
        "winui-identifier",
        "Microsoft.UI.Xaml.Control.XProperty",
        "ref",
    );
    assert!(idx.candidates(&sdk).is_empty());
    let name = row("WinUI", "member", "Control.XProperty", "");
    idx.insert(&name);
    assert_eq!(idx.candidates(&sdk), [name.id]);
    assert_eq!(classify(&sdk).role, Role::Alias);
}

#[test]
fn a_single_get_set_pair_can_share_a_dartdoc_path_but_overloads_cannot() {
    let mut idx = Index::default();
    let field = row("Flutter", "dartdoc-16", "ui.View.style", "api.html");
    idx.insert(&field);
    let getter = row(
        "Flutter",
        "dart-getter",
        "ui.View.style",
        "src/view.dart#L10",
    );
    let mut setter = row(
        "Flutter",
        "dart-setter",
        "ui.View.style",
        "src/view.dart#L11",
    );
    idx.observe(&getter);
    idx.observe(&setter);
    assert_eq!(idx.candidates(&getter), [field.id.as_str()]);
    assert_eq!(idx.candidates(&setter), [field.id.as_str()]);
    setter.identity = "src/other.dart#L10".into();
    idx.observe(&setter);
    assert!(idx.candidates(&getter).is_empty());
    let doc = row("Flutter", "dartdoc-10", "ui.V.operator -", "api-minus.html");
    idx.insert(&doc);
    let mut operator = row("Flutter", "dart-method", "ui.V.-", "v.dart#L12");
    operator.attributes = json!({"operator":true});
    idx.observe(&operator);
    operator.identity = "v.dart#L16".into();
    idx.observe(&operator);
    assert!(idx.candidates(&operator).is_empty());
}

#[test]
fn a_qml_export_must_resolve_to_one_declaring_type_across_versions() {
    let mut idx = Index::default();
    let doc = row("Qt", "type", "QtQuick.Frame", "");
    idx.insert(&doc);
    let mut other = row("Qt", "qml-type", "QOtherFrame", "quick#L4");
    other.attributes = json!({"exports":["Private/Frame 2.1"]});
    let mut api = row("Qt", "qml-type", "QPublicFrame", "quick#L2");
    api.attributes = json!({"exports":["QtQuick/Frame 2.1","QtQuick/Frame 6.0"]});
    idx.observe(&api);
    idx.observe(&other);
    assert!(idx.candidates(&other).is_empty());
    assert_eq!(idx.candidates(&api), [doc.id.as_str()]);
    other.attributes = api.attributes.clone();
    idx.observe(&other);
    assert!(idx.candidates(&api).is_empty());
}
