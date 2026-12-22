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
        "@import \"./tokens.css\";\n{extra}body {{ background-color: var(--surface); color: var(--ink); }}\n"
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
        &V::Color {
            value: hex.into(),
            css: None
        },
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
                        css: None,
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
    for property in [P::Background, P::Color] {
        assert!(
            matches!(color_value(&body, property), V::Unresolved { reason, .. } if reason == "stylesheet needs a build"),
            "{property:?} should stay unresolved until built: {:#?}",
            body.style
        );
    }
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
                value: "#112233".into(),
                css: None,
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
                value: "#445566".into(),
                css: None,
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
            value: "#020618".into(),
            css: None,
        })
    );
    assert_eq!(
        dark(P::Color).map(|declaration| &declaration.value),
        Some(&V::Color {
            value: "#f8fafc".into(),
            css: None,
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
        ":root { --surface: var(--cycle); --cycle: var(--surface); --ink: #445566; }\n",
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
fn build_time_document_directives_stay_unresolved_without_a_build() {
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
    assert!(
        matches!(color_value(&body, P::Background), V::Unresolved { reason, refinement: None, .. } if reason == "stylesheet needs a build"),
        "expected unresolved build-time directive: {:#?}",
        body.style
    );
}

#[test]
fn built_css_is_the_only_cascade_evidence_when_present() {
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

    let built_only = tempfile::tempdir().expect("built_only");
    write(built_only.path(), "src/tokens.css", TOKENS);
    write(
        built_only.path(),
        "src/app.css",
        "@import \"missing-framework\";\n@theme { --color-paper: #ff0000; }\nbody { background-color: #243044; color: #f7f4ee; }\n",
    );
    write(
        built_only.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    write(
        built_only.path(),
        "dist/assets/index.css",
        "body{font-family:Georgia,serif}\n",
    );
    let model = extract(built_only.path(), Path::new("src/App.tsx")).expect("extract");
    assert!(
        model.diagnostics.iter().all(|d| {
            d.code != "parse-error"
                && d.code != "unsupported-stylesheet"
                && d.code != "stylesheet-needs-build"
        }),
        "source stylesheets must produce no cascade or parse diagnostics when built CSS exists: {:?}",
        model.diagnostics
    );
    let body = model
        .document_style
        .and_then(|document| document.body)
        .expect("document body style");
    assert!(
        body.style
            .iter()
            .all(|declaration| declaration.from.location.file == "dist/assets/index.css"),
        "source stylesheets must not supplement built CSS: {:#?}",
        body.style
    );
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

fn scheme_decl(
    style: &m::DocumentElementStyle,
    property: P,
    scheme: m::ColorScheme,
) -> Option<&m::StyleDeclaration> {
    style.style.iter().find(|declaration| {
        declaration.property == property
            && declaration.when.as_ref().and_then(|when| when.color_scheme) == Some(scheme)
    })
}

fn expect_scheme(style: &m::DocumentElementStyle, property: P, scheme: m::ColorScheme, hex: &str) {
    assert_eq!(
        scheme_decl(style, property, scheme).map(|declaration| &declaration.value),
        Some(&V::Color {
            value: hex.into(),
            css: None
        }),
        "{property:?} {scheme:?} {:#?}",
        style.style
    );
}

#[test]
fn important_color_beats_weaker_dark_media_and_scheme_only_background_is_kept() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "src/app.css",
        r#"body { color: #dd0000 !important; }
@media (prefers-color-scheme: dark) {
  body { color: #0000dd; background-color: #001122; }
}
"#,
    );
    write(
        dir.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Color, "#dd0000");
    assert!(
        scheme_decl(&body, P::Color, m::ColorScheme::Dark).is_none(),
        "a normal dark color must not override the important source winner: {:#?}",
        body.style
    );
    assert!(
        body.style
            .iter()
            .all(|declaration| declaration.property != P::Background || declaration.when.is_some()),
        "dark-only background is not an unconditional color: {:#?}",
        body.style
    );
    expect_scheme(&body, P::Background, m::ColorScheme::Dark, "#001122");
    let background = scheme_decl(&body, P::Background, m::ColorScheme::Dark).expect("background");
    assert!(
        background.from.text.contains("#001122"),
        "scheme fact must cite the winning source: {}",
        background.from.text
    );
}

#[test]
fn dark_media_color_wins_when_it_outranks_the_base_rule() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "src/app.css",
        r#"body { color: #dd0000; }
@media (prefers-color-scheme: dark) {
  body { color: #0000dd; }
}
"#,
    );
    write(
        dir.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Color, "#dd0000");
    expect_scheme(&body, P::Color, m::ColorScheme::Dark, "#0000dd");
    let dark = scheme_decl(&body, P::Color, m::ColorScheme::Dark).expect("dark");
    assert!(dark.from.text.contains("#0000dd"), "{}", dark.from.text);
}

#[test]
fn body_inherits_computed_root_aliases_and_evaluates_its_own_aliases_locally() {
    let dir = tempfile::tempdir().expect("temp");
    let tokens = ":root { --base: #243044; --surface: var(--base); }";
    for (body, background, color) in [
        (
            "--base: #ffffff; background-color: var(--surface); color: var(--base);",
            "#243044",
            "#ffffff",
        ),
        (
            "--base: #ffffff; --surface: var(--base); background-color: var(--surface); color: var(--base);",
            "#ffffff",
            "#ffffff",
        ),
        (
            "--base: var(--surface); background-color: var(--base); color: var(--surface);",
            "#243044",
            "#243044",
        ),
    ] {
        project(
            dir.path(),
            &format!("@import './tokens.css'; body {{ {body} }}"),
            tokens,
        );
        let style = extract_body(dir.path());
        expect_color(&style, P::Background, background);
        expect_color(&style, P::Color, color);
    }
}

#[test]
fn body_cannot_repair_an_invalid_root_alias_but_can_supply_a_fallback() {
    let dir = tempfile::tempdir().expect("temp");
    for (tokens, reason) in [
        (
            ":root { --surface: var(--base); }",
            "Missing custom property",
        ),
        (
            ":root { --surface: var(--base); --base: var(--surface); }",
            "Cyclic custom property",
        ),
    ] {
        project(
            dir.path(),
            "@import './tokens.css'; body { --base: #ffffff; background-color: var(--surface); color: var(--surface, var(--base)); }",
            tokens,
        );
        let style = extract_body(dir.path());
        assert!(
            matches!(color_value(&style, P::Background), V::Unresolved { reason: actual, refinement: None, .. } if actual == reason)
        );
        expect_color(&style, P::Color, "#ffffff");
    }
}

#[test]
fn unused_fallback_dependencies_cannot_prove_an_inherited_color() {
    let dir = tempfile::tempdir().expect("temp");
    let css = "@import './tokens.css'; body { background-color: var(--surface, #123456); color: var(--surface); }";
    project(
        dir.path(),
        css,
        ":root { --base: #ffffff; --surface: var(--base, var(--surface)); }",
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Background, "#123456");
    assert!(
        matches!(color_value(&body, P::Color), V::Unresolved { reason, refinement: None, .. } if reason == "Cyclic custom property")
    );

    project(
        dir.path(),
        css,
        ":root { --base: #ffffff; --surface: var(--base, var(--other)); --other: var(--surface); }",
    );
    let body = extract_body(dir.path());
    for property in [P::Background, P::Color] {
        assert!(
            matches!(color_value(&body, property), V::Unresolved { reason, refinement: None, .. } if reason == "Unproven custom property fallback dependencies")
        );
    }

    // A missing dependency can be repaired on the root before the alias is inherited.
    project(
        dir.path(),
        css,
        ":root { --surface: var(--alias, #112233); --alias: var(--missing); }",
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Background, "#112233");
    expect_color(&body, P::Color, "#112233");
}

#[test]
fn build_time_theme_and_apply_directives_never_guess_document_colors() {
    let dir = tempfile::tempdir().expect("temp");
    for mode in ["", " inline"] {
        let css = format!(
            "@import './tokens.css'; @theme{mode} {{ --color-paper: var(--base); }} body {{ --base: #ffffff; @apply bg-paper/40; color: var(--color-paper); }}"
        );
        project(dir.path(), &css, ":root { --base: #243044; }");
        let body = extract_body(dir.path());
        for property in [P::Background, P::Color] {
            assert!(
                matches!(color_value(&body, property), V::Unresolved { reason, refinement: None, .. } if reason == "stylesheet needs a build"),
                "{property:?} must stay unresolved: {:#?}",
                body.style
            );
        }
    }
}

#[test]
fn themed_root_variables_do_not_override_body_specified_variables() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "src/app.css",
        r#":root { --ink: #111111; }
.dark { --ink: #eeeeee; }
body { --ink: #abcdef !important; color: var(--ink); }
@media (prefers-color-scheme: dark) {
  body { --ink: #0000dd; }
}
"#,
    );
    write(
        dir.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Color, "#abcdef");
    assert!(
        scheme_decl(&body, P::Color, m::ColorScheme::Dark).is_none(),
        "inherited and weaker dark values must not replace the body variable: {:#?}",
        body.style
    );

    let inherited = tempfile::tempdir().expect("inherited");
    write(
        inherited.path(),
        "src/app.css",
        r#":root { --ink: #111111; }
.dark { --ink: #eeeeee; }
body { color: var(--ink); }
"#,
    );
    write(
        inherited.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(inherited.path());
    expect_color(&body, P::Color, "#111111");
    expect_scheme(&body, P::Color, m::ColorScheme::Dark, "#eeeeee");

    let on_body = tempfile::tempdir().expect("on-body");
    write(
        on_body.path(),
        "src/app.css",
        r#"body { --ink: #abcdef; color: var(--ink); }
body.dark { --ink: #222222; }
"#,
    );
    write(
        on_body.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(on_body.path());
    expect_color(&body, P::Color, "#abcdef");
    expect_scheme(&body, P::Color, m::ColorScheme::Dark, "#222222");
}

#[test]
fn important_root_variable_beats_a_weaker_dark_theme() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "src/app.css",
        r#":root { --ink: #dd0000 !important; }
.dark { --ink: #0000dd; }
body { color: var(--ink); }
"#,
    );
    write(
        dir.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(dir.path());
    expect_color(&body, P::Color, "#dd0000");
    assert!(
        scheme_decl(&body, P::Color, m::ColorScheme::Dark).is_none(),
        "{:#?}",
        body.style
    );
}

#[test]
fn unchanged_sheets_reuse_document_style_and_css_edits_match_cold() {
    let dir = tempfile::tempdir().expect("temp");
    let root = dir.path();
    let mut imports = String::new();
    for index in 0..32 {
        write(
            root,
            &format!("src/extra-{index}.css"),
            &format!(
                ".extra-{index} {{ color: #112233; background-color: #445566; }}\n:root {{ --extra-{index}: #010203; }}\n"
            ),
        );
        imports.push_str(&format!("@import \"./extra-{index}.css\";\n"));
    }
    write(root, "src/tokens.css", TOKENS);
    write(root, "src/app.css", &paper_theme(&imports));
    write(
        root,
        "src/App.tsx",
        &screen("./app.css", "<main>Paper</main>"),
    );
    let entry = root.join("src/App.tsx");
    let log_path = root.join("phases.jsonl");
    struct StopLog;
    impl Drop for StopLog {
        fn drop(&mut self) {
            dui_lang_typescript::set_extract_phase_log(None);
        }
    }
    let _stop = StopLog;
    dui_lang_typescript::set_extract_phase_log(Some(log_path.clone()));

    let mut cache = ParseCache::default();
    let (initial, _) = extract_incremental(root, &entry, &mut cache).expect("initial");
    write(
        root,
        "src/App.tsx",
        &screen("./app.css", "<main>Paper edited</main>"),
    );
    let (edited, stats) = extract_incremental(root, &entry, &mut cache).expect("edited");
    assert_eq!(edited.document_style, initial.document_style);
    assert!(
        stats.parsed.iter().any(|path| path == "src/App.tsx"),
        "the text edit must be parsed: {:?}",
        stats.parsed
    );
    assert!(
        stats.reused.iter().any(|path| path == "src/tokens.css"),
        "unchanged sheets stay parsed: {:?}",
        stats.reused
    );
    let cold_text = extract(root, &entry).expect("cold text");
    assert_eq!(cold_text.document_style, edited.document_style);

    write(
        root,
        "src/tokens.css",
        ":root {\n  --surface: #102030;\n  --ink: #f7f4ee;\n}\n",
    );
    let (css_warm, _) = extract_incremental(root, &entry, &mut cache).expect("css warm");
    let css_cold = extract(root, &entry).expect("css cold");
    assert_eq!(css_warm.document_style, css_cold.document_style);
    expect_color(
        css_warm
            .document_style
            .as_ref()
            .and_then(|document| document.body.as_ref())
            .expect("body"),
        P::Background,
        "#102030",
    );

    let log = fs::read_to_string(&log_path).expect("phase log");
    let supplement = phase_ms(&log, "document_style_supplement");
    let totals = phase_ms(&log, "document_style");
    assert!(
        supplement.len() >= 5,
        "expected five document walks, got {supplement:?}\n{log}"
    );
    let cached_text = supplement[1];
    let uncached_text = supplement[2];
    eprintln!(
        "document_style_ms initial={} cached_text={} uncached_text={} css_warm={} css_cold={}",
        totals.first().copied().unwrap_or(0.0),
        totals.get(1).copied().unwrap_or(0.0),
        totals.get(2).copied().unwrap_or(0.0),
        totals.get(3).copied().unwrap_or(0.0),
        totals.get(4).copied().unwrap_or(0.0),
    );
    eprintln!(
        "document_style_supplement_ms initial={} cached_text={cached_text} uncached_text={uncached_text} css_warm={} css_cold={}",
        supplement.first().copied().unwrap_or(0.0),
        supplement[3],
        supplement[4]
    );
    assert!(
        cached_text < uncached_text,
        "unchanged sheets still solved the cascade: cached {cached_text} ms, cold {uncached_text} ms"
    );
}

#[test]
fn lookalike_at_keywords_and_layer_lists_do_not_prove_a_body_color() {
    let stolen = tempfile::tempdir().expect("stolen");
    write(
        stolen.path(),
        "src/app.css",
        r#"
@layering { body { background-color: #ffffff; color: #ffffff; } }
@themeing inline { --color-paper: #ffffff; --color-ink: #ffffff; }
@applyextra bg-paper text-ink;
"#,
    );
    write(
        stolen.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let model = extract(stolen.path(), Path::new("src/App.tsx")).expect("extract");
    let body = model.document_style.and_then(|document| document.body);
    assert!(
        body.is_none()
            || body.as_ref().is_some_and(|style| {
                style
                    .style
                    .iter()
                    .all(|declaration| !matches!(declaration.value, V::Color { .. }))
            }),
        "a longer at-keyword must not prove a layer or theme color: {body:#?}"
    );

    let ordered = tempfile::tempdir().expect("ordered");
    write(
        ordered.path(),
        "src/app.css",
        r#"
@layer a, b { body { background-color: #ff00aa !important; color: #ff00aa !important; } }
@layer theme, base;
@layer base { body { background-color: #111111; color: #111111; } }
@layer theme { body { background-color: #222222; color: #222222; } }
"#,
    );
    write(
        ordered.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(ordered.path());
    // The statement `@layer theme, base` puts base later, so its normal color wins.
    // The multi-name block `@layer a, b { ... }` applies nothing.
    expect_color(&body, P::Background, "#111111");
    expect_color(&body, P::Color, "#111111");

    let after = tempfile::tempdir().expect("after");
    write(
        after.path(),
        "src/app.css",
        r#"
@layer a, b { body { background-color: #ff00aa !important; color: #ff00aa !important; } }
body { background-color: #243044; color: #f7f4ee; }
"#,
    );
    write(
        after.path(),
        "src/App.tsx",
        &screen("./app.css", "<main>Hello</main>"),
    );
    let body = extract_body(after.path());
    expect_color(&body, P::Background, "#243044");
    expect_color(&body, P::Color, "#f7f4ee");
}

fn phase_ms(log: &str, phase: &str) -> Vec<f64> {
    let needle = format!("\"phase\":\"{phase}\"");
    log.lines()
        .filter_map(|line| {
            if !line.contains(&needle) {
                return None;
            }
            let marker = "\"ms\":";
            let start = line.find(marker)? + marker.len();
            let rest = &line[start..];
            let end = rest.find([',', '}']).unwrap_or(rest.len());
            rest[..end].parse().ok()
        })
        .collect()
}

#[test]
fn build_time_utility_at_rule_is_not_applied_without_a_build() {
    let dir = tempfile::tempdir().expect("temp");
    write(
        dir.path(),
        "src/app.css",
        "@utility image-checker {\n  background-color: #112233;\n}\nbody { color: #eeeeee; }\n",
    );
    write(
        dir.path(),
        "src/App.tsx",
        "import \"./app.css\";\nexport default function Screen(){return <main><svg viewBox=\"0 0 1 1\"/><div className=\"image-checker\"/></main>}\n",
    );
    let model = extract(dir.path(), Path::new("src/App.tsx")).expect("extract");
    m::validate(&model).expect("valid");
    let mut svg_background = None;
    let mut checker_background = None;
    let mut checker_unresolved = Vec::new();
    let mut queue = model
        .components
        .iter()
        .map(|component| &component.root)
        .collect::<Vec<_>>();
    while let Some(node) = queue.pop() {
        if let m::Node::Element(element) = node {
            let background = element
                .style
                .iter()
                .find(|declaration| declaration.property == P::Background)
                .map(|declaration| declaration.value.clone());
            if element.tag == "svg" {
                svg_background = background.clone();
            }
            if element.tag == "div" {
                checker_background = background;
                checker_unresolved.clone_from(&element.unresolved_style);
            }
        }
        queue.extend(node.children());
    }
    assert_eq!(svg_background, None, "utility must not leak onto svg");
    assert_eq!(
        checker_background, None,
        "@utility must not be emulated as applied CSS without a build"
    );
    assert!(
        checker_unresolved
            .iter()
            .any(|item| item.text == "image-checker" && item.reason == "stylesheet needs a build"),
        "expected unresolved class with build reason: {checker_unresolved:#?}"
    );
}

fn extract_document(root: &Path) -> m::DocumentStyle {
    let model = extract(root, Path::new("src/App.tsx")).expect("extract");
    model.document_style.expect("document style")
}

fn declarations(style: &m::DocumentElementStyle, property: P) -> Vec<&m::StyleDeclaration> {
    style
        .style
        .iter()
        .filter(|declaration| declaration.property == property)
        .collect()
}

#[test]
fn escaped_utility_selectors_do_not_make_the_document_font_size_uncertain() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        concat!(
            ":root { --text-body: 13px; --foreground: #111111; }\n",
            "html, body { font-size: var(--text-body); color: var(--foreground); }\n",
            ".text-\\[17px\\] { font-size: 17px; }\n",
            ".leading-\\[18px\\] { line-height: 18px; }\n",
        ),
        TOKENS,
    );
    let document = extract_document(dir.path());
    for part in [&document.root, &document.body] {
        let part = part.as_ref().expect("root or body");
        let font_sizes = declarations(part, P::FontSize);
        assert_eq!(font_sizes.len(), 1, "{font_sizes:#?}");
        assert_eq!(
            font_sizes[0].value,
            V::Length {
                value: 13.0,
                unit: m::LengthUnit::Px,
            }
        );
    }
}

#[test]
fn viewport_conditional_document_font_sizes_keep_their_when_conditions() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        concat!(
            "html { font-size: 14px; }\n",
            "@media (min-width: 768px) { html { font-size: 15px; } }\n",
            "@media (min-width: 1024px) { html { font-size: 16px; } }\n",
        ),
        TOKENS,
    );
    let document = extract_document(dir.path());
    let root = document.root.as_ref().expect("root");
    let font_sizes = declarations(root, P::FontSize);
    assert_eq!(font_sizes.len(), 3, "{font_sizes:#?}");
    assert!(font_sizes.iter().any(|declaration| {
        declaration.when.is_none()
            && declaration.value
                == V::Length {
                    value: 14.0,
                    unit: m::LengthUnit::Px,
                }
    }));
    for (width, size) in [(768.0, 15.0), (1024.0, 16.0)] {
        assert!(font_sizes.iter().any(|declaration| {
            declaration
                .when
                .as_ref()
                .and_then(|when| when.min_width.as_ref())
                .is_some_and(|min| min.value == width && min.unit == m::LengthUnit::Px)
                && declaration.value
                    == V::Length {
                        value: size,
                        unit: m::LengthUnit::Px,
                    }
        }));
    }
}

#[test]
fn font_shorthand_proves_body_size_line_height_and_family() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        "body { font: .875rem/1.45 system-ui, sans-serif; }\n",
        TOKENS,
    );
    let document = extract_document(dir.path());
    let body = document.body.as_ref().expect("body");
    assert!(declarations(body, P::FontSize).iter().any(|declaration| {
        declaration.value
            == V::Length {
                value: 0.875,
                unit: m::LengthUnit::Rem,
            }
    }));
    assert!(
        declarations(body, P::LineHeight)
            .iter()
            .any(|declaration| { declaration.value == V::Number { value: 1.45 } })
    );
    assert!(declarations(body, P::FontFamily).iter().any(|declaration| {
        declaration.value
            == V::Keyword {
                value: "system-ui, sans-serif".into(),
            }
    }));
}

#[test]
fn nested_tailwind_var_fallback_proves_document_line_height() {
    let dir = tempfile::tempdir().expect("temp");
    project(
        dir.path(),
        concat!(
            "@layer properties { *, :before, :after, ::backdrop { --tw-leading: initial; } }\n",
            ":root { --text-body--line-height: 18px; }\n",
            "html, body { line-height: var(--tw-leading, var(--text-body--line-height)); }\n",
        ),
        TOKENS,
    );
    let document = extract_document(dir.path());
    for part in [&document.root, &document.body] {
        let part = part.as_ref().expect("root or body");
        assert!(declarations(part, P::LineHeight).iter().any(|declaration| {
            declaration.value
                == V::Length {
                    value: 18.0,
                    unit: m::LengthUnit::Px,
                }
        }));
    }
}

#[test]
fn document_color_scheme_is_proven_as_a_keyword() {
    let dir = tempfile::tempdir().expect("temp");
    project(dir.path(), ":root { color-scheme: dark; }\n", TOKENS);
    let document = extract_document(dir.path());
    let root = document.root.as_ref().expect("root");
    assert!(
        declarations(root, P::ColorScheme)
            .iter()
            .any(|declaration| {
                declaration.value
                    == V::Keyword {
                        value: "dark".into(),
                    }
            })
    );
}

#[test]
fn document_links_are_read_once_per_extraction() {
    let dir = tempfile::tempdir().expect("tempdir");
    project(dir.path(), &paper_theme(""), TOKENS);
    write(
        dir.path(),
        "index.html",
        "<html><head><link rel=\"stylesheet\" href=\"./print.css\"></head><body></body></html>",
    );
    let log = dir.path().join("phases.jsonl");
    dui_lang_typescript::set_extract_phase_log(Some(log.clone()));
    let extracted = extract(dir.path(), Path::new("src/App.tsx"));
    dui_lang_typescript::set_extract_phase_log(None);
    extracted.expect("extract");
    let phases = fs::read_to_string(log).expect("phases");
    assert_eq!(
        phases.matches("\"external_stylesheet_scan\"").count(),
        1,
        "{phases}"
    );
}
