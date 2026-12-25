//! Whole sheets: namespaces, layers, registrations and dropped declarations.

use super::support::source;
use crate::cascade::shorthand::expand::expand_declaration;
use crate::cascade::stylesheet::{IndependentStylesheet, parse_file, parse_independent_files};
use dui_core::source_model as m;

#[test]
fn empty_standard_declaration_value_keeps_declaration_text_as_unresolved() {
    let location = m::Location {
        file: "index.html".into(),
        line: 1,
        column: 1,
        start: 0,
        end: 1,
    };
    let from = |text: &str| m::StyleSource {
        syntax: m::StyleSyntax::Inline,
        text: text.into(),
        location: location.clone(),
    };
    for (name, value, text, expected, targets) in [
        ("width", "", "width: ;", "width: ;", 1),
        ("height", "  ", "", "height:", 1),
        ("padding", "", "padding: ;", "padding: ;", 4),
    ] {
        let declaration = expand_declaration(name, value, false, from(text));
        assert_eq!(declaration.longhands.len(), targets, "{name}");
        assert!(declaration.omitted_longhand_resets.is_empty());
        for longhand in &declaration.longhands {
            match &longhand.value {
                m::StyleValue::Unresolved { text, reason, .. } => {
                    assert_eq!(text, expected);
                    assert_eq!(reason, "Empty CSS declaration value is invalid");
                }
                other => panic!("{name}: expected unresolved, got {other:?}"),
            }
        }
    }
}

#[test]
fn default_namespace_qualifies_every_compound_of_later_rules() {
    let sheet = |css: &str| {
        crate::StylesheetFile::parse("ns.css", css.to_owned()).expect("parse namespace sheet")
    };
    let table = parse_file(&sheet(
        "@namespace url(http://www.w3.org/2000/svg);\ntext, g > [fill] { display: block; }",
    ));
    assert_eq!(table.model.rules.len(), 2);
    for rule in &table.model.rules {
        assert!(
            rule.selector_ast
                .compounds
                .iter()
                .all(|compound| compound.namespace.as_deref()
                    == Some("http://www.w3.org/2000/svg")),
            "{rule:#?}"
        );
    }
    let quoted = parse_file(&sheet(
        "@namespace \"http://www.w3.org/1999/xhtml\";\np { margin: 0; }",
    ));
    assert_eq!(
        quoted.model.rules[0].selector_ast.compounds[0]
            .namespace
            .as_deref(),
        Some("http://www.w3.org/1999/xhtml")
    );
    // A prefixed declaration binds only its prefix, and a declaration after a style rule
    // is invalid (CSS Namespaces 3 §2); neither sets a default namespace.
    for css in [
        "@namespace svg url(http://www.w3.org/2000/svg);\ntext { display: block; }",
        "p { margin: 0; }\n@namespace url(http://www.w3.org/2000/svg);\ntext { display: block; }",
        "@media print { @namespace url(http://www.w3.org/2000/svg); }\ntext { display: block; }",
    ] {
        let table = parse_file(&sheet(css));
        assert!(
            table.model.rules.iter().all(|rule| rule
                .selector_ast
                .compounds
                .iter()
                .all(|compound| compound.namespace.is_none())),
            "{css}: {:#?}",
            table.model.rules
        );
    }
}

#[test]
fn sheets_of_one_document_keep_namespace_scopes_separate() {
    let first = "@namespace url(http://www.w3.org/2000/svg);\ntext { display: block; }";
    let second = "text { margin: 0; }";
    let third = "@namespace url(http://www.w3.org/1999/xhtml);\np { margin: 0; }";
    let files = [
        ("first.css", first),
        ("second.css", second),
        ("third.css", third),
    ]
    .map(|(path, src)| {
        crate::StylesheetFile::parse(path, src.to_owned()).expect("parse a namespace sheet")
    });
    let mut inputs = Vec::new();
    for (index, file) in files.iter().enumerate() {
        inputs.push(IndependentStylesheet {
            file,
            order_tied: false,
            order_group: index as u32,
        });
    }
    let table = parse_independent_files(&inputs);
    let namespaces: Vec<Option<&str>> = table
        .model
        .rules
        .iter()
        .map(|rule| rule.selector_ast.compounds[0].namespace.as_deref())
        .collect();
    assert_eq!(
        namespaces,
        vec![
            Some("http://www.w3.org/2000/svg"),
            None,
            Some("http://www.w3.org/1999/xhtml"),
        ],
        "{:#?}",
        table.model.rules
    );
    let orders: Vec<u32> = table
        .model
        .rules
        .iter()
        .map(|rule| rule.source_order)
        .collect();
    assert!(
        orders.windows(2).all(|pair| pair[0] < pair[1]),
        "{orders:?}"
    );
}

