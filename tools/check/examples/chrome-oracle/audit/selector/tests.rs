use super::*;
use crate::alignment::collect_model;
use serde_json::json;

fn element(tag: &str, props: Value, children: Value) -> Value {
    json!({"kind":"element", "tag":tag, "style":[], "props":props, "children":children})
}

fn literal(value: &str) -> Value {
    json!({"kind":"literal", "value":value})
}

fn selector(compounds: Value, combinators: Value) -> Value {
    json!({"compounds":compounds, "combinators":combinators})
}

/// main(0) > [a.x(1), svg(2) > foreignObject(3) > p(4), a#last(5)]
fn page() -> Value {
    element(
        "main",
        json!({"className":literal("shell wide"), "onClick":literal("go")}),
        json!([
            element("a", json!({"class":literal("x"), "href":literal("/en-US/docs")}), json!([])),
            element("svg", json!({}), json!([
                element("foreignObject", json!({}), json!([element("p", json!({}), json!([]))])),
            ])),
            {"kind":"text"},
            element("a", json!({"id":literal("last"), "tabIndex":literal("0")}), json!([])),
        ]),
    )
}

fn selected(selector: &Value) -> Vec<usize> {
    let page = page();
    let nodes = collect_model(&page);
    let screen = Screen::new(&Value::Null, &Value::Null, &nodes);
    let matcher = Matcher {
        screen: &screen,
        rules: &[],
    };
    (0..nodes.len())
        .filter(|node| matcher.selects(selector, *node))
        .collect()
}

#[test]
fn combinators_walk_the_element_tree() {
    let pair = |combinator: &str, left: Value, right: Value| {
        selected(&selector(json!([left, right]), json!([combinator])))
    };
    let (main, link) = (json!({"tag":"MAIN"}), json!({"tag":"a"}));
    assert_eq!(pair("child", main.clone(), link.clone()), [1, 5]);
    assert_eq!(pair("child", main.clone(), json!({"tag":"p"})), [0; 0]);
    assert_eq!(pair("descendant", main.clone(), json!({"tag":"p"})), [4]);
    assert_eq!(pair("adjacent-sibling", link.clone(), json!({})), [2]);
    assert_eq!(pair("general-sibling", link, json!({})), [2, 5]);
    assert_eq!(pair("column", main, json!({})), [0; 0]);
}

#[test]
fn compounds_read_classes_attributes_and_namespaces() {
    let one = |compound: Value| selected(&selector(json!([compound]), json!([])));
    assert_eq!(one(json!({"classes":["shell", "wide"]})), [0]);
    assert_eq!(one(json!({"ids":["last"]})), [5]);
    assert_eq!(one(json!({"namespace":HTML})), [0, 1, 4, 5]);
    assert_eq!(one(json!({"namespace":SVG})), [2, 3]);
    assert_eq!(one(json!({"attributes":[{"name":"onclick"}]})), [0; 0]);
    assert_eq!(one(json!({"attributes":[{"name":"tabindex"}]})), [5]);
    assert_eq!(
        one(json!({"pseudoClasses":[{"name":"before", "element":true}]})),
        [0; 0]
    );
    for (operator, value, matches) in [
        ("equals", "/en-US/docs", true),
        ("prefix", "/en", true),
        ("prefix", "", false),
        ("suffix", "docs", true),
        ("substring", "us", false),
        ("dash-match", "/en", true),
        ("dash-match", "/e", false),
        ("other", "/en", false),
    ] {
        let attribute = json!({"name":"HREF", "operator":operator, "value":value});
        let expected: &[usize] = if matches { &[1] } else { &[] };
        assert_eq!(
            one(json!({"attributes":[attribute]})),
            expected,
            "{operator} {value}"
        );
    }
    let folded =
        json!({"name":"href", "operator":"substring", "value":"US", "caseInsensitive":true});
    assert_eq!(one(json!({"attributes":[folded]})), [1]);
    let word = json!({"name":"class", "operator":"includes", "value":"wide"});
    assert_eq!(one(json!({"attributes":[word]})), [0]);
}

#[test]
fn structural_pseudo_classes_count_siblings() {
    let one = |pseudo: Value| selected(&selector(json!([{"pseudoClasses":[pseudo]}]), json!([])));
    for (name, expected) in [
        ("root", &[0][..]),
        ("first-child", &[1, 3, 4]),
        ("last-child", &[0, 3, 4, 5]),
        ("only-child", &[3, 4]),
        ("first-of-type", &[1, 2, 3, 4]),
        ("last-of-type", &[0, 2, 3, 4, 5]),
        ("only-of-type", &[2, 3, 4]),
        ("empty", &[1, 4, 5]),
        ("hover", &[]),
    ] {
        assert_eq!(one(json!({"name":name})), expected, "{name}");
    }
    assert_eq!(one(json!({"name":"nth-last-child", "argument":"3"})), [1]);
    assert_eq!(one(json!({"name":"nth-of-type", "argument":"2"})), [5]);
    assert_eq!(one(json!({"name":"nth-last-of-type", "argument":"2"})), [1]);
    let link = selector(json!([{"tag":"a"}]), json!([]));
    assert_eq!(one(json!({"name":"is", "selectors":[link]})), [1, 5]);
    assert_eq!(one(json!({"name":"not", "selectors":[link]})), [0, 2, 3, 4]);
}

#[test]
fn has_looks_at_children_followers_and_descendants() {
    let has = |compounds: Value, combinators: Value| {
        let pseudo = json!({"name":"has", "selectors":[selector(compounds, combinators)]});
        selected(&selector(json!([{"pseudoClasses":[pseudo]}]), json!([])))
    };
    let paragraph = json!([{"tag":"p"}]);
    assert_eq!(has(paragraph.clone(), json!([])), [0, 2, 3]);
    assert_eq!(has(paragraph.clone(), json!(["descendant"])), [0, 2, 3]);
    assert_eq!(has(paragraph, json!(["child"])), [3]);
    let last = json!([{"ids":["last"]}]);
    assert_eq!(has(last.clone(), json!(["adjacent-sibling"])), [2]);
    assert_eq!(has(last, json!(["general-sibling"])), [1, 2]);
}

#[test]
fn nth_arguments_select_positions() {
    let positions = |argument: &str| -> Vec<usize> {
        (1..=7)
            .filter(|index| nth(&json!(argument), *index))
            .collect()
    };
    for (argument, expected) in [
        ("odd", &[1, 3, 5, 7][..]),
        ("even", &[2, 4, 6]),
        ("+3", &[3]),
        ("3n + 1", &[1, 4, 7]),
        ("-n+2", &[1, 2]),
        ("n", &[1, 2, 3, 4, 5, 6, 7]),
        ("0n+5", &[5]),
        ("-1n", &[]),
        ("", &[]),
        ("x", &[]),
    ] {
        assert_eq!(positions(argument), expected, "{argument}");
    }
}
