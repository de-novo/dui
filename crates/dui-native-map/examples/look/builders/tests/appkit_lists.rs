use super::*;

// The final color and typography passes insert inactive variants and line
// heights after building the list. Match the original entries in their order.
fn compare(actual: &F, recorded: &F) {
    match actual {
        F::Record(fields) => {
            for (key, v) in fields {
                if key == "when" {
                    let mut expected = recorded.at(key).items().iter().peekable();
                    for entry in v.items() {
                        while expected
                            .peek()
                            .is_some_and(|next| next.at("if") != entry.at("if"))
                        {
                            let extra = expected.next().expect("extra rule");
                            assert!(extra.at("if").items().contains(&text("inactive")));
                        }
                        compare(entry, expected.next().expect("expected variant"));
                    }
                    assert!(
                        expected.all(|entry| entry.at("if").items().contains(&text("inactive")))
                    );
                } else {
                    compare(v, recorded.at(key));
                }
            }
            for (key, _) in recorded.pairs() {
                assert!(
                    actual.field(key).is_some()
                        || key == "lineHeight"
                        || key == "when"
                            && recorded
                                .at(key)
                                .items()
                                .iter()
                                .all(|entry| entry.at("if").items().contains(&text("inactive"))),
                    "{key}: {actual:?}"
                );
            }
        }
        F::List(items) => {
            assert_eq!(items.len(), recorded.items().len());
            for (item, expected) in items.iter().zip(recorded.items()) {
                compare(item, expected);
            }
        }
        F::Null | F::Text(_) | F::Number(_) | F::Bool(_) => assert_eq!(actual, recorded),
    }
}

#[test]
fn list_sections_badges_and_row_separators_match_recorded_controls() {
    let load = |name: &str| -> F {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rules/controls")
            .join(name);
        serde_json::from_slice(&std::fs::read(path).expect("read AppKit records"))
            .expect("decode AppKit records")
    };
    let mut f = Recorded {
        cases: load("measured/appkit.v1.json").at("cases").clone(),
        tokens: RefCell::default(),
    };
    let table = load("appkit.v1.json");
    for kind in ["list", "list-section", "list-row"] {
        let look = appkit::build(&f, kind).expect("measured list");
        compare(&look, table.at("controls").at(kind));
    }
    let tokens = f.tokens.borrow();
    for name in ["sidebarListInkOver", "sidebarListInkOverInactive"] {
        assert_eq!(tokens.get(name), Some(table.at("colors").at(name)));
    }
    drop(tokens);
    f.cases.assign("list.sidebar-headers", None);
    assert_eq!(
        appkit::build(&f, "list-section").expect_err("missing headers"),
        "no measured case list.sidebar-headers"
    );
}