#[test]
fn independent_sheets_keep_an_unclosed_block_from_hiding_the_next_file() {
    let first = crate::StylesheetFile::parse("first.css", ".first{color:red".to_owned())
        .expect("parse first sheet");
    let second = crate::StylesheetFile::parse("second.css", ".second{color:blue}".to_owned())
        .expect("parse second sheet");
    let table = parse_independent_files(&[
        IndependentStylesheet {
            file: &first,
            order_tied: false,
            order_group: 0,
        },
        IndependentStylesheet {
            file: &second,
            order_tied: false,
            order_group: 1,
        },
    ]);
    let selectors: Vec<_> = table
        .model
        .rules
        .iter()
        .map(|rule| rule.selector.as_str())
        .collect();
    assert!(
        selectors.contains(&".second"),
        "the second sheet's rule must survive the first sheet's unclosed block: {selectors:?}"
    );
    let second_rule = table
        .model
        .rules
        .iter()
        .find(|rule| rule.selector == ".second")
        .expect("second sheet rule");
    assert_eq!(second_rule.declarations[0].from.location.file, "second.css");
    let orders: Vec<u32> = table
        .model
        .rules
        .iter()
        .map(|rule| rule.source_order)
        .collect();
    assert_eq!(orders, {
        let mut sorted = orders.clone();
        sorted.sort_unstable();
        sorted.dedup();
        sorted
    });
}

#[test]
fn default_namespace_reaches_functional_selector_arguments() {
    let file = crate::StylesheetFile::parse(
        "ns.css",
        "@namespace url(http://www.w3.org/2000/svg);\n:is(text, g) [fill] { display: block; }"
            .to_owned(),
    )
    .expect("parse namespace sheet");
    let table = parse_file(&file);
    let nested = &table.model.rules[0].selector_ast.compounds[0].pseudo_classes[0].selectors;
    assert!(
        nested.iter().all(|selector| selector
            .compounds
            .iter()
            .all(|compound| compound.namespace.as_deref() == Some("http://www.w3.org/2000/svg"))),
        "{nested:#?}"
    );
}

#[test]
fn namespace_after_a_non_import_at_rule_is_ignored() {
    let file = crate::StylesheetFile::parse(
        "ns.css",
        "@layer reset;\n@namespace url(http://www.w3.org/2000/svg);\ntext { display: block; }"
            .to_owned(),
    )
    .expect("parse namespace sheet");
    let table = parse_file(&file);
    assert!(
        table.model.rules.iter().all(|rule| rule
            .selector_ast
            .compounds
            .iter()
            .all(|compound| compound.namespace.is_none())),
        "{:#?}",
        table.model.rules
    );
}

#[test]
fn supports_rules_use_versioned_engine_evidence() {
    let file = crate::parse_stylesheet(
        "bundle.css",
        concat!(
            "@supports (display: grid) { .yes { color: red; } }\n",
            "@supports (margin-trim: inline) { .no { color: red; } }\n",
            "@supports (display: unlisted) { .unknown { color: red; } }\n",
        )
        .into(),
        &mut tree_sitter::Parser::new(),
    )
    .expect("css parse");
    let table = parse_file(&file).model;
    assert_eq!(table.rules.len(), 2);
    assert_eq!(table.rules[0].selector, ".yes");
    assert!(
        table.rules[0].match_limits.is_empty(),
        "proven-true support queries impose no blocker: {:?}",
        table.rules[0].match_limits
    );
    assert_eq!(table.rules[1].selector, ".unknown");
    assert!(
        table.rules[1]
            .match_limits
            .contains(&"@supports".to_string()),
        "unlisted support facts stay unknown"
    );
    assert!(table.match_limits.contains(&"@supports".to_string()));
    let baseline = table.support_baseline.expect("support provenance");
    assert_eq!(baseline.engine, m::BuiltCssSupportEngine::Chromium);
    assert_eq!(baseline.data_version, crate::supports::SUPPORT_DATA_VERSION);
}

