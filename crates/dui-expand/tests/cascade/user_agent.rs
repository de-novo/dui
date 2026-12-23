//! Rules of the user agent stylesheet.

use crate::support::cases::{expand, expand_with_media};
use crate::support::model::{
    class, direct_declaration, element, element_with_props, location, model, model_components,
    nested_target,
};
use crate::support::rules::{rule, unused_width_rule};
use crate::support::values::{display_of, style_value};
use dui_core::source_model as sm;
use dui_expand::MediaEnvironment;
use serde_json::{Value, json};

#[test]
fn user_agent_rules_match_only_their_own_namespace_and_closed_dialogs_are_hidden() {
    // An empty author sheet keeps the Chromium support baseline, so the input is a web
    // document and the embedded HTML and SVG user-agent sheets participate.
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", ".unused { color: red; }".into())
        .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let no_props = || json!({});
    let svg_title = element_with_props("svg-title@0", "title", no_props(), vec![]);
    let path = element_with_props(
        "path@0",
        "path",
        json!({"d":{"kind":"literal","value":"M0 0"}}),
        vec![svg_title],
    );
    let svg_hidden = element_with_props(
        "svg-hidden@0",
        "rect",
        json!({"hidden":{"kind":"literal","value":""}}),
        vec![],
    );
    let svg_text = element_with_props("svg-text@0", "text", no_props(), vec![]);
    let svg = element_with_props("svg@0", "svg", no_props(), vec![path, svg_hidden, svg_text]);
    let html_hidden = element_with_props(
        "html-hidden@0",
        "span",
        json!({"hidden":{"kind":"literal","value":""}}),
        vec![],
    );
    let closed_child = element_with_props("closed-child@0", "p", no_props(), vec![]);
    let closed = element_with_props("closed@0", "dialog", no_props(), vec![closed_child]);
    let open = element_with_props(
        "open@0",
        "dialog",
        json!({"open":{"kind":"literal","value":""}}),
        vec![],
    );
    let html_text = element_with_props("html-text@0", "text", no_props(), vec![]);
    let root = element_with_props(
        "root@0",
        "main",
        no_props(),
        vec![svg, html_hidden, closed, open, html_text],
    );
    let mut source = model_components(
        vec![json!({"id": "root", "name": "root", "location": location(), "root": root})],
        vec![],
        vec![],
    );
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(cascade);

    let expanded = expand(&source, Some(1440.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let child = |parent: &sm::Element, index: usize| -> sm::Element {
        let sm::Node::Element(el) = &parent.children[index] else {
            panic!("child {index} of {}", parent.id);
        };
        el.clone()
    };
    let svg = child(root, 0);
    let path = child(&svg, 0);
    let svg_title = child(&path, 0);
    let svg_hidden = child(&svg, 1);
    let svg_text = child(&svg, 2);
    let html_hidden = child(root, 1);
    let closed = child(root, 2);
    let open = child(root, 3);
    let html_text = child(root, 4);
    let none = Some(sm::StyleValue::Keyword {
        value: "none".into(),
    });
    let block = Some(sm::StyleValue::Keyword {
        value: "block".into(),
    });

    // HTML Standard 15.3.1 hides the HTML `title`; it does not apply to SVG `title`.
    assert_ne!(display_of(&svg_title), none, "{svg_title:#?}");
    // `[hidden]` is an HTML-namespace rule; SVG elements ignore the attribute.
    assert_ne!(display_of(&svg_hidden), none, "{svg_hidden:#?}");
    assert_eq!(display_of(&html_hidden), none, "{html_hidden:#?}");
    // SVG 2 `text` block display applies to SVG `text` only.
    assert_eq!(display_of(&svg_text), block, "{svg_text:#?}");
    assert_ne!(display_of(&html_text), block, "{html_text:#?}");
    // HTML Standard 15.3.3: `dialog:not([open]) { display: none; }`.
    assert_eq!(display_of(&closed), none, "{closed:#?}");
    assert_eq!(display_of(&open), block, "{open:#?}");
    assert!(
        expanded
            .model
            .files
            .iter()
            .any(|file| file.path == dui_css::ua::SVG_USER_AGENT_PATH),
        "SVG user-agent declarations need their source file fact"
    );
}

#[test]
fn user_agent_popover_rules_follow_static_and_observed_open_state() {
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", ".unused { color: red; }".into())
        .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let popover_props = || json!({"popover":{"kind":"literal","value":""}});
    let closed = element_with_props("closed-popover@0", "div", popover_props(), vec![]);
    let shown = element_with_props(
        "shown-popover@0",
        "div",
        json!({
            "popover":{"kind":"literal","value":""},
            "data-dui-popover-open":{"kind":"literal","value":"true"},
        }),
        vec![],
    );
    let observed_closed = element_with_props(
        "observed-closed-popover@0",
        "div",
        json!({
            "popover":{"kind":"literal","value":""},
            "data-dui-popover-open":{"kind":"literal","value":"false"},
        }),
        vec![],
    );
    let open_dialog = element_with_props(
        "open-dialog-popover@0",
        "dialog",
        json!({
            "popover":{"kind":"literal","value":""},
            "open":{"kind":"literal","value":""},
        }),
        vec![],
    );
    let closed_dialog =
        element_with_props("closed-dialog-popover@0", "dialog", popover_props(), vec![]);
    let unknown = element_with_props(
        "unknown-popover@0",
        "div",
        json!({"popover":{"kind":"opaque","text":"popoverState"}}),
        vec![],
    );
    let observed_unknown = element_with_props(
        "observed-unknown-popover@0",
        "div",
        json!({
            "popover":{"kind":"literal","value":""},
            "data-dui-popover-open":{"kind":"literal","value":"unknown"},
        }),
        vec![],
    );
    let plain = element_with_props("plain@0", "div", json!({}), vec![]);
    let root = element_with_props(
        "root@0",
        "main",
        json!({}),
        vec![
            closed,
            shown,
            observed_closed,
            open_dialog,
            closed_dialog,
            unknown,
            observed_unknown,
            plain,
        ],
    );
    let mut source = model_components(
        vec![json!({"id": "root", "name": "root", "location": location(), "root": root})],
        vec![],
        vec![],
    );
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(cascade);

    let expanded = expand(&source, Some(1440.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let child = |index: usize| -> sm::Element {
        let sm::Node::Element(el) = &root.children[index] else {
            panic!("child {index}");
        };
        el.clone()
    };
    let none = Some(sm::StyleValue::Keyword {
        value: "none".into(),
    });
    let block = Some(sm::StyleValue::Keyword {
        value: "block".into(),
    });
    let closed = child(0);
    let shown = child(1);
    let observed_closed = child(2);
    let open_dialog = child(3);
    let closed_dialog = child(4);
    let unknown = child(5);
    let observed_unknown = child(6);
    let plain = child(7);
    assert_eq!(display_of(&closed), none, "{closed:#?}");
    assert_eq!(display_of(&shown), block, "{shown:#?}");
    assert_eq!(display_of(&observed_closed), none, "{observed_closed:#?}");
    assert_eq!(display_of(&open_dialog), block, "{open_dialog:#?}");
    assert_eq!(display_of(&closed_dialog), none, "{closed_dialog:#?}");
    assert!(
        matches!(
            display_of(&unknown),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "unknown popover attribute evidence must stay unresolved: {unknown:#?}"
    );
    assert!(
        matches!(
            display_of(&observed_unknown),
            Some(sm::StyleValue::Unresolved { .. })
        ),
        "unknown observed popover state must stay unresolved: {observed_unknown:#?}"
    );
    assert_eq!(display_of(&plain), block, "{plain:#?}");
    let value = |element: &sm::Element, property: sm::StyleProperty| {
        element
            .style
            .iter()
            .rfind(|declaration| declaration.property == property)
            .map(|declaration| declaration.value.clone())
    };
    assert!(
        matches!(
            value(&shown, sm::StyleProperty::Position),
            Some(sm::StyleValue::Keyword { value }) if value == "fixed"
        ),
        "{shown:#?}"
    );
    assert!(
        matches!(
            value(&shown, sm::StyleProperty::Width),
            Some(sm::StyleValue::Keyword { value }) if value == "fit"
        ),
        "{shown:#?}"
    );
}

#[test]
fn user_agent_dialog_rules_follow_the_observed_modal_state() {
    // Chrome 159: `<dialog open>` is absolute and outside the top layer; a dialog opened by
    // `showModal()` is fixed, limited to the viewport less 6px + 2em, and in the top layer, as
    // is an open popover.
    let sheet = dui_css::StylesheetFile::parse("styles/app.css", ".unused { color: red; }".into())
        .expect("parse stylesheet");
    let cascade = dui_css::parse_file(&sheet).model;
    let open = || json!({"kind":"literal","value":""});
    let shown = |value: &str| json!({"kind":"literal","value":value});
    let root = element_with_props(
        "root@0",
        "main",
        json!({}),
        vec![
            element_with_props("open@0", "dialog", json!({"open":open()}), vec![]),
            element_with_props(
                "modal@0",
                "dialog",
                json!({"open":open(), "data-dui-dialog-modal":shown("true")}),
                vec![],
            ),
            element_with_props(
                "popover@0",
                "div",
                json!({"popover":open(), "data-dui-popover-open":shown("true")}),
                vec![],
            ),
        ],
    );
    let mut source = model_components(
        vec![json!({"id": "root", "name": "root", "location": location(), "root": root})],
        vec![],
        vec![],
    );
    source.files.push(sm::SourceFile {
        path: "styles/app.css".into(),
        language: sm::Language::Css,
        sha256: "0".repeat(64),
        imports: vec![],
    });
    source.files.sort_by(|a, b| a.path.cmp(&b.path));
    source.built_css_cascade = Some(cascade);
    let expanded = expand(&source, Some(1440.0));
    let sm::Node::Element(root) = &expanded.model.components[0].root else {
        panic!("root");
    };
    let keyword = |index: usize, property: sm::StyleProperty| {
        let sm::Node::Element(element) = &root.children[index] else {
            panic!("child {index}");
        };
        element
            .style
            .iter()
            .rfind(|declaration| declaration.property == property)
            .and_then(|declaration| match &declaration.value {
                sm::StyleValue::Keyword { value } => Some(value.clone()),
                _ => None,
            })
    };
    use sm::StyleProperty as P;
    assert_eq!(keyword(0, P::Position).as_deref(), Some("absolute"));
    assert_ne!(keyword(0, P::TopLayer).as_deref(), Some("auto"));
    assert_eq!(keyword(1, P::Position).as_deref(), Some("fixed"));
    assert_eq!(keyword(1, P::TopLayer).as_deref(), Some("auto"));
    assert_eq!(keyword(2, P::Position).as_deref(), Some("fixed"));
    assert_eq!(keyword(2, P::TopLayer).as_deref(), Some("auto"));
    // Inside a `visibility: hidden` parent Chrome 159 shows only the modal dialog.
    assert_eq!(keyword(1, P::Visibility).as_deref(), Some("visible"));
    assert_ne!(keyword(0, P::Visibility).as_deref(), Some("visible"));
    assert_ne!(keyword(2, P::Visibility).as_deref(), Some("visible"));
    let sm::Node::Element(modal) = &root.children[1] else {
        panic!("modal");
    };
    assert!(
        modal
            .style
            .iter()
            .any(|declaration| declaration.property == P::MaxWidth
                && matches!(declaration.value, sm::StyleValue::LengthExpression { .. })),
        "{modal:#?}"
    );
}

#[test]
fn hr_and_mark_use_html_user_agent_color_instead_of_inheriting_parent_color() {
    let inline_declaration = |property: &str, value: Value, text: &str| {
        json!({
            "property": property,
            "value": value,
            "from": {"syntax": "inline", "text": text, "location": location()},
        })
    };
    let parent_color = dui_css::value::color("rgb(0 0 0 / 0.87)").expect("rgb(0 0 0 / 0.87)");
    assert!(
        matches!(&parent_color, sm::StyleValue::Color { value, .. } if value == "#000000de"),
        "fixture parent color must canonicalize to #000000de: {parent_color:?}"
    );
    let parent_color_json = serde_json::to_value(&parent_color).expect("color json");
    let author_color_rule = rule(
        "r-author-color",
        ".authored",
        json!({"compounds":[class(&["authored"])]}),
        ([0, 1, 0], None, 1, false),
        "color",
        vec![json!({"cssProperty":"color","value":{"kind":"color","value":"#123456"}})],
        json!(null),
    );
    let border_current_color_rule = rule(
        "r-border-current",
        ".current-border",
        json!({"compounds":[class(&["current-border"])]}),
        ([0, 1, 0], None, 2, false),
        "border-top-color",
        vec![
            json!({"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );

    let hr_default = element("hr-default@0", "hr", "current-border", vec![], vec![]);
    let mark_child = element("mark-child@0", "span", "", vec![], vec![]);
    let mark_default = element(
        "mark-default@0",
        "mark",
        "current-border",
        vec![mark_child],
        vec![],
    );
    let hr_authored = element("hr-authored@0", "hr", "authored", vec![], vec![]);
    let mark_authored = element("mark-authored@0", "mark", "authored", vec![], vec![]);
    let hr_inherit = element(
        "hr-inherit@0",
        "hr",
        "",
        vec![],
        vec![inline_declaration(
            "color",
            json!({"kind":"keyword","value":"inherit"}),
            "color:inherit;",
        )],
    );
    let mark_inherit = element(
        "mark-inherit@0",
        "mark",
        "",
        vec![],
        vec![inline_declaration(
            "color",
            json!({"kind":"keyword","value":"inherit"}),
            "color:inherit;",
        )],
    );
    let mut dialog_open = element("dialog-open@0", "dialog", "", vec![], vec![]);
    dialog_open["props"]["open"] = json!({"kind":"literal","value":""});
    let root = element(
        "root@0",
        "div",
        "",
        vec![
            hr_default,
            mark_default,
            hr_authored,
            mark_authored,
            hr_inherit,
            mark_inherit,
            dialog_open,
        ],
        vec![inline_declaration(
            "color",
            parent_color_json,
            "color:rgb(0 0 0 / 0.87);",
        )],
    );

    let mut source = model(
        root,
        vec![author_color_rule, border_current_color_rule],
        vec![],
    );
    source.extractor.name = "dui-lang-html".into();

    let expanded = expand_with_media(
        &source,
        Some(1440.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Light),
            ..MediaEnvironment::default()
        },
    );
    let hr = nested_target(&expanded.model, &[0]);
    let mark = nested_target(&expanded.model, &[1]);
    let mark_child = nested_target(&expanded.model, &[1, 0]);
    let hr_authored = nested_target(&expanded.model, &[2]);
    let mark_authored = nested_target(&expanded.model, &[3]);
    let hr_inherit = nested_target(&expanded.model, &[4]);
    let mark_inherit = nested_target(&expanded.model, &[5]);
    let dialog_light = nested_target(&expanded.model, &[6]);

    assert!(
        matches!(
            style_value(&hr, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#808080"
        ),
        "hr must resolve to HTML UA color gray (#808080), never parent #000000de: {hr:#?}"
    );
    assert!(
        matches!(
            style_value(&hr, sm::StyleProperty::BorderTopColor),
            Some(sm::StyleValue::Color { value, .. }) if value == "#eeeeee"
        ),
        "Chrome shades an inset line in currentcolor from a light gray: {hr:#?}"
    );
    assert!(
        matches!(
            style_value(&mark, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000"
        ),
        "mark must resolve to HTML UA color black (#000000), never parent #000000de: {mark:#?}"
    );
    assert!(
        matches!(
            style_value(&mark, sm::StyleProperty::Background),
            Some(sm::StyleValue::Color { value, .. }) if value == "#ffff00"
        ),
        "mark must resolve to HTML UA background yellow (#ffff00): {mark:#?}"
    );
    assert!(
        matches!(
            style_value(&mark, sm::StyleProperty::BorderTopColor),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000"
        ),
        "mark currentcolor must resolve against UA black (#000000): {mark:#?}"
    );
    assert!(
        matches!(
            style_value(&mark_child, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000"
        ),
        "mark descendants must inherit mark's UA color (#000000), never outer #000000de: {mark_child:#?}"
    );
    assert!(
        matches!(
            style_value(&hr_authored, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#123456"
        ),
        "explicit author color rule on hr must beat the UA rule: {hr_authored:#?}"
    );
    assert!(
        matches!(
            style_value(&mark_authored, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#123456"
        ),
        "explicit author color rule on mark must beat the UA rule: {mark_authored:#?}"
    );
    assert!(
        matches!(
            style_value(&hr_inherit, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000de"
        ),
        "explicit author color: inherit on hr must inherit parent #000000de: {hr_inherit:#?}"
    );
    assert!(
        matches!(
            style_value(&mark_inherit, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000de"
        ),
        "explicit author color: inherit on mark must inherit parent #000000de: {mark_inherit:#?}"
    );
    assert!(
        matches!(
            style_value(&dialog_light, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#000000"
        ),
        "dialog must resolve to CanvasText (#000000 in light), never parent #000000de: {dialog_light:#?}"
    );

    let expanded_dark = expand_with_media(
        &source,
        Some(1440.0),
        false,
        MediaEnvironment {
            prefers_color_scheme: Some(sm::ColorScheme::Dark),
            ..MediaEnvironment::default()
        },
    );
    let dialog_dark = nested_target(&expanded_dark.model, &[6]);
    assert!(
        matches!(
            style_value(&dialog_dark, sm::StyleProperty::Color),
            Some(sm::StyleValue::Color { value, .. }) if value == "#ffffff"
        ),
        "dialog must resolve to CanvasText (#ffffff in dark): {dialog_dark:#?}"
    );
}

#[test]
fn ua_inherited_uncertainty_blocks_false_color_inheritance_without_ua_sheet() {
    let border_current_color_rule = rule(
        "r-border-current",
        ".current-border",
        json!({"compounds":[class(&["current-border"])]}),
        ([0, 1, 0], None, 1, false),
        "border-top-color",
        vec![
            json!({"cssProperty":"border-top-color","value":{"kind":"keyword","value":"currentcolor"}}),
        ],
        json!(null),
    );
    let hr = element("hr@0", "hr", "current-border", vec![], vec![]);
    let mark_child = element("mark-child@0", "span", "", vec![], vec![]);
    let mark = element("mark@0", "mark", "current-border", vec![mark_child], vec![]);
    let dialog = element("dialog@0", "dialog", "", vec![], vec![]);
    let root = element(
        "root@0",
        "div",
        "",
        vec![hr, mark, dialog],
        vec![direct_declaration(
            "color",
            json!({"kind":"color","value":"#000000de"}),
            "color:rgb(0 0 0 / 0.87);",
        )],
    );

    // Non-web test extractor skips merging html-user-agent.v1.css; uncertainty must still
    // prevent hr, mark, mark descendants, and dialog from inheriting the parent color.
    let expanded = expand(
        &model(root, vec![border_current_color_rule], vec![]),
        Some(1440.0),
    );
    let hr = nested_target(&expanded.model, &[0]);
    let mark = nested_target(&expanded.model, &[1]);
    let mark_child = nested_target(&expanded.model, &[1, 0]);
    let dialog = nested_target(&expanded.model, &[2]);

    for (label, target) in [
        ("hr", &hr),
        ("mark", &mark),
        ("mark child", &mark_child),
        ("dialog", &dialog),
    ] {
        assert!(
            style_value(target, sm::StyleProperty::Color).is_none(),
            "{label} must never inherit parent #000000de without a proven color: {target:#?}"
        );
    }
    for (label, target) in [("hr", &hr), ("mark", &mark)] {
        assert!(
            matches!(
                style_value(target, sm::StyleProperty::BorderTopColor),
                Some(sm::StyleValue::Unresolved { .. })
            ),
            "{label} currentcolor must stay unresolved without a proven color: {target:#?}"
        );
    }
}

#[test]
fn html_rendering_ua_inherited_resets_stop_parent_bleed_through() {
    let table_cell = element("td@0", "td", "", vec![], vec![]);
    let table_row = element("tr@0", "tr", "", vec![table_cell], vec![]);
    let table = element("table@0", "table", "", vec![table_row], vec![]);
    let button = element("button@0", "button", "", vec![], vec![]);
    let mut submit = element("submit@0", "input", "", vec![], vec![]);
    submit["props"]["type"] = json!({"kind":"literal","value":"submit"});
    let listing = element("listing@0", "listing", "", vec![], vec![]);
    let wbr = element("wbr@0", "wbr", "", vec![], vec![]);
    let nobr = element("nobr@0", "nobr", "", vec![wbr], vec![]);
    let marquee = element("marquee@0", "marquee", "", vec![], vec![]);
    let summary = element("summary@0", "summary", "", vec![], vec![]);
    let details = element("details@0", "details", "", vec![summary], vec![]);
    let root = element(
        "root@0",
        "div",
        "",
        vec![table, button, submit, listing, nobr, marquee, details],
        vec![
            direct_declaration(
                "textIndent",
                json!({"kind":"length","value":24,"unit":"px"}),
                "text-indent:24px;",
            ),
            direct_declaration(
                "fontFamily",
                json!({"kind":"keyword","value":"Georgia"}),
                "font-family:Georgia;",
            ),
            direct_declaration(
                "whiteSpace",
                json!({"kind":"keyword","value":"pre-line"}),
                "white-space:pre-line;",
            ),
            direct_declaration(
                "textAlign",
                json!({"kind":"keyword","value":"right"}),
                "text-align:right;",
            ),
            direct_declaration(
                "listStyleType",
                json!({"kind":"keyword","value":"square"}),
                "list-style-type:square;",
            ),
            direct_declaration(
                "listStylePosition",
                json!({"kind":"keyword","value":"inside"}),
                "list-style-position:inside;",
            ),
        ],
    );

    let mut source = model(root, vec![unused_width_rule()], vec![]);
    source.extractor.name = "dui-lang-html".into();
    let expanded = expand(&source, Some(1440.0));

    let table = nested_target(&expanded.model, &[0]);
    let td = nested_target(&expanded.model, &[0, 0, 0]);
    let button = nested_target(&expanded.model, &[1]);
    let submit = nested_target(&expanded.model, &[2]);
    let listing = nested_target(&expanded.model, &[3]);
    let nobr = nested_target(&expanded.model, &[4]);
    let wbr = nested_target(&expanded.model, &[4, 0]);
    let marquee = nested_target(&expanded.model, &[5]);
    let summary = nested_target(&expanded.model, &[6, 0]);

    for (label, target) in [
        ("table", &table),
        ("td inside table", &td),
        ("button", &button),
        ("input[type=submit]", &submit),
    ] {
        assert!(
            matches!(
                style_value(target, sm::StyleProperty::TextIndent),
                Some(sm::StyleValue::Length { value, unit: sm::LengthUnit::Px }) if *value == 0.0
            ),
            "{label} must reset text-indent to 0px instead of inheriting 24px: {target:#?}"
        );
    }
    assert!(
        matches!(
            style_value(&submit, sm::StyleProperty::TextAlign),
            Some(sm::StyleValue::Keyword { value }) if value == "center"
        ),
        "input[type=submit] must default to text-align: center: {submit:#?}"
    );
    assert!(
        matches!(
            style_value(&listing, sm::StyleProperty::FontFamily),
            Some(sm::StyleValue::Keyword { value }) if value == "monospace"
        ),
        "listing must default to font-family: monospace: {listing:#?}"
    );
    assert!(
        matches!(
            style_value(&listing, sm::StyleProperty::WhiteSpace),
            Some(sm::StyleValue::Keyword { value }) if value == "pre"
        ),
        "listing must default to white-space: pre: {listing:#?}"
    );
    assert!(
        matches!(
            style_value(&nobr, sm::StyleProperty::WhiteSpace),
            Some(sm::StyleValue::Keyword { value }) if value == "nowrap"
        ),
        "nobr must default to white-space: nowrap: {nobr:#?}"
    );
    assert!(
        matches!(
            style_value(&wbr, sm::StyleProperty::WhiteSpace),
            Some(sm::StyleValue::Keyword { value }) if value == "normal"
        ),
        "nobr wbr must reset to white-space: normal: {wbr:#?}"
    );
    assert!(
        matches!(
            style_value(&marquee, sm::StyleProperty::TextAlign),
            Some(sm::StyleValue::Keyword { value }) if value == "start"
        ),
        "marquee must reset text-align to start: {marquee:#?}"
    );
    assert!(
        matches!(
            style_value(&summary, sm::StyleProperty::ListStyleType),
            Some(sm::StyleValue::Keyword { value }) if value == "disclosure-closed"
        ),
        "summary must not falsely inherit parent list-style-type square: {summary:#?}"
    );
    assert!(
        matches!(
            style_value(&summary, sm::StyleProperty::ListStylePosition),
            Some(sm::StyleValue::Keyword { value }) if value == "inside"
        ),
        "the marker of a summary stands inside: {summary:#?}"
    );
}
