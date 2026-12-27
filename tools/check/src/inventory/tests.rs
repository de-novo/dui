use super::{
    Platform,
    classification::{self, Role},
    evidence::{Link, Status},
    facts::{self, Declaration},
    join::Index,
};
use serde_json::{Value, json};

fn row(platform: &str, kind: &str, path: &str, identity: &str) -> Declaration {
    let mut d = Declaration {
        id: String::new(),
        platform: platform.into(),
        kind: kind.into(),
        path: path.into(),
        identity: identity.into(),
        source: "sdk-file".into(),
        mapping: None,
        binding: None,
        attributes: json!({}),
    };
    d.id = d.fingerprint().expect("declaration id");
    d
}

#[test]
fn pinned_sources_and_catalog_use_the_same_identity_encoding() {
    let mut d = row("Android", "attribute", "R.attr.absListViewStyle", "");
    d.source = "android.html".into();
    d.mapping = Some("converter-bundle".into());
    d.attributes = Value::Null;
    d.id = "api-0138e8a0c687c81bf1d4".into();
    d.check(false).expect("catalog fixture");
    d.source = "mirror.html".into();
    assert!(d.check(false).is_err());
    let pins = facts::editions().expect("reviewed SDK pins");
    assert!(
        pins.values()
            .any(|p| p.platform == "Compose" && p.reader == "jvm")
    );
}

#[test]
fn source_member_requires_full_apple_identity_and_availability() {
    let name = "UIKit.Label.color";
    let mut index = Index::default();
    let key = row("iOS", "swift.property", name, "usr-a");
    index.insert(&key);
    assert_eq!(index.candidates(&key), [key.id.as_str()]);
    for other in [
        row("iOS", "swift.property", name, "usr-b"),
        row("macOS", "swift.property", name, "usr-a"),
        row("iOS", "swift.method", name, "usr-a"),
    ] {
        assert!(index.candidates(&other).is_empty());
    }
    let mut foreign = key;
    foreign.attributes = json!({"available":false});
    assert_eq!(
        classification::classify(&foreign, true).role,
        Role::Excluded
    );
}

#[test]
fn docs_arguments_disambiguate_android_overloads() {
    let name = "android.widget.TextView.setTextSize";
    let mut index = Index::default();
    let one = row("Android", "method", name, "setTextSize(float)");
    let two = row("Android", "method", name, "setTextSize(int,%20float)");
    index.insert(&one);
    index.insert(&two);
    let mut sdk = row("Android", "android-method", name, "member");
    sdk.attributes = json!({"descriptor":"(IF)V"});
    assert_eq!(index.candidates(&sdk), [two.id.as_str()]);
    sdk.attributes = json!({"descriptor":"(F)V"});
    assert_eq!(index.candidates(&sdk), [one.id.as_str()]);
    sdk.attributes = json!({"descriptor":"(I)V"});
    assert!(index.candidates(&sdk).is_empty());
}

#[test]
fn receiver_and_declaring_type_block_name_only_matches() {
    let mut index = Index::default();
    let declared = row("ReactNative", "field", "ViewStyle.overflow", "Layout");
    index.insert(&declared);
    let mut actual = row(
        "ReactNative",
        "rn-field",
        "ViewStyle.overflow",
        "package#L1",
    );
    actual.attributes = json!({"declaredBy":"Image"});
    assert!(index.candidates(&actual).is_empty());
    actual.attributes = json!({"declaredBy":"Layout"});
    assert_eq!(index.candidates(&actual), [declared.id.as_str()]);

    let anchor = row("Qt", "property", "Item.anchors.left", "");
    index.insert(&anchor);
    let mut relation = row("Qt", "qml-property", "Type.anchors", "qml#1");
    relation.attributes = json!({"receivers":["Private/Item"],"type":"Edge"});
    index.observe(&relation);
    let edge = row("Qt", "qml-property", "Edge.left", "qml#2");
    assert!(index.candidates(&edge).is_empty());
    relation.attributes["receivers"] = json!(["QtQuick/Item"]);
    index.observe(&relation);
    assert_eq!(index.candidates(&edge), [anchor.id.as_str()]);
}

