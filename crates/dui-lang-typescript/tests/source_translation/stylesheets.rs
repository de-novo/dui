//! Stylesheets of the source and of a build.

use super::conditions::component_named;
use super::project;
use dui_core::source_model as m;
use dui_lang_typescript::{extract, extract_in_context, extract_with_css};
use std::fs;
use std::path::Path;

#[test]
fn source_stylesheets_and_static_bindings_are_preserved() {
    let dir = project();
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .diagnostics
            .iter()
            .all(|d| d.code != "unsupported-stylesheet")
    );
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("App root must remain an element")
    };
    assert!(
        root.style.iter().any(|declaration| {
            declaration.property == m::StyleProperty::PaddingTop
                && declaration.value
                    == m::StyleValue::Length {
                        value: 16.,
                        unit: m::LengthUnit::Px,
                    }
                && declaration
                    .when
                    .as_ref()
                    .and_then(|when| when.min_width.as_ref())
                    .is_some()
        }),
        "media-rule declarations must remain viewport-conditional: {:#?}",
        root.style
    );

    let list = root
        .children
        .iter()
        .find_map(|node| match node {
            m::Node::List(list) => Some(list),
            _ => None,
        })
        .expect("static list");
    assert_eq!(
        list.source,
        m::Expr::Literal {
            value: serde_json::json!(["A", "B"])
        }
    );
    assert!(matches!(list.key, Some(m::Expr::Item { .. })));

    let instance = root
        .children
        .iter()
        .find_map(|node| match node {
            m::Node::Instance(instance) if instance.component.ends_with("#Label") => Some(instance),
            _ => None,
        })
        .expect("Label instance");
    assert_eq!(
        instance.props.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Override")
        }),
        "ordered explicit props must override proven spread values"
    );

    let label = model
        .components
        .iter()
        .find(|component| component.name == "Label")
        .expect("Label");
    assert_eq!(
        label.slots[0].initial,
        Some(m::Expr::Literal {
            value: serde_json::json!("Default")
        })
    );
    let frame = model
        .components
        .iter()
        .find(|component| component.name == "Frame")
        .expect("Frame");
    assert_eq!(frame.slots[0].ty, m::TypeRef::Node);
}

#[test]
fn scoped_custom_properties_resolve_through_the_cascade() {
    let dir = project();
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    fn find_tag<'a>(node: &'a m::Node, tag: &str) -> Option<&'a m::Element> {
        match node {
            m::Node::Element(element) if element.tag == tag => Some(element),
            m::Node::Element(element) => element
                .children
                .iter()
                .find_map(|child| find_tag(child, tag)),
            m::Node::Branch(branch) => branch
                .arms
                .iter()
                .flat_map(|arm| arm.children.iter())
                .find_map(|child| find_tag(child, tag)),
            _ => None,
        }
    }
    let em = find_tag(&app.root, "em").expect("em");
    assert!(
        em.style.iter().any(|declaration| {
            declaration.property == m::StyleProperty::Color
                && declaration.value
                    == m::StyleValue::Color {
                        value: "#16745c".into(),
                        css: None,
                    }
        }),
        "inner scoped variable must override the inherited value: {:#?}",
        em.style
    );
}

#[test]
fn unmodeled_variant_factories_do_not_guess_prop_defaults_or_styles() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("style.css"),
        r#".base { display: inline-flex; padding: 4px; }