#[test]
fn legacy_name_alias_cascades_as_the_standard_property_in_declaration_order() {
    let file = crate::parse_stylesheet(
        "bundle.css",
        concat!(
            ".a { -webkit-appearance: button; }\n",
            ".b { appearance: none; -WEBKIT-APPEARANCE: button; }\n",
            ".c { -webkit-appearance: none; appearance: auto; }\n",
        )
        .into(),
        &mut tree_sitter::Parser::new(),
    )
    .expect("css parse");
    let table = parse_file(&file).model;
    let appearance = |index: usize| -> Vec<(String, m::StyleValue)> {
        table.rules[index]
            .declarations
            .iter()
            .flat_map(|declaration| {
                assert_eq!(declaration.css_property, "appearance");
                declaration
                    .longhands
                    .iter()
                    .map(|longhand| (longhand.css_property.clone(), longhand.value.clone()))
            })
            .collect()
    };
    let keyword = |value: &str| m::StyleValue::Keyword {
        value: value.into(),
    };
    assert_eq!(
        appearance(0),
        vec![("appearance".into(), keyword("button"))]
    );
    assert_eq!(
        appearance(1),
        vec![
            ("appearance".into(), keyword("none")),
            ("appearance".into(), keyword("button")),
        ]
    );
    assert_eq!(
        appearance(2),
        vec![
            ("appearance".into(), keyword("none")),
            ("appearance".into(), keyword("auto")),
        ]
    );
    let direct = expand_declaration(
        "-webkit-appearance",
        "button",
        false,
        source("-webkit-appearance: button;"),
    );
    assert_eq!(direct.css_property, "appearance");
    assert_eq!(
        crate::properties::affected("-webkit-appearance"),
        vec![m::StyleProperty::Appearance]
    );
}

#[test]
fn property_registrations_are_serialized_in_source_order() {
    let css = "@property --first{syntax:\"*\";inherits:false;initial-value:solid}@property --second{syntax:\"<length>\";inherits:true;initial-value:2px}.x{width:var(--second)}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    assert_eq!(table.registered_properties.len(), 2);
    assert_eq!(table.registered_properties[0].name, "--first");
    assert_eq!(table.registered_properties[0].syntax, "*");
    assert!(!table.registered_properties[0].inherits);
    assert_eq!(
        table.registered_properties[0].initial_value.as_deref(),
        Some("solid")
    );
    assert_eq!(table.registered_properties[1].name, "--second");
    assert!(table.registered_properties[1].inherits);
}

#[test]
fn invalid_property_registration_is_not_emitted() {
    let css = "@property --bad{syntax:\"<length>\";inherits:false}.x{width:1px}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    assert!(table.registered_properties.is_empty());
}

#[test]
fn range_media_and_empty_var_fallbacks_do_not_lose_rule_bodies() {
    let css = "@media (width>=40rem){.range-min{width:1px}}@media (width<=768px){.range-max{width:2px}}.empty-fallback{width:var(--missing, );color:red}.after{color:blue}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    assert_eq!(table.rules.len(), 4, "{table:?}");
    assert_eq!(
        table.rules[0].when[0].min_width,
        Some(m::Length {
            value: 40.0,
            unit: m::LengthUnit::Rem
        })
    );
    assert_eq!(
        table.rules[1].when[0].max_width,
        Some(m::Length {
            value: 768.0,
            unit: m::LengthUnit::Px
        })
    );
    assert!(
        table.rules[2]
            .declarations
            .iter()
            .any(|declaration| declaration.css_property == "width")
    );
    assert!(
        table.rules[2]
            .declarations
            .iter()
            .any(|declaration| declaration.css_property == "color")
    );
    assert_eq!(table.rules[3].selector, ".after");
}