#[test]
fn evidence_cannot_propagate_across_stages_or_close_the_denominator() {
    let mut link = Link::default();
    link.properties.insert("color".into());
    link.all_registered_gpui.insert("color".into());
    let stages = link.stages(false);
    assert_eq!(stages.official, Status::Unknown);
    assert_eq!(stages.model, Status::Unknown);
    assert_eq!(stages.gpui, Status::Partial);
    assert_eq!(stages.original, Status::Unknown);
    link.sample_numbers.insert(3);
    let measured = link.stages(true);
    assert_eq!(measured.official, Status::Confirmed);
    assert_eq!(measured.model, Status::Partial);
    assert_eq!(measured.source_conversion, Status::Unknown);
    assert_eq!(measured.regression, Status::Partial);
    let mut count = Platform {
        catalog_rows: 1,
        catalog_matched: 1,
        ..Platform::default()
    };
    let name = row("GTK", "gtk-css", "Gtk.font-variant", "sheet:1");
    let other = row("GTK", "gtk-css", "Gtk.font-variant", "sheet:2");
    count.record(&name, classification::classify(&name, true), &link);
    count.record(
        &other,
        classification::classify(&other, false),
        &Link::default(),
    );
    count.finish().expect("two definitions, one spelling");
    assert!(count.complete_style_count.is_none());
    assert_eq!(count.candidate_stages.len(), 6);
    assert_eq!(count.candidate_stages["official"].confirmed, 2);
    assert_eq!(count.candidate_stages["regression"].unknown, 1);
    assert_eq!(count.candidate_stages["regression"].partial, 1);
    assert_eq!(count.candidate_stages["regression"].confirmed, 0);
    assert_eq!(count.candidate_stages["sourceConversion"].unknown, 2);
    assert_eq!(count.candidate_stages["gpui"].confirmed, 0);
    assert_eq!(count.surfaces["gtk-css"].names, 1);
    assert_eq!(count.surfaces["gtk-css"].names_with_destination, 0);
}

#[test]
fn conditions_aliases_and_debug_switches_do_not_expand_style_counts() {
    let mut alias = row("Web", "css-property", "prefix", "ref");
    alias.attributes = json!({"legacyAliasOf":"property"});
    assert_eq!(classification::classify(&alias, true).role, Role::Alias);
    for (name, role) in [
        ("Style.text", Role::Container),
        ("Style.debug", Role::Excluded),
        ("Style.mouse_cursor", Role::Style),
        ("Style.allow_concurrent_scroll", Role::Condition),
    ] {
        assert_eq!(
            classification::classify(&row("GPUI", "gpui-field", name, "a"), false).role,
            role
        );
    }
}

#[test]
fn compose_identity_requires_a_public_owner_and_the_whole_kotlin_signature() {
    let mut index = Index::default();
    let arg = json!({"name":"gap","type":"example.Dp","optional":true});
    let mut base = row(
        "Compose",
        "modifier",
        "example.LabelKt.gap",
        "metadata-signature",
    );
    base.attributes = json!({"signature":{"arguments":[arg],"receiver":"example.Modifier","result":"example.Modifier"}});
    index.insert(&base);
    let mut api = row(
        "Compose",
        "compose-method",
        "example.LabelKt.gap-abc",
        "example.LabelKt#gap-abc:(F)V",
    );
    api.attributes = json!({"kotlin":{
        "role":"function","owner":"example.LabelKt","member":"gap",
        "public":true,"arguments":[arg],"receiver":"example.Modifier","result":"example.Modifier"
    }});
    assert_eq!(index.candidates(&api), [base.id.as_str()]);
    for (key, other) in [
        ("owner", json!("elsewhere.LabelKt")),
        ("receiver", json!("")),
        ("result", json!("example.Other")),
        ("arguments", json!([])),
        (
            "arguments",
            json!([{"name":"gap","type":"example.Dp","optional":false}]),
        ),
        ("public", json!(false)),
    ] {
        let old = api.attributes["kotlin"][key].take();
        api.attributes["kotlin"][key] = other;
        assert!(index.candidates(&api).is_empty(), "{key}");
        if key == "public" {
            assert_eq!(classification::classify(&api, true).role, Role::Excluded);
        }
        api.attributes["kotlin"][key] = old;
    }
    api.attributes = Value::Null;
    assert!(index.candidates(&api).is_empty());
    assert_eq!(
        classification::classify(&api, false).role,
        Role::Unclassified
    );
}

