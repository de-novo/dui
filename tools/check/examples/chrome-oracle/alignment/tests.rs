use super::*;
use serde_json::json;

fn element(tag: &str) -> Element {
    Element {
        tag: tag.to_owned(),
        ..Element::default()
    }
}

fn with_text(tag: &str, text: &str) -> Element {
    Element {
        own_text: text.to_owned(),
        inner_text: text.to_owned(),
        ..element(tag)
    }
}

fn with_classes(tag: &str, classes: &[&str]) -> Element {
    Element {
        classes: classes.iter().map(|name| (*name).to_owned()).collect(),
        ..element(tag)
    }
}

fn with_attribute(element: Element, name: &str, value: &str) -> Element {
    Element {
        attributes: [(name.to_owned(), value.to_owned())].into(),
        ..element
    }
}

fn at(tag: &str, xpath: &str, depth: f64) -> Element {
    Element {
        xpath: Some(xpath.to_owned()),
        depth,
        ..element(tag)
    }
}

fn indices(alignment: &Alignment) -> Vec<(usize, usize)> {
    alignment
        .pairs
        .iter()
        .map(|pair| (pair.model_index, pair.chrome_index))
        .collect()
}

#[test]
fn oracle_only_nodes_do_not_shift_later_pairs() {
    let model = vec![
        with_classes("main", &["login-shell"]),
        with_text("label", "Email"),
        with_attribute(element("input"), "placeholder", "you@example.com"),
        Element {
            test_id: Some("submit".to_owned()),
            ..with_text("button", "Sign in")
        },
    ];
    let mut chrome = vec![with_classes("div", &["runtime-announcement"])];
    chrome.extend(model.iter().cloned());
    let aligned = align(&model, &chrome, Mode::Identity);
    assert_eq!(indices(&aligned), [(0, 1), (1, 2), (2, 3), (3, 4)]);
    assert_eq!(aligned.tag_mismatches().count(), 0);
    let ordered = align(&model, &chrome, Mode::Order);
    assert_eq!(ordered.tag_mismatches().count(), 4);
}

#[test]
fn xpaths_identify_elements_of_static_documents() {
    let model = [
        at("body", "/html[1]/body[1]", 0.),
        at("section", "/html[1]/body[1]/section[1]", 1.),
    ];
    let chrome = [
        at("body", "/html[1]/body[1]", 0.),
        at("div", "/html[1]/body[1]/div[1]", 1.),
        at("section", "/html[1]/body[1]/section[1]", 1.),
    ];
    let aligned = align(&model, &chrome, Mode::Identity);
    assert_eq!(indices(&aligned), [(0, 0), (1, 2)]);
}

#[test]
fn a_model_and_a_dump_align_through_their_extracted_identities() {
    let root = json!({"kind":"element", "tag":"body", "style":[], "children":[
        {"kind":"element", "tag":"main", "style":[],
         "props":{"className":{"kind":"literal", "value":"shell"}},
         "children":[
            {"kind":"element", "tag":"a", "style":[],
             "props":{"href":{"kind":"literal", "value":"/docs"}},
             "children":[{"kind":"text", "parts":[{"kind":"literal", "value":"Docs"}]}]},
        ]},
    ]});
    let chrome = json!({"elements":[
        {"index":0, "tag":"html", "xpath":"/html[1]", "rendered":true},
        {"index":1, "tag":"body", "xpath":"/html[1]/body[1]", "rendered":true, "text":{}},
        {"index":2, "tag":"script", "xpath":"/html[1]/body[1]/script[1]", "rendered":true, "text":{}},
        {"index":3, "tag":"main", "xpath":"/html[1]/body[1]/main[1]", "rendered":true,
         "classes":["shell"], "attributes":{"class":"shell"}, "text":{"own":"", "inner":"Docs"}},
        {"index":4, "tag":"a", "xpath":"/html[1]/body[1]/main[1]/a[1]", "rendered":true,
         "attributes":{"href":"/docs"}, "text":{"own":"Docs", "inner":"Docs"}},
    ]});
    let nodes = collect_model(&root);
    assert_eq!(
        nodes[2].xpath.as_deref(),
        Some("/html[1]/body[1]/main[1]/a[1]")
    );
    assert_eq!((nodes[2].parent, &nodes[1].children), (Some(1), &vec![2]));
    let elements = body_elements(&chrome, true);
    let aligned = align(
        &model_elements(&nodes.iter().collect::<Vec<_>>()),
        &chrome_elements(&elements),
        Mode::Identity,
    );
    assert_eq!(indices(&aligned), [(0, 0), (1, 2), (2, 3)]);
    let parents = chrome_parents(&chrome);
    let parent = |at: usize| parents.get(&chrome_identity(&chrome["elements"][at]));
    assert_eq!(
        parent(4).map(|element| &element["tag"]),
        Some(&json!("main"))
    );
    assert!(parent(0).is_none());
}

#[test]
fn ubiquitous_classes_alone_prove_no_identity() {
    let shared = ["flex", "items-center", "shrink-0"];
    let model = [
        with_classes("div", &shared),
        with_classes("button", &shared),
    ];
    let mut chrome = vec![Element {
        xpath: Some("/html[1]/body[1]/table[1]/tbody[1]/tr[1]/td[1]/div[1]".to_owned()),
        ..with_classes("div", &shared)
    }];
    chrome.extend((0..3).map(|_| with_classes("div", &shared)));
    chrome.extend(
        (0..4).map(|_| with_attribute(with_classes("button", &shared), "role", "checkbox")),
    );
    assert!(align(&model, &chrome, Mode::Identity).pairs.is_empty());
}