#[test]
fn table_round_trip_keeps_rules_and_declaration_metadata() {
    let css = "@layer theme { .card, .panel > .card { border: 1px solid var(--line); color: rgb(1,2,3) !important; } }\n";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    assert_eq!(table.layers.len(), 1);
    assert!(table.rules.len() >= 2, "{table:#?}");
    assert!(
        table
            .rules
            .iter()
            .all(|rule| rule.layer.as_deref() == Some("theme"))
    );
    let text = serde_json::to_string(&table).expect("serialize");
    let decoded: m::BuiltCssCascade = serde_json::from_str(&text).expect("deserialize");
    assert_eq!(decoded, table);
}

#[test]
fn dotted_nested_and_anonymous_layers_follow_cascade_5_order() {
    let css = "@layer reset, ui, ui.base;\
            @layer ui.components{.a{color:#111111}}\
            @layer ui{@layer extra{.a{color:#222222}}.a{color:#333333}}\
            @layer{.a{color:#444444}}\
            @layer ui.overrides;\n\
            [data-theme=dark]{--fg:#ffffff}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    assert!(!crate::syntax::has_structural_error(
        &file.src,
        file.tree.root_node()
    ));
    let table = parse_file(&file).model;
    let names: Vec<&str> = table.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "reset",
            "ui.base",
            "ui.components",
            "ui.extra",
            "ui.overrides",
            "ui",
            "<anonymous#0>",
        ]
    );
    assert!(
        !table
            .match_limits
            .iter()
            .any(|l| l == "css-parse-error" || l == "selector-parse-error"),
        "unexpected parse limits: {:?}",
        table.match_limits
    );
    assert!(
        table
            .rules
            .iter()
            .any(|rule| rule.selector == "[data-theme=dark]" && rule.layer.is_none()),
        "rule following dotted @layer statement must be preserved intact: {:#?}",
        table.rules
    );
}