#[test]
fn compose_extension_getter_cannot_replace_a_member_property() {
    let mut index = Index::default();
    let base = row("Compose", "property", "example.Palette.tint", "property");
    index.insert(&base);
    let mut getter = row(
        "Compose",
        "compose-method",
        "example.Palette.getTint",
        "example.Palette#getTint:()I",
    );
    getter.attributes = json!({"kotlin":{
        "role":"val","owner":"example.Palette","member":"tint","public":true,"receiver":""
    }});
    assert_eq!(index.candidates(&getter), [base.id.as_str()]);
    getter.attributes["kotlin"]["receiver"] = json!("example.Alternate");
    assert!(index.candidates(&getter).is_empty());
}

#[test]
fn webref_terms_do_not_inflate_screen_properties() {
    for (kind, name, role) in [
        ("css-type", "length", Role::Value),
        ("css-function", "rect()", Role::Value),
        ("css-property", "page", Role::Excluded),
        ("css-property", "nav-down", Role::Condition),
        ("css-property", "color", Role::Style),
        ("css-descriptor", "@page/size", Role::Excluded),
        ("css-descriptor", "@counter-style/speak-as", Role::Excluded),
        ("css-descriptor", "@counter-style/prefix", Role::Style),
        ("css-descriptor", "@media/width", Role::Condition),
        ("css-descriptor", "@font-face/font-style", Role::Style),
        ("css-descriptor", "@future/width", Role::Unclassified),
    ] {
        let decision = classification::classify(&row("Web", kind, name, "site"), false);
        assert_eq!(decision.role, role);
    }
    let speech = row(
        "Web",
        "css-property",
        "speak",
        "https://drafts.csswg.org/css-speech-1/#propdef-speak",
    );
    assert_eq!(classification::classify(&speech, true).role, Role::Excluded);
    let mut link = Link::default();
    link.compiled_lines.insert(14);
    let stage = link.stages(true);
    assert_eq!(stage.source_conversion, Status::Partial);
    assert_eq!(stage.model, Status::Partial);
    assert_eq!(stage.original, Status::Unknown);
    assert_eq!(stage.gpui, Status::Unknown);
    assert_eq!(stage.regression, Status::Partial);
}