.variant-default { background-color: #000000; color: #ffffff; }
.variant-outline { background-color: #ffffff; color: #000000; border-width: 1px; }
.size-default { height: 36px; }
"#,
    )
    .expect("stylesheet");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import "./style.css";
const buttonVariants = cva("base", {
  variants: {
    variant: { default: "variant-default", outline: "variant-outline" },
    size: { default: "size-default" },
  },
  defaultVariants: { variant: "default", size: "default" },
});
function Button({ variant, size, className, ...props }: any) {
  return <button {...props} className={cn(buttonVariants({ variant, size, className }))} />;
}
export default function App() {
  return <><Button variant="outline">Go Back</Button><Button>Back Home</Button></>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let button = model
        .components
        .iter()
        .find(|component| component.name == "Button")
        .expect("Button");
    for name in ["variant", "size"] {
        let slot = button
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .expect("variant slot");
        assert_eq!(
            slot.initial, None,
            "unmodeled variant factories must not invent prop defaults"
        );
    }
    let m::Node::Element(root) = &button.root else {
        panic!("Button root must remain an intrinsic button")
    };
    assert!(
        root.style.iter().all(|declaration| declaration
            .when
            .as_ref()
            .and_then(|w| w.expr.as_ref())
            .is_none()),
        "unmodeled variant factories must not invent conditional styles: {:#?}",
        root.style
    );
}

#[test]
fn theme_states_and_logical_viewport_lengths_are_source_proven() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#":root{--surface:#ffffff;--ink:#111111}
.dark{--surface:#020618;--ink:#f8fafc;--input:oklch(100% 0 0/.15)}
:root[data-theme=dark]{--muted:#90a1b9}
body{min-height:100svh;background-color:var(--surface);color:var(--ink)}
.h-svh{height:100svh}.h-full{height:100%}
.dark\:bg-input:is(.dark *){background-color:color-mix(in oklab,var(--input) 30%,transparent)}
.dark\:hover\:bg-input:is(.dark *):hover{background-color:#999999}
.themed{color:var(--muted)}
@media (prefers-color-scheme: dark){.themed{border-color:#445566}}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <div className="h-svh dark:bg-input themed"><div className="h-full">Hello</div></div>; }
"#,
    )
    .expect("entry");
    let model = extract_in_context(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/assets/index.css")),
        Some(1440),
        None,
    )
    .expect("extract");
    let document = model.document_style.expect("document style");
    let body = document.body.expect("body");
    let dark_background = body
        .style
        .iter()
        .find(|declaration| {
            declaration.property == m::StyleProperty::Background
                && declaration.when.as_ref().and_then(|when| when.color_scheme)
                    == Some(m::ColorScheme::Dark)
        })
        .expect("dark document background");
    let effective_document = match &dark_background.value {
        m::StyleValue::Unresolved {
            refinement: Some(refinement),
            ..
        } => refinement.as_ref(),
        value => value,
    };
    assert_eq!(
        effective_document,
        &m::StyleValue::Color {
            value: "#020618".into(),
            css: None,
        },
        "scheme-scoped root variables must resolve the selectable dark document state"
    );
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("App root must be an element")
    };
    let declarations = |property| {
        root.style
            .iter()
            .filter(move |declaration| declaration.property == property)
            .collect::<Vec<_>>()
    };
    let height = declarations(m::StyleProperty::Height)
        .into_iter()
        .next()
        .expect("height");
    let m::StyleValue::Unresolved {
        refinement: Some(refinement),
        ..
    } = &height.value
    else {
        panic!(
            "100svh must remain unresolved with a typed refinement: {:#?}",
            height
        )
    };
    assert_eq!(
        refinement.as_ref(),
        &m::StyleValue::Length {
            value: 100.,
            unit: m::LengthUnit::Svh,
        }
    );
    for (property, expected) in [
        (m::StyleProperty::Background, "#ffffff0b"),
        (m::StyleProperty::Color, "#90a1b9"),
        (m::StyleProperty::BorderColor, "#445566"),
    ] {
        assert!(
            declarations(property).iter().any(|declaration| {
                declaration.when.as_ref().and_then(|when| when.color_scheme)
                    == Some(m::ColorScheme::Dark)
                    && matches!(
                        &declaration.value,
                        m::StyleValue::Color { value, .. } if value == expected
                    )
            }),
            "missing selectable dark {property:?} state {expected}: {:#?}",
            declarations(property)
        );
    }
}

#[test]
fn built_css_wide_inherit_is_preserved_for_form_controls() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#"button,input{font:inherit;font-feature-settings:inherit;font-variation-settings:inherit;letter-spacing:inherit;color:inherit;background-color:#0000}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <main><button>Go Back</button></main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    fn find_button(node: &m::Node) -> Option<&m::Element> {
        match node {
            m::Node::Element(element) if element.tag == "button" => Some(element),
            m::Node::Element(element) => element.children.iter().find_map(find_button),
            _ => None,
        }
    }
    let button = find_button(&app.root).expect("button");
    for property in [
        m::StyleProperty::FontFamily,
        m::StyleProperty::FontSize,
        m::StyleProperty::LineHeight,
        m::StyleProperty::FontWeight,
        m::StyleProperty::LetterSpacing,
        m::StyleProperty::Color,
    ] {
        assert!(
            button.style.iter().any(|declaration| {
                declaration.property == property
                    && declaration.value
                        == m::StyleValue::Keyword {
                            value: "inherit".into(),
                        }
            }),
            "missing inherited {property:?}: {:#?}",
            button.style
        );
    }
}

#[test]
fn bare_package_stylesheet_uses_exports_and_marks_build_time_css_unresolved() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let package = root.join("node_modules/palette");
    fs::create_dir_all(&package).expect("package");
    fs::write(
        package.join("package.json"),
        r#"{"exports":{".":{"style":"./source.css","import":"./unused.js"}}}"#,
    )
    .expect("manifest");
    fs::write(
        package.join("source.css"),
        ".surface { background-color: #112233; }",
    )
    .expect("plain package css");
    fs::write(
        root.join("base.css"),
        "@import \"palette\"; .elsewhere { background-color: #0000ff; }",
    )
    .expect("import");
    fs::write(
        root.join("App.tsx"),
        r#"import "./base.css"; export default function App() {
      return <main className="surface">Sample</main>;
    }"#,
    )
    .expect("component");
    let model = extract(root, Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .files
            .iter()
            .any(|f| f.path == "node_modules/palette/source.css")
    );
    let component = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("component");
    let m::Node::Element(el) = &component.root else {
        panic!("root element")
    };
    assert!(
        el.style
            .iter()
            .any(|entry| entry.property == m::StyleProperty::Background
                && entry.value
                    == m::StyleValue::Color {
                        value: "#112233".into(),
                        css: None,
                    })
    );

    // Build-time-only syntax in an imported package stylesheet is not applied CSS.
    fs::write(
        package.join("source.css"),
        "@theme { --color-foam: #bed8; }",
    )
    .expect("build-time package css");
    let unbuilt = extract(root, Path::new("App.tsx")).expect("extract build-time css");
    assert!(
        unbuilt
            .files
            .iter()
            .any(|f| f.path == "node_modules/palette/source.css")
    );
    let unbuilt_app = unbuilt
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("component");
    let m::Node::Element(unbuilt_el) = &unbuilt_app.root else {
        panic!("root element")
    };
    assert!(
        unbuilt_el
            .unresolved_style
            .iter()
            .any(|s| s.text == "surface" && s.reason == "stylesheet needs a build"),
        "expected unresolved class with build reason: {:?}",
        unbuilt_el.unresolved_style
    );

    fs::write(
        package.join("package.json"),
        r#"{"exports":{".":"./other.js"},"style":"source.css"}"#,
    )
    .expect("manifest");
    let next = extract(root, Path::new("App.tsx")).expect("extract without public CSS");
    assert!(!next.files.iter().any(|f| f.path.ends_with("/source.css")));
}

