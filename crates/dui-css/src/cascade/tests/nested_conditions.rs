//! Declarations in conditions that are written inside a style rule.

use crate::cascade::stylesheet::parse_file;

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
    // The last one is an empty value, which a condition with a comparison lost as well.
    let values = ["blur(1px)", "0 ", "b", " "];
    for ((around, containers), value) in cases
        .into_iter()
        .flat_map(|case| values.map(|value| (case, value)))
    {
        let open = around.join("{");
        let close = "}".repeat(around.len());
        let css = format!(".cell{{{open}{{--a:{value};filter: var(--a)}}{close}.next{{color:red}}");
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