#[test]
fn android_resource_groups_are_not_the_entire_style_surface() {
    for (kind, owner, name, role) in [
        (
            "android-manifest",
            "AndroidManifestLayout",
            "defaultHeight",
            Role::Style,
        ),
        (
            "android-manifest",
            "AndroidManifestApplication",
            "supportsRtl",
            Role::Condition,
        ),
        (
            "android-manifest",
            "AndroidManifestApplication",
            "allowBackup",
            Role::Excluded,
        ),
        ("android-attr", "View", "backgroundTint", Role::Style),
        ("android-attr", "View", "nextFocusForward", Role::Condition),
        (
            "android-attr",
            "View",
            "forceHasOverlappingRendering",
            Role::Condition,
        ),
        ("android-attr", "Theme", "buttonStyle", Role::Style),
        (
            "android-attr",
            "DrawableStates",
            "state_selected",
            Role::Condition,
        ),
        (
            "android-attr",
            "VectorDrawablePath",
            "trimPathOffset",
            Role::Style,
        ),
        ("android-attr", "TextView", "text", Role::Excluded),
        ("android-attr", "TextView", "lineHeight", Role::Style),
        (
            "android-attr",
            "TextView",
            "importantForAccessibility",
            Role::Excluded,
        ),
        ("android-attr", "Theme", "textColorPrimary", Role::Style),
        (
            "android-attr",
            "UnknownOwner",
            "someColor",
            Role::Unclassified,
        ),
    ] {
        let mut record = row("Android", kind, &format!("R.attr.{name}"), name);
        record.attributes = json!({"declarations":[{"owner":null},{"owner":owner}]});
        for mapped in [false, true] {
            let decision = classification::classify(&record, mapped);
            assert_eq!(decision.role, role, "{name}");
        }
    }
}

#[test]
fn android_nested_classes_need_unambiguous_binary_names() {
    let mut index = Index::default();
    let path = "android.widget.TextView.setMinimumFontMetrics";
    let old = row(
        "Android",
        "method",
        path,
        "setMinimumFontMetrics(android.graphics.Paint.FontMetrics)",
    );
    let mut sdk = row("Android", "android-method", path, "sdk");
    sdk.attributes = json!({"descriptor":"(Landroid/graphics/Paint$FontMetrics;)V"});
    index.insert(&old);
    index.observe(&sdk);
    assert_eq!(index.candidates(&sdk), [old.id.as_str()]);
    let mut other = row("Android", "android-method", path, "other");
    other.attributes = json!({"descriptor":"(Landroid/graphics/Paint/FontMetrics;)V"});
    index.observe(&other);
    assert!(index.candidates(&sdk).is_empty());
    assert!(index.candidates(&other).is_empty());
    let old = row(
        "Android",
        "method",
        "android.widget.TextView.TextView",
        "TextView(android.content.Context)",
    );
    let mut sdk = row(
        "Android",
        "android-ctor",
        "android.widget.TextView.<init>",
        "ctor",
    );
    sdk.attributes = json!({"descriptor":"(Landroid/content/Context;)V"});
    index.insert(&old);
    index.observe(&sdk);
    assert_eq!(index.candidates(&sdk), [old.id.as_str()]);
}

#[test]
fn android_varargs_keep_array_rank_and_element_type() {
    let path = "android.widget.TextView.setSearchResultHighlights";
    let mut index = Index::default();
    let documented = row(
        "Android",
        "method",
        path,
        "setSearchResultHighlights(int...)",
    );
    index.insert(&documented);
    let mut released = row("Android", "android-method", path, "method");
    for (desc, expected) in [
        ("([I)V", true),
        ("(I)V", false),
        ("([[I)V", false),
        ("([F)V", false),
    ] {
        released.attributes = json!({"descriptor":desc});
        assert_eq!(!index.candidates(&released).is_empty(), expected);
    }
}

#[test]
fn android_referenced_colors_do_not_turn_selections_into_paint() {
    let mut resources = super::android::Resources::default();
    let mut color = row(
        "Android",
        "android-attr",
        "R.attr.searchResultHighlightColor",
        "attr",
    );
    color.attributes = json!({"declarations":[{"owner":"TextView"}]});
    resources.insert(&color).expect("public attribute");
    for (name, role) in [
        ("setSearchResultHighlights", Role::Condition),
        ("setFocusedSearchResultIndex", Role::Condition),
        ("setSearchResultHighlightColor", Role::Style),
    ] {
        let member = row(
            "Android",
            "android-method",
            &format!("android.widget.TextView.{name}"),
            name,
        );
        resources
            .by_member
            .insert(member.id.clone(), super::Set::from([color.id.clone()]));
        assert_eq!(resources.roles(&member).expect("related role").role, role);
    }
}