#[test]
fn built_css_recovers_standard_css_constructs_and_applies_following_rules() {
    let cases = [
        (
            "named container query",
            "@container status (width>=88px){.note{display:block}}.icon{color:#112233}.card{color:#123456;padding:12px}",
        ),
        (
            "unquoted url declarations",
            "@font-face{font-family:Sans;src:url(../media/font-abc123.woff2)format(\"woff2\");font-display:swap}.icon{background-image:url(../media/icon-a.svg);color:#112233}.card{color:#123456;padding:12px}",
        ),
        (
            "attribute case-sensitivity flags",
            ".prose :where(ol[type=A s]):not(:where([class~=not-prose] *)){list-style-type:upper-alpha}ol[type=\"a\" i]{color:#445566}.icon{color:#112233}.card{color:#123456;padding:12px}",
        ),
        (
            "escaped space in :not attribute selector",
            ".box[data-dir=vertical]:not([class^=h-]):not([class*=\\ h-]){align-self:stretch}.icon{color:#112233}.card{color:#123456;padding:12px}",
        ),
        (
            "all four constructs combined",
            "@font-face{font-family:Sans;src:url(../media/font-abc123.woff2)format(\"woff2\");font-display:swap}@container status (width>=88px){.note{display:block}}.prose :where(ol[type=A s]):not(:where([class~=not-prose] *)){list-style-type:upper-alpha}.box[data-dir=vertical]:not([class^=h-]):not([class*=\\ h-]){align-self:stretch}.icon{background-image:url(../media/icon-a.svg);color:#112233}.card{color:#123456;padding:12px}",
        ),
    ];
    for (name, css) in cases {
        let dir = tempfile::tempdir().expect("temp project");
        fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
        fs::write(dir.path().join("dist/assets/bundle.css"), css).expect("built css");
        fs::write(
            dir.path().join("App.tsx"),
            "export default function App() { return <section className=\"card\"><span className=\"icon\">Hi</span></section>; }\n",
        )
        .expect("entry");
        let model = extract_with_css(
            dir.path(),
            Path::new("App.tsx"),
            Some(Path::new("dist/assets/bundle.css")),
        )
        .unwrap_or_else(|err| panic!("{name}: expected recovery, got: {err}"));
        m::validate(&model).expect(name);
        assert!(
            model
                .diagnostics
                .iter()
                .all(|d| d.code != "unsupported-stylesheet"),
            "{name}: unexpected unsupported-stylesheet diagnostic: {:#?}",
            model.diagnostics
        );
        let app = component_named(&model, "App");
        let m::Node::Element(card) = &app.root else {
            panic!("{name}: App root must remain an element");
        };
        assert!(
            card.style.iter().any(|d| {
                d.property == m::StyleProperty::Color
                    && d.value
                        == m::StyleValue::Color {
                            value: "#123456".into(),
                            css: None,
                        }
            }),
            "{name}: missing .card color: {:#?}",
            card.style
        );
        assert!(
            card.style.iter().any(|d| {
                d.property == m::StyleProperty::PaddingTop
                    && d.value
                        == m::StyleValue::Length {
                            value: 12.,
                            unit: m::LengthUnit::Px,
                        }
            }),
            "{name}: missing .card padding: {:#?}",
            card.style
        );
        let m::Node::Element(icon) = &card.children[0] else {
            panic!("{name}: expected .icon child element");
        };
        assert!(
            icon.style.iter().any(|d| {
                d.property == m::StyleProperty::Color
                    && d.value
                        == m::StyleValue::Color {
                            value: "#112233".into(),
                            css: None,
                        }
            }),
            "{name}: missing .icon color: {:#?}",
            icon.style
        );
    }
}

