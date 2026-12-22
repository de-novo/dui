//! Selector parsing.

use crate::cascade::selector::{
    parse_relative_selector, parse_selector, rule_targets_pseudo_element,
};
use crate::cascade::stylesheet::parse_file;
use dui_core::source_model as m;

#[test]
fn escaped_attribute_identifiers_preserve_the_sheet_and_following_rules() {
    for (selector, value) in [
        (r"span[data-tone=\#abc]", "#abc"),
        (r"[data-label^=\!notice]", "!notice"),
        (r"span[data-name=\23 abc]", "#abc"),
    ] {
        let css = format!("{selector}{{color:red}}.control{{display:block}}");
        let file = crate::StylesheetFile::parse("bundle.css", css).expect("stylesheet");
        let root = file.tree.root_node();
        assert!(
            !crate::syntax::has_structural_error(&file.src, root),
            "{selector}: {}",
            root.to_sexp()
        );
        let (ast, _, _) = parse_selector(selector);
        assert!(!ast.parse_error, "{selector}");
        assert_eq!(ast.compounds[0].attributes[0].value.as_deref(), Some(value));
        assert_eq!(parse_file(&file).model.rules.len(), 2);
    }
}

#[test]
fn escaped_id_selectors_keep_rule_structure_and_clean_ast() {
    for selector in [
        r"#\# .probe",
        r"#\31 23 .probe",
        r":is(*,#\#) .probe",
        r":where(#\#) .probe",
        r":not(#\#) .probe",
        r":has(#\#) .probe",
    ] {
        let css = format!("{selector}{{display:flex}}.after{{display:grid}}");
        let file = crate::StylesheetFile::parse("bundle.css", css).expect("stylesheet");
        assert!(
            !crate::syntax::has_structural_error(&file.src, file.tree.root_node()),
            "{selector}: {}",
            file.tree.root_node().to_sexp()
        );
        let table = parse_file(&file).model;
        assert_eq!(table.rules.len(), 2, "{selector}: {:#?}", table.rules);
        assert_eq!(table.rules[0].selector, selector);
        assert!(
            !table.rules[0].selector_ast.parse_error,
            "{selector}: {:?}",
            table.rules[0].selector_ast
        );
        assert!(
            !table.rules[0]
                .match_limits
                .iter()
                .any(|limit| limit == "css-parse-error"),
            "{selector}: {:?}",
            table.rules[0].match_limits
        );
        assert_eq!(table.rules[1].selector, ".after");
    }
}

#[test]
fn escaped_hex_ids_stay_inside_their_selector_compound() {
    let (ast, _, _) = parse_selector(r"#\31 23 .probe");
    assert!(!ast.parse_error, "{ast:?}");
    assert_eq!(ast.compounds.len(), 2, "{ast:?}");
    assert_eq!(ast.combinators, vec![m::CssCombinator::Descendant]);
    assert_eq!(ast.compounds[0].ids, vec!["123"]);
    assert_eq!(ast.compounds[1].classes, vec!["probe"]);

    let (ast, _, _) = parse_selector(r":is(#\31 23) .probe");
    assert!(!ast.parse_error, "{ast:?}");
    let nested = &ast.compounds[0].pseudo_classes[0].selectors[0];
    assert_eq!(nested.compounds.len(), 1, "{nested:?}");
    assert!(nested.combinators.is_empty(), "{nested:?}");
    assert_eq!(nested.compounds[0].ids, vec!["123"]);
}

#[test]
fn malformed_escaped_attribute_values_still_mark_the_sheet_incomplete() {
    for selector in [
        r"[data-tone==\#abc]",
        r"[data-tone=\#abc extra]",
        r"[data-tone=\#abc",
        r"[data-tone=\#abc;]",
        r"[data-tone=\#abc,]",
    ] {
        let css = format!("{selector}{{color:red}}");
        let file = crate::StylesheetFile::parse("invalid.css", css).expect("stylesheet");
        assert!(
            crate::syntax::has_structural_error(&file.src, file.tree.root_node()),
            "{selector}"
        );
    }
}

#[test]
fn selector_ast_preserves_escaped_tailwind_classes_and_combinators() {
    let (ast, specificity, _) =
        parse_selector(".dark .w-\\[700px\\]:hover > input[data-state^=\"on\" i]");
    assert!(!ast.parse_error, "{ast:?}");
    assert_eq!(ast.compounds.len(), 3);
    assert_eq!(
        ast.combinators,
        vec![m::CssCombinator::Descendant, m::CssCombinator::Child]
    );
    assert_eq!(ast.compounds[0].classes, vec!["dark"]);
    assert_eq!(ast.compounds[1].classes, vec!["w-[700px]"]);
    assert_eq!(ast.compounds[1].pseudo_classes[0].name, "hover");
    assert_eq!(ast.compounds[2].tag.as_deref(), Some("input"));
    assert_eq!(ast.compounds[2].attributes[0].name, "data-state");
    assert_eq!(
        ast.compounds[2].attributes[0].operator,
        Some(m::CssAttributeOperator::Prefix)
    );
    assert_eq!(ast.compounds[2].attributes[0].value.as_deref(), Some("on"));
    assert!(ast.compounds[2].attributes[0].case_insensitive);
    assert_eq!(specificity, [0, 4, 1]);
}