#[test]
fn a_condition_on_a_named_container_in_a_rule_holds_for_its_whole_block() {
    // Regression: the custom property was lost and the filter applied at every width.
    let css = ".cell{--shadow:drop-shadow(0 1px 2px #000);filter:var(--shadow,);
        @container content (width >= 500px){--shadow:  ;filter:var(--shadow,)}}
        .next{color:red}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    let rules: Vec<_> = table
        .rules
        .iter()
        .map(|rule| {
            let names = rule.declarations.iter().map(|d| d.css_property.as_str());
            let containers = rule.containers.iter().map(|c| c.query.as_str());
            (
                rule.selector.as_str(),
                names.collect::<Vec<_>>(),
                containers.collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        rules,
        [
            (".cell", vec!["--shadow", "filter"], vec![]),
            (
                ".cell",
                vec!["--shadow", "filter"],
                vec!["content (width >= 500px)"]
            ),
            (".next", vec!["color"], vec![]),
        ]
    );
}

#[test]
fn a_nested_condition_keeps_a_custom_property_that_comes_first() {
    // The at-rules around the declarations, and the container conditions that then hold.
    let cases: [(&[&str], &[&str]); 12] = [
        (&["@container (width >= 6px)"], &["(width >= 6px)"]),
        (&["@container a (width >= 6px)"], &["a (width >= 6px)"]),
        (
            &["@container a not (width >= 6px)"],
            &["a not (width >= 6px)"],
        ),
        (&["@container a style(--x: y)"], &["a style(--x: y)"]),
        (
            &["@container a (width >= 5px)", "@container (width >= 6px)"],
            &["a (width >= 5px)", "(width >= 6px)"],
        ),
        (
            &["@container (width >= 5px)", "@container b (width >= 6px)"],
            &["(width >= 5px)", "b (width >= 6px)"],
        ),
        (
            &["@media (width >= 5px)", "@container b (width >= 6px)"],
            &["b (width >= 6px)"],
        ),
        (
            &["@container b (width >= 6px)", "@media (width >= 5px)"],
            &["b (width >= 6px)"],
        ),
        (&["@media screen and (width >= 5px)"], &[]),
        (&["@supports (display: grid)"], &[]),
        (&["@layer inner"], &[]),
        (
            &["@layer inner", "@container b (width >= 6px)"],
            &["b (width >= 6px)"],
        ),
    ];
    for (around, containers) in cases {
        let open = around.join("{");
        let close = "}".repeat(around.len());
        let css =
            format!(".cell{{{open}{{--a: blur(1px);filter: var(--a)}}{close}}}.next{{color:red}}");
        let file =
            crate::parse_stylesheet("bundle.css", css.clone(), &mut tree_sitter::Parser::new())
                .expect("css parse");
        let rules = parse_file(&file).model.rules;
        assert_eq!(rules.len(), 2, "{css}: {rules:#?}");
        let names: Vec<_> = rules[0]
            .declarations
            .iter()
            .map(|declaration| declaration.css_property.as_str())
            .collect();
        assert_eq!(names, ["--a", "filter"], "{css}");
        let held: Vec<_> = rules[0]
            .containers
            .iter()
            .map(|condition| condition.query.as_str())
            .collect();
        assert_eq!(held, containers, "{css}");
        assert_eq!(rules[1].selector, ".next", "{css}");
    }
}

#[test]
fn scope_starting_style_container_and_color_functions_preserve_limits() {
    let css = "@scope(:root:not([data-theme=light])) to ([data-theme=light]){.scoped{color:#334455}}\
            @starting-style{.dialog{opacity:0}}\
            @container card (width>=400px){.note{display:block}}\
            @supports (color:oklch(from red l c h)){.modern{color:oklch(from red l c h)}}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    assert!(!crate::syntax::has_structural_error(
        &file.src,
        file.tree.root_node()
    ));
    let table = parse_file(&file).model;
    for expected in ["@scope", "@starting-style"] {
        assert!(
            table.match_limits.iter().any(|l| l == expected),
            "missing expected limit {expected:?} in {:?}",
            table.match_limits
        );
    }
    // The container query is structured evidence instead of a blanket limit.
    assert!(!table.match_limits.iter().any(|l| l == "@container"));
    let note = table
        .rules
        .iter()
        .find(|r| r.selector == ".note")
        .expect(".note rule");
    assert_eq!(note.containers.len(), 1, "{note:#?}");
    let condition = &note.containers[0];
    assert_eq!(condition.name.as_deref(), Some("card"));
    assert_eq!(
        condition.min_width,
        Some(m::Length {
            value: 400.0,
            unit: m::LengthUnit::Px
        })
    );
    assert!(!condition.inline_size);
    assert!(condition.unsupported.is_empty(), "{condition:#?}");
    let modern = table
        .rules
        .iter()
        .find(|r| r.selector == ".modern")
        .expect(".modern rule");
    assert!(matches!(
        modern.declarations[0].longhands[0].value,
        m::StyleValue::Unresolved { .. }
    ));
}

/// CSS Nesting 1: a condition inside a style rule holds declarations of that rule, and what is
/// written after a nested rule comes after it.
#[test]
fn nested_rules_are_the_rules_they_stand_for_in_their_order() {
    let css = ".a{color:red;&:hover{@media (hover:hover){color:green}}\
               @layer x{color:navy}\
               .b &::after{color:blue;&:focus{color:teal}}color:black}.c{color:gray}";
    let file = crate::parse_stylesheet("dev.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    let rules: Vec<_> = table
        .rules
        .iter()
        .map(|rule| {
            let text = rule.declarations[0].from.text.trim_end_matches(';');
            let when = rule.when.len();
            (rule.selector.as_str(), text, when, rule.layer.as_deref())
        })
        .collect();
    assert_eq!(
        rules,
        [
            (".a", "color:red", 0, None),
            (".a:hover", "color:green", 1, None),
            (".a", "color:navy", 0, Some("x")),
            (".b .a::after", "color:blue", 0, None),
            (".a", "color:black", 0, None),
            (".c", "color:gray", 0, None),
        ]
    );
    assert!(table.rules.is_sorted_by_key(|rule| rule.source_order));
    assert!(table.match_limits.is_empty(), "{:?}", table.match_limits);
}

#[test]
fn empty_custom_property_values_do_not_mark_the_rule_as_a_parse_error() {
    let css = "*,:before,:after{--move-x: 0;--empty-a: ;--empty-b:;--scale-x: 1;--empty-final: }";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    let universal = table
        .rules
        .iter()
        .find(|r| r.selector == "*")
        .expect("universal rule");
    assert!(
        !universal
            .match_limits
            .iter()
            .any(|l| l == "css-parse-error"),
        "empty custom property values are valid CSS and must not taint sibling declarations: {universal:#?}"
    );
    assert!(
        universal
            .declarations
            .iter()
            .any(|declaration| declaration.css_property == "--move-x"),
        "{universal:#?}"
    );
}

#[test]
fn unparseable_rule_keeps_sibling_rules_and_marks_affected_rule_unknown() {
    let css = ".good{color:#123456}.bad{color:}.also{padding:8px}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    assert!(crate::syntax::has_structural_error(
        &file.src,
        file.tree.root_node()
    ));
    let table = parse_file(&file).model;
    let good = table
        .rules
        .iter()
        .find(|r| r.selector == ".good")
        .expect(".good");
    assert!(good.match_limits.is_empty());
    let bad = table
        .rules
        .iter()
        .find(|r| r.selector == ".bad")
        .expect(".bad");
    assert!(bad.match_limits.iter().any(|l| l == "css-parse-error"));
    assert!(matches!(
        bad.declarations[0].longhands[0].value,
        m::StyleValue::Unresolved { .. }
    ));
    let also = table
        .rules
        .iter()
        .find(|r| r.selector == ".also")
        .expect(".also");
    assert!(also.match_limits.is_empty());
}

