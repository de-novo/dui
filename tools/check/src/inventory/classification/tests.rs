use super::{Role, classify};
use crate::inventory::tests::row;
use serde_json::json;

#[test]
fn compose_abi_members_need_independent_kotlin_evidence() {
    let mut d = row("Compose", "compose-type", "api.Shade", "api.Shade");
    assert_eq!(classify(&d).role, Role::Container);
    d.kind = "compose-field".into();
    d.attributes = json!({"abiFlags":["enum"]});
    assert_eq!(classify(&d).role, Role::Unclassified);
    d.attributes["declaringClass"] = json!({"public":true,"kind":"ENUM_CLASS"});
    assert_eq!(classify(&d).role, Role::Value);
    d.attributes["abiFlags"] = json!(["synthetic", "bridge"]);
    d.kind = "compose-method".into();
    assert_eq!(classify(&d).role, Role::Unclassified);
    d.attributes["declaringClass"]["public"] = false.into();
    assert_eq!(classify(&d).role, Role::Excluded);
}

#[test]
fn presentation_members_need_their_sdk_owner_and_access_metadata() {
    for (p, k, name, attrs) in [
        (
            "iOS",
            "swift.property",
            "UIKit.UILabel.textColor",
            json!({"available":true}),
        ),
        (
            "macOS",
            "swift.property",
            "QuartzCore.CAShapeLayer.strokeStart",
            json!({"available":true}),
        ),
        (
            "GTK",
            "gir-property",
            "Widget.halign",
            json!({"writable":"1"}),
        ),
        (
            "Qt",
            "qml-property",
            "QQuickItem.width",
            json!({"receivers":["QtQuick/Item"]}),
        ),
        (
            "WinUI",
            "winui-property",
            "Microsoft.UI.Xaml.Controls.TextBlock.LineHeight",
            json!({"access":"get/set"}),
        ),
    ] {
        let mut d = row(p, k, name, "id");
        assert_eq!(classify(&d).role, Role::Unclassified, "{name}");
        d.attributes = attrs;
        assert_eq!(classify(&d).role, Role::Style, "{name}");
        d.path = format!("Other.{name}");
        assert_eq!(classify(&d).role, Role::Unclassified, "{name}");
    }
}

#[test]
fn view_modifier_must_belong_to_swiftui_and_produce_a_view() {
    let mut d = row(
        "macOS",
        "swift.method",
        "SwiftUICore.View.padding(_:_:)",
        "symbol",
    );
    d.attributes = json!({"available":true,"types":["Edge","CGFloat","View"],
                           "returns":[{"id":"s:7SwiftUI4ViewP","name":"View"}],
                           "owners":[["memberOf","s:7SwiftUI4ViewP"]]});
    assert_eq!(classify(&d).surface, Some("swiftui-view"));
    for field in ["returns", "owners", "available"] {
        let old = d.attributes[field].take();
        assert_eq!(classify(&d).role, Role::Unclassified);
        d.attributes[field] = old;
    }
    for t in [
        json!([{"name":"View","id":"other:View"}]),
        json!([{"name":"Optional"},{"name":"View","id":"s:7SwiftUI4ViewP"}]),
    ] {
        d.attributes["returns"] = t;
        assert_eq!(classify(&d).role, Role::Unclassified);
    }
    d.attributes["available"] = false.into();
    assert_eq!(classify(&d).role, Role::Excluded);
}