#[test]
fn has_arguments_parse_leading_relative_combinators() {
    for (source, expected) in [
        ("> .x", Some(m::CssCombinator::Child)),
        ("+ .x", Some(m::CssCombinator::AdjacentSibling)),
        ("~ .x", Some(m::CssCombinator::GeneralSibling)),
        (" .x", None),
    ] {
        let (ast, _, _) = parse_relative_selector(source);
        assert!(!ast.parse_error, "{source}: {ast:?}");
        assert_eq!(ast.relative_combinator, expected, "{source}");
        assert_eq!(ast.compounds.len(), 1, "{source}");
        assert!(ast.combinators.is_empty(), "{source}");
    }

    let (chain, _, _) = parse_relative_selector("+ .a > .b");
    assert!(!chain.parse_error, "{chain:?}");
    assert_eq!(
        chain.relative_combinator,
        Some(m::CssCombinator::AdjacentSibling)
    );
    assert_eq!(chain.combinators, vec![m::CssCombinator::Child]);

    let (chain, _, _) = parse_relative_selector("~ .a .b");
    assert!(!chain.parse_error, "{chain:?}");
    assert_eq!(
        chain.relative_combinator,
        Some(m::CssCombinator::GeneralSibling)
    );
    assert_eq!(chain.combinators, vec![m::CssCombinator::Descendant]);

    let (ordinary, _, _) = parse_selector("+ .x");
    assert!(ordinary.parse_error, "{ordinary:?}");
    assert_eq!(ordinary.relative_combinator, None);

    let (outer, _, _) = parse_selector(".a:has(+ .b)");
    let nested = &outer.compounds[0].pseudo_classes[0].selectors[0];
    assert!(!nested.parse_error, "{nested:?}");
    assert_eq!(
        nested.relative_combinator,
        Some(m::CssCombinator::AdjacentSibling)
    );
}

#[test]
fn selector_specificity_models_where_is_not_and_pseudo_elements() {
    assert_eq!(parse_selector(":where(#a.b) p").1, [0, 0, 1]);
    assert_eq!(parse_selector(":is(#a, .b) p").1, [1, 0, 1]);
    assert_eq!(parse_selector("li:not(.x)::before").1, [0, 1, 2]);
    let (_, _, limits) = parse_selector(":popover-open::backdrop");
    assert!(limits.is_empty(), "{limits:?}");
    let (_, _, limits) = parse_selector(".a:has(+ .b)");
    assert!(limits.contains(":has()"));
}

#[test]
fn sibling_combinators_are_data_and_explicit_match_limits() {
    let file = crate::parse_stylesheet(
        "bundle.css",
        ".a + .b { color: red; }\n.a ~ .b { color: blue; }\n".into(),
        &mut tree_sitter::Parser::new(),
    )
    .expect("css parse");
    let table = parse_file(&file).model;
    assert!(
        table
            .match_limits
            .contains(&"adjacent-sibling-combinator".to_string())
    );
    assert!(
        table
            .match_limits
            .contains(&"general-sibling-combinator".to_string())
    );
    assert_eq!(table.rules.len(), 2);
}

#[test]
fn escaped_custom_property_names_and_grid_line_lists_parse_cleanly() {
    let css = ":root{--width-1\\/2__tok:50%}\
            .box{width:var(--width-1\\/2__tok);grid-template-columns:[main-start sidebar-end] 1fr [main-end]}\
            .track::-webkit-slider-runnable-track{border:1px solid [object Object];cursor:pointer}";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    assert!(!crate::syntax::has_structural_error(
        &file.src,
        file.tree.root_node()
    ));
    let table = parse_file(&file).model;
    assert!(
        !table
            .match_limits
            .iter()
            .any(|l| l == "css-parse-error" || l == "selector-parse-error"),
        "unexpected parse limits: {:?}",
        table.match_limits
    );
    let root_rule = table
        .rules
        .iter()
        .find(|r| r.selector == ":root")
        .expect(":root rule");
    assert_eq!(root_rule.declarations[0].css_property, "--width-1\\/2__tok");
}

#[test]
fn escaped_attribute_in_functional_pseudo_classes_preserves_full_selector() {
    let css = "@layer ui.base{\
            :where([class^=ui-],[class*=\\ ui-]),\
            :where([class^=ui-],[class*=\\ ui-]):before,\
            :where([class^=ui-],[class*=\\ ui-]):after{box-sizing:border-box}\
        }";
    let file = crate::parse_stylesheet("bundle.css", css.into(), &mut tree_sitter::Parser::new())
        .expect("css parse");
    assert!(!crate::syntax::has_structural_error(
        &file.src,
        file.tree.root_node()
    ));
    let table = parse_file(&file).model;
    assert_eq!(table.rules.len(), 3, "{:#?}", table.rules);
    assert!(table.rules.iter().all(|r| !r.selector_ast.parse_error));
    assert!(
        table
            .rules
            .iter()
            .all(|r| r.layer.as_deref() == Some("ui.base"))
    );
    assert!(!rule_targets_pseudo_element(&table.rules[0]));
    assert!(rule_targets_pseudo_element(&table.rules[1]));
    assert!(rule_targets_pseudo_element(&table.rules[2]));
}