#[test]
fn parse_time_invalid_drops_are_recorded_as_diagnostics() {
    let css = ".x{z-index:10px;width:120px}\n.y{flex-flow:row column;color:12px}";
    let file = crate::StylesheetFile::parse("bundle.css", css.to_owned()).expect("css");
    let table = parse_file(&file);
    // Every proven-invalid declaration is dropped from the cascade and recorded as a
    // diagnostic: the drop is correct per CSS Values 4 but never silent.
    let drops = &table.drops;
    assert_eq!(drops.len(), 3, "{drops:#?}");
    for drop in drops {
        assert_eq!(drop.code, crate::INVALID_CSS_DECLARATION_CODE);
        assert!(
            drop.message.contains("invalid at parse time"),
            "{}",
            drop.message
        );
        // The position is inside the message because a built or virtual sheet
        // is generally not a file of the model, where every structured
        // diagnostic location must name one.
        assert!(drop.message.starts_with("bundle.css:"), "{}", drop.message);
    }
    assert!(drops[0].message.contains("z-index: 10px"), "{drops:#?}");
    assert!(
        drops[1].message.contains("flex-flow: row column"),
        "{drops:#?}"
    );
    assert!(drops[2].message.contains("color: 12px"), "{drops:#?}");
    // The valid declarations survive; the invalid ones never enter the cascade.
    let width = table
        .model
        .rules
        .iter()
        .flat_map(|rule| rule.declarations.iter())
        .any(|declaration| declaration.css_property == "width");
    assert!(width, "{:#?}", table.model.rules);
    for dropped in ["z-index", "flex-flow", "color"] {
        assert!(
            !table
                .model
                .rules
                .iter()
                .flat_map(|rule| rule.declarations.iter())
                .any(|declaration| declaration.css_property == dropped),
            "{dropped} must not participate: {:#?}",
            table.model.rules
        );
    }
    // Unproven or valid values record no drop at all.
    let valid = crate::StylesheetFile::parse(
        "bundle.css",
        ".x{z-index:4;width:120px;overflow:var(--axis, none)}".to_owned(),
    )
    .expect("css");
    assert!(parse_file(&valid).drops.is_empty());
}

#[test]
fn unknown_property_names_drop_at_parse_time_while_valid_names_remain() {
    let css = ".x{WIDTH:40px;webkit-user-select:none;-moz-user-select:none;definitely-unknown-dui-property:1;-webkit-user-select:none;--fixture-custom:1;accent-color:red}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    let table = parse_file(&file).model;
    let rule = table.rules.iter().find(|r| r.selector == ".x").expect(".x");
    let names: Vec<&str> = rule
        .declarations
        .iter()
        .map(|declaration| declaration.css_property.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["width", "user-select", "--fixture-custom", "accent-color"],
        "{rule:#?}"
    );
}