#[test]
fn built_css_skips_remote_imports_and_records_a_diagnostic() {
    for (import, url, column) in [
        (
            r#"@import "https://localhost/font.css";"#,
            "https://localhost/font.css",
            10,
        ),
        (
            r#"@import url(http://localhost/font.css);"#,
            "http://localhost/font.css",
            13,
        ),
    ] {
        let dir = tempfile::tempdir().expect("temp project");
        fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
        fs::write(
            dir.path().join("App.tsx"),
            "export default function App() { return <section className=\"card\">Hi</section>; }\n",
        )
        .expect("entry");
        fs::write(
            dir.path().join("dist/assets/bundle.css"),
            format!("{import}\n.card{{color:#123456}}"),
        )
        .expect("built css");
        let model = extract_with_css(
            dir.path(),
            Path::new("App.tsx"),
            Some(Path::new("dist/assets/bundle.css")),
        )
        .expect("remote import must not abort extraction");
        m::validate(&model).expect("valid model");
        let found: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "remote-stylesheet-import")
            .collect();
        assert_eq!(found.len(), 1, "{:#?}", model.diagnostics);
        assert_eq!(found[0].message, url);
        let location = found[0].location.as_ref().expect("import location");
        assert_eq!(location.file, "dist/assets/bundle.css");
        assert_eq!(location.line, 1);
        assert_eq!(location.column, column);
        let app = component_named(&model, "App");
        let m::Node::Element(card) = &app.root else {
            panic!("App root must remain an element");
        };
        assert!(
            card.style.iter().any(|declaration| {
                declaration.property == m::StyleProperty::Color
                    && declaration.value
                        == (m::StyleValue::Color {
                            value: "#123456".into(),
                            css: None,
                        })
            }),
            "rules after the remote import must still apply: {:#?}",
            card.style
        );
    }
}

