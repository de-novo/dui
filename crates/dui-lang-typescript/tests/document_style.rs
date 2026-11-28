//! Document colors authored with `@apply` and `@theme` across local stylesheets.
use dui_core::source_model::{self as m, StyleProperty as P, StyleValue as V};
use dui_lang_typescript::{ParseCache, extract, extract_incremental};
use std::fs;
use std::path::Path;

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("parent")).expect("mkdir");
    fs::write(file, text).expect(path);
}

fn screen(css_import: &str, body: &str) -> String {
    format!("import \"{css_import}\";\nexport default function Screen() {{\n  return {body};\n}}\n")
}

fn paper_theme(extra: &str) -> String {
    format!(
        "@import \"./tokens.css\";\n{extra}@theme inline {{\n  --color-paper: var(--surface);\n  --color-ink: var(--ink);\n}}\nbody {{ @apply bg-paper text-ink; }}\n"
    )
}

const TOKENS: &str = ":root {\n  --surface: #243044;\n  --ink: #f7f4ee;\n}\n";

fn project(root: &Path, app_css: &str, tokens: &str) {
    write(root, "src/tokens.css", tokens);
    write(root, "src/app.css", app_css);
    write(
        root,
        "src/App.tsx",
        &screen("./app.css", "<main><div className=\"indicator\" /></main>"),
    );
}

fn extract_body(root: &Path) -> m::DocumentElementStyle {
    let model = extract(root, Path::new("src/App.tsx")).expect("extract");
    model
        .document_style
        .and_then(|document| document.body)
        .expect("document body style")
}

fn color_value(style: &m::DocumentElementStyle, property: P) -> &V {
    &style
        .style
        .iter()
        .find(|declaration| declaration.property == property && declaration.when.is_none())
        .unwrap_or_else(|| panic!("missing {property:?}: {:#?}", style.style))
        .value
}

fn expect_color(style: &m::DocumentElementStyle, property: P, hex: &str) {
    assert_eq!(
        color_value(style, property),
        &V::Color { value: hex.into() },
        "{property:?} {:#?}",
        style.style
    );
}

fn luminance(hex: &str) -> f64 {
    let channel = |index: usize| {
        let raw = u8::from_str_radix(&hex[1 + index * 2..3 + index * 2], 16).unwrap() as f64 / 255.;
        if raw <= 0.04045 {
            raw / 12.92
        } else {
            ((raw + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(0) + 0.7152 * channel(1) + 0.0722 * channel(2)
}

fn contrast(left: &str, right: &str) -> f64 {
    let (hi, lo) = if luminance(left) > luminance(right) {
        (luminance(left), luminance(right))
    } else {
        (luminance(right), luminance(left))
    };
    (hi + 0.05) / (lo + 0.05)
}

#[test]
fn imported_theme_utilities_resolve_document_contrast() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        &format!(
            "{}\n.indicator {{ background-color: #ffffff66; width: 120px; height: 8px; }}\n",
            paper_theme("")
        ),
        TOKENS,
    );
    let model = extract(dir.path(), Path::new("src/App.tsx")).expect("extract");
    let body = model
        .document_style
        .as_ref()
        .and_then(|document| document.body.as_ref())
        .expect("body");
    expect_color(body, P::Background, "#243044");
    expect_color(body, P::Color, "#f7f4ee");
    // The authored pair is the opposite of a missing document style, which leaves the default
    // white page under a translucent white indicator.
    assert!(
        contrast("#243044", "#f7f4ee") >= 4.5,
        "paper and ink must stay distinguishable"
    );
    assert!(contrast("#ffffff", "#ffffff") < 1.1);
    let screen = model
        .components
        .iter()
        .find(|component| component.name == "Screen")
        .expect("screen");
    let m::Node::Element(main) = &screen.root else {
        panic!("main");
    };
    let m::Node::Element(indicator) = &main.children[0] else {
        panic!("indicator");
    };
    assert!(
        indicator.style.iter().any(|declaration| {
            declaration.property == P::Background
                && declaration.value
                    == V::Color {
                        value: "#ffffff66".into(),
                    }
        }),
        "indicator {:#?}",
        indicator.style
    );
}

#[test]
fn document_utilities_follow_authored_names_and_import_order() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "src/early.css",
        ":root { --page: #111111; --fg: #eeeeee; --surface: #abcdef; }\n",
    );
    write(dir.path(), "src/late.css", ":root { --page: #123456; }\n");
    write(
        dir.path(),
        "src/app.css",
        r#"@import "./early.css";
@import "./late.css";
@theme inline {
  --color-canvas: var(--page);
  --color-ink: var(--fg);
}
body { @apply text-sm bg-canvas text-ink; }
"#,
    );
    write(
        dir.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Background, "#123456");
    expect_color(&body, P::Color, "#eeeeee");
    assert!(
        body.style
            .iter()
            .all(|declaration| declaration.property != P::FontSize),
        "text-sm is not a document color: {:#?}",
        body.style
    );
}

