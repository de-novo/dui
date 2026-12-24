use crate::cascade::{CascadeChange, ElementNames, SheetRules};
use std::collections::BTreeSet;

/// The selectors that the change from `before` to `after` is about, or nothing for all.
fn changed(before: &str, after: &str) -> Option<Vec<String>> {
    let read = |css: &str| SheetRules::read(css).expect("css");
    let (before, after) = (read(before), read(after));
    match before.change(&after) {
        CascadeChange::Everything => None,
        CascadeChange::Rules(rules) => {
            Some(rules.iter().map(|rule| rule.selector.clone()).collect())
        }
    }
}

const SHEET: &str = ".a{color:red}\n.b{color:green}\n@media (min-width:9px){.c{margin:1px}}";

#[test]
fn a_new_class_is_the_only_change_wherever_it_stands() {
    let with = |new: &str| SHEET.replace(".b{", &format!("{new}\n.b{{"));
    assert_eq!(changed(SHEET, SHEET), Some(vec![]));
    assert_eq!(
        changed(SHEET, &with(".new{color:blue}")),
        Some(vec![".new".to_owned()])
    );
    assert_eq!(
        changed(&with(".old{color:blue}"), &with(".new{color:blue}")),
        Some(vec![".old".to_owned(), ".new".to_owned()])
    );
}

#[test]
fn a_rule_with_another_value_condition_or_importance_is_a_change() {
    for (from, to, selector) in [
        ("color:red", "color:blue", ".a"),
        ("color:red", "color:red!important", ".a"),
        ("min-width:9px", "min-width:8px", ".c"),
        ("margin:1px", "margin:2px", ".c"),
    ] {
        let rules = changed(SHEET, &SHEET.replace(from, to)).expect("single rules");
        assert!(!rules.is_empty(), "{to}");
        assert!(rules.iter().all(|rule| rule == selector), "{to}: {rules:?}");
    }
}

#[test]
fn what_no_selector_limits_may_change_everything() {
    let all = |before: &str, after: &str| changed(before, after).is_none();
    assert!(
        all(
            ".a{color:red}.b{color:green}",
            ".b{color:green}.a{color:red}"
        ),
        "another order"
    );
    assert!(all(":root{--x:1px}", ":root{--x:2px}"), "a variable");
    assert!(all(SHEET, &format!("@layer base;{SHEET}")), "a layer");
    let property = "@property --x{syntax:'<length>';inherits:false;initial-value:1px}";
    assert!(all(SHEET, &format!("{property}{SHEET}")), "a registration");
    let font = "@font-face{font-family:F;src:url(f.woff2)}";
    assert!(all(SHEET, &format!("{font}{SHEET}")), "a font");
    let inside = |css: &str| format!("@layer base{{{css}{SHEET}}}");
    assert!(all(&inside(""), &inside(font)), "a font in a layer");
    let frames = "@keyframes k{from{left:0}to{left:9px}}";
    let slower = frames.replace("9px", "8px");
    assert!(all(frames, &slower), "keyframes");
}

#[test]
fn a_rule_reaches_a_document_that_has_an_element_for_each_of_its_parts() {
    let elements = BTreeSet::from([
        ElementNames::new("html", None, "dark"),
        ElementNames::new("DIV", Some("app"), "card  wide"),
        ElementNames::new("svg", None, "icon"),
    ]);
    for (selector, expected) in [
        ("*", true),
        (".card", true),
        (".card.wide", true),
        (".card.icon", false),
        (".dark .card:hover", true),
        (".light .card", false),
        ("div#app > .icon", true),
        ("p", false),
        (".card:not(.wide)", true),
        ("[hidden]", true),
        (":is(.nothing) .card", true),
    ] {
        let rule = SheetRules::read(&format!("{selector}{{color:red}}")).expect("css");
        let empty = SheetRules::read("").expect("css");
        assert_eq!(
            empty.change(&rule).may_reach(&elements),
            expected,
            "{selector}"
        );
    }
}

#[test]
fn only_a_property_that_can_move_a_box_moves_one() {
    let moves = |before: &str, after: &str| {
        let read = |css: &str| SheetRules::read(css).expect("css");
        read(before).change(&read(after)).may_move()
    };
    assert!(!moves(".a{color:red}", ".a{color:blue}"));
    assert!(!moves(".a{background-color:red}", ""));
    assert!(moves(".a{width:1px}", ".a{width:2px}"));
    assert!(moves(".a{font:12px serif}", ".a{color:red}"));
    assert!(moves(":root{--x:red}", ":root{--x:blue}"));
}

#[test]
fn a_change_fetches_the_same_files_unless_it_names_others() {
    let sheet = "@font-face{font-family:x;src:url(x.woff2)}\n.a{background:url(a.png)}";
    let same = |after: &str| {
        let read = |css: &str| SheetRules::read(css).expect("css");
        read(sheet).fetches_the_same(&read(after))
    };
    assert!(same(&format!(
        "{sheet}\n@layer b;\n.b{{color:red;background:url(a.png)}}"
    )));
    for (from, to) in [
        ("a.png", "b.png"),
        ("url(a.png)", "URL(b.png)"),
        ("url(a.png)", "image-set(\"b.png\" 1x)"),
        ("family:x", "family:y"),
    ] {
        assert!(!same(&sheet.replace(from, to)), "{to}");
    }
}