#[test]
fn built_css_unbundled_local_imports_and_malformed_constructs_degrade_without_aborting() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("App.tsx"),
        "export default function App() { return <section className=\"card\">Hi</section>; }\n",
    )
    .expect("entry");
    let css_path = dir.path().join("dist/assets/bundle.css");

    fs::write(
        &css_path,
        "@import \"./missing.css\";\n@container status (width>=88px){.note{display:block}}.card{color:#123456}",
    )
    .expect("unbundled local css");
    let model = extract_with_css(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/assets/bundle.css")),
    )
    .expect("unbundled local @import must degrade without aborting");
    m::validate(&model).expect("valid model");
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "unbundled-stylesheet-import"),
        "expected unbundled-stylesheet-import diagnostic: {:?}",
        model.diagnostics
    );
    let unreadable = &model
        .document_style
        .as_ref()
        .expect("document_style")
        .style_evidence[0]
        .unreadable_stylesheets;
    assert!(
        unreadable
            .iter()
            .any(|s| s.href == "dist/assets/bundle.css"),
        "expected incomplete style evidence for bundle.css: {unreadable:?}"
    );

    fs::write(
        &css_path,
        "@container status (width>=88px){.note{display:block}}.card{color:#123456}",
    )
    .expect("bundled css");
    let model = extract_with_css(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/assets/bundle.css")),
    )
    .expect("removing the leading local @import should recover");
    m::validate(&model).expect("valid model");
    assert!(
        model.document_style.as_ref().is_none_or(|doc| doc
            .style_evidence
            .iter()
            .all(|e| e.unreadable_stylesheets.is_empty())),
        "clean CSS must not carry unreadable stylesheets"
    );

    for bad_css in [
        ".card{color:#123456",
        ".card{color:}",
        "@container status (width>=88px){.note{color:}}",
        "@container none (width>=88px){.note{display:block}}",
        "@container 123 (width>=88px){.note{display:block}}",
        ".icon{background-image:url(../media/icon-a.svg}",
        "@font-face{src:url(../media/font.woff2)format(\"woff2\"}",
        "ol[type=A bogus]{color:#112233}",
        ".a]){color:#112233}",
        ".a:not([class*=\\ h-){height:10px}",
    ] {
        fs::write(&css_path, bad_css).expect("bad css");
        let model = extract_with_css(
            dir.path(),
            Path::new("App.tsx"),
            Some(Path::new("dist/assets/bundle.css")),
        )
        .unwrap_or_else(|err| panic!("malformed CSS must not abort map ({bad_css}): {err}"));
        m::validate(&model).expect("valid model");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|d| d.code == "unparseable-built-css"),
            "expected unparseable-built-css diagnostic for: {bad_css}"
        );
        let unreadable = &model
            .document_style
            .as_ref()
            .expect("document_style")
            .style_evidence[0]
            .unreadable_stylesheets;
        assert!(
            unreadable
                .iter()
                .any(|s| s.href == "dist/assets/bundle.css"),
            "expected incomplete style evidence for {bad_css}: {unreadable:?}"
        );
    }
}