#[test]
fn plain_cross_file_custom_properties_resolve_on_body() {
    let dir = tempfile::tempdir().expect("temp");
    write(dir.path(), "src/tokens.css", TOKENS);
    write(
        dir.path(),
        "src/app.css",
        "@import \"./tokens.css\";\nbody { background-color: var(--surface); color: var(--ink); }\n",
    );
    write(
        dir.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Background, "#243044");
    expect_color(&body, P::Color, "#f7f4ee");
}

#[test]
fn unknown_root_override_media_and_component_scope_stay_unproven() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "src/tokens.css",
        r#":root { --surface: #112233; --ink: #445566; }
:root[data-theme="brand"] { --surface: #abcdef; }
.card { --ink: #ffffff; }
@media (min-width: 800px) {
  :root { --ink: #010101; }
}
"#,
    );
    write(dir.path(), "src/app.css", &paper_theme(""));
    write(
        dir.path(),
        "src/App.tsx",
        &screen("./app.css", "<main className=\"card\">Hello</main>"),
    );
    let body = extract_body(dir.path());
    match color_value(&body, P::Background) {
        V::Unresolved {
            refinement: Some(refinement),
            ..
        } => assert_eq!(
            refinement.as_ref(),
            &V::Color {
                value: "#112233".into()
            }
        ),
        other => panic!("brand override must not become a committed color: {other:#?}"),
    }
    match color_value(&body, P::Color) {
        V::Unresolved {
            refinement: Some(refinement),
            ..
        } => assert_eq!(
            refinement.as_ref(),
            &V::Color {
                value: "#445566".into()
            }
        ),
        other => panic!("width-conditional ink must stay unresolved: {other:#?}"),
    }
}

#[test]
fn dark_theme_overlay_is_selectable_and_absent_or_cyclic_tokens_are_not_guessed() {
    let themed = tempfile::tempdir().expect("themed");
    write(
        themed.path(),
        "src/tokens.css",
        r#":root { --surface: #112233; --ink: #445566; }
.dark { --surface: #020618; --ink: #f8fafc; }
"#,
    );
    write(themed.path(), "src/app.css", &paper_theme(""));
    write(
        themed.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(themed.path());
    expect_color(&body, P::Background, "#112233");
    expect_color(&body, P::Color, "#445566");
    let dark = |property| {
        body.style.iter().find(|declaration| {
            declaration.property == property
                && declaration.when.as_ref().and_then(|when| when.color_scheme)
                    == Some(m::ColorScheme::Dark)
        })
    };
    assert_eq!(
        dark(P::Background).map(|declaration| &declaration.value),
        Some(&V::Color {
            value: "#020618".into()
        })
    );
    assert_eq!(
        dark(P::Color).map(|declaration| &declaration.value),
        Some(&V::Color {
            value: "#f8fafc".into()
        })
    );

    let missing = tempfile::tempdir().expect("missing");
    write(
        missing.path(),
        "src/tokens.css",
        ":root { --ink: #445566; }\n",
    );
    write(missing.path(), "src/app.css", &paper_theme(""));
    write(
        missing.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(missing.path());
    match color_value(&body, P::Background) {
        V::Unresolved {
            reason, refinement, ..
        } => {
            assert_eq!(reason, "Missing custom property");
            assert!(refinement.is_none());
        }
        other => panic!("absent surface must not invent a color: {other:#?}"),
    }

    let cyclic = tempfile::tempdir().expect("cyclic");
    write(
        cyclic.path(),
        "src/tokens.css",
        ":root { --surface: var(--color-paper); --ink: #445566; }\n",
    );
    write(cyclic.path(), "src/app.css", &paper_theme(""));
    write(
        cyclic.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(cyclic.path());
    match color_value(&body, P::Background) {
        V::Unresolved { reason, .. } => assert_eq!(reason, "Cyclic custom property"),
        other => panic!("cycle must stay unresolved: {other:#?}"),
    }
}

#[test]
fn document_utility_alpha_multiplies_the_resolved_color() {
    let dir = tempfile::tempdir().expect("temp");
    write(dir.path(), "src/tokens.css", TOKENS);
    write(
        dir.path(),
        "src/app.css",
        "@import \"./tokens.css\";\n@theme inline { --color-paper: var(--surface); }\nbody { @apply bg-paper/40; }\n",
    );
    write(
        dir.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Background, "#24304466");
}

#[test]
fn compiled_bundle_colors_win_and_missing_bundle_colors_come_from_source() {
    let priority = tempfile::tempdir().expect("priority");
    write(priority.path(), "src/tokens.css", TOKENS);
    write(priority.path(), "src/app.css", &paper_theme(""));
    write(
        priority.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    write(
        priority.path(),
        "dist/assets/index.css",
        "body{background-color:#010203;color:#040506}\n",
    );
    let body = extract_body(priority.path());
    expect_color(&body, P::Background, "#010203");
    expect_color(&body, P::Color, "#040506");

    let gap = tempfile::tempdir().expect("gap");
    write(gap.path(), "src/tokens.css", TOKENS);
    write(gap.path(), "src/app.css", &paper_theme(""));
    write(
        gap.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    write(
        gap.path(),
        "dist/assets/index.css",
        "body{font-family:Georgia,serif}\n",
    );
    let body = extract_body(gap.path());
    expect_color(&body, P::Background, "#243044");
    expect_color(&body, P::Color, "#f7f4ee");
    assert!(
        body.style.iter().any(|declaration| {
            declaration.property == P::FontFamily
                && matches!(&declaration.value, V::Keyword { value } if value.contains("Georgia"))
        }),
        "bundle typography remains: {:#?}",
        body.style
    );
}

#[test]
fn imported_css_edits_match_a_fresh_extraction() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    project(root, &paper_theme(""), TOKENS);
    let entry = root.join("src/App.tsx");
    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    let initial_background = color_value(
        initial
            .document_style
            .as_ref()
            .and_then(|document| document.body.as_ref())
            .expect("body"),
        P::Background,
    )
    .clone();
    write(
        root,
        "src/tokens.css",
        ":root {\n  --surface: #102030;\n  --ink: #f7f4ee;\n}\n",
    );
    let (updated, stats) = extract_incremental(root, &entry, &mut cache).expect("updated");
    let fresh = extract(root, &entry).expect("fresh");
    assert_eq!(updated, fresh);
    assert_ne!(
        color_value(
            updated
                .document_style
                .as_ref()
                .and_then(|document| document.body.as_ref())
                .expect("body"),
            P::Background,
        ),
        &initial_background
    );
    assert!(
        stats.parsed.iter().any(|path| path == "src/tokens.css"),
        "imported stylesheet must be reparsed: {:?}",
        stats.parsed
    );
    expect_color(
        updated
            .document_style
            .as_ref()
            .unwrap()
            .body
            .as_ref()
            .unwrap(),
        P::Background,
        "#102030",
    );
}