#[test]
fn unparseable_rule_in_built_css_maps_with_affected_rule_unknown_and_siblings_intact() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() {
  return (
    <main>
      <div className="good">OK</div>
      <div className="bad">Broken</div>
    </main>
  );
}
"#,
    )
    .expect("entry");
    fs::write(
        dir.path().join("dist/assets/bundle.css"),
        ".good{color:#123456}.bad{color:}",
    )
    .expect("css");
    let model = extract_with_css(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/assets/bundle.css")),
    )
    .expect("map must succeed with unparseable rule");
    m::validate(&model).expect("valid model");
    let screen = model.screens.first().expect("screen");
    let expanded = dui_expand::expand_model(
        &model,
        &dui_expand::ExpandOptions {
            component: screen.component.clone(),
            values: dui_expand::input_values(
                &serde_json::json!({"states":{"default":{"slots":{}}}}),
                None,
            )
            .expect("inputs"),
            viewport: Some(dui_expand::Viewport {
                width: 800.0,
                height: Some(600.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: dui_expand::MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand screen");
    let app = expanded
        .model
        .components
        .iter()
        .find(|c| c.id == screen.component)
        .expect("component");
    let m::Node::Element(main) = &app.root else {
        panic!("expected main element");
    };
    let good = main
        .children
        .iter()
        .find_map(|c| match c {
            m::Node::Element(el)
                if el
                    .class_evidence
                    .as_ref()
                    .is_some_and(|e| e.classes.iter().any(|c| c.name == "good")) =>
            {
                Some(el)
            }
            _ => None,
        })
        .expect("good div");
    assert!(
        good.style.iter().any(|d| {
            d.property == m::StyleProperty::Color
                && d.value
                    == m::StyleValue::Color {
                        value: "#123456".into(),
                        css: None,
                    }
        }),
        "sibling valid rule must still resolve: {:#?}",
        good.style
    );
    let bad = main
        .children
        .iter()
        .find_map(|c| match c {
            m::Node::Element(el)
                if el
                    .class_evidence
                    .as_ref()
                    .is_some_and(|e| e.classes.iter().any(|c| c.name == "bad")) =>
            {
                Some(el)
            }
            _ => None,
        })
        .expect("bad div");
    assert!(
        bad.style
            .iter()
            .filter(|d| d.property == m::StyleProperty::Color)
            .all(|d| matches!(d.value, m::StyleValue::Unresolved { .. })),
        "unparseable rule must stay unknown/unresolved: {:#?}",
        bad.style
    );
    let evidence = &expanded
        .model
        .document_style
        .as_ref()
        .expect("document_style")
        .style_evidence;
    assert!(
        evidence.iter().any(|e| {
            e.screen == screen.id
                && e.unreadable_stylesheets
                    .iter()
                    .any(|s| s.href == "dist/assets/bundle.css")
        }),
        "screen must carry #836 incomplete style evidence marker: {evidence:#?}"
    );
}

#[test]
fn class_before_a_closed_rest_spread_keeps_ordered_class_evidence() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"function Button({ className = "", ...props }: any) {
  return <button className={"base " + className} {...props}>OK</button>;
}
export default function App() {
  return <Button className="caller" data-x="1" />;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let component = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App")
        .id
        .clone();
    let expanded = dui_expand::expand_model(
        &model,
        &dui_expand::ExpandOptions {
            component,
            values: dui_expand::input_values(
                &serde_json::json!({"states":{"default":{"slots":{}}}}),
                None,
            )
            .expect("inputs"),
            viewport: Some(dui_expand::Viewport {
                width: 800.0,
                height: Some(600.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: dui_expand::MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    fn find_button(node: &m::Node) -> Option<&m::Element> {
        match node {
            m::Node::Element(element) if element.tag == "button" => Some(element),
            m::Node::Element(element) => element.children.iter().find_map(find_button),
            m::Node::Fragment(fragment) => fragment.children.iter().find_map(find_button),
            _ => None,
        }
    }
    let root = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == expanded.report.component)
        .expect("expanded component")
        .root;
    let button = find_button(root).expect("button");
    let evidence = button.class_evidence.as_ref().expect("class evidence");
    for class in ["base", "caller"] {
        assert!(
            evidence.classes.iter().any(|fact| {
                fact.name == class && fact.presence == m::ElementClassPresence::Present
            }),
            "missing present class {class}: {evidence:#?}"
        );
    }
}
