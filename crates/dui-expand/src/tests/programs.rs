//! Pure functions and local programs.

use super::support::{
    binding, builtin, component, element, expand, expanded_text, location, model, number,
    program_text_model, root_component, text_literal,
};
use dui_core::source_model as sm;
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn pure_collection_and_number_predicates_evaluate() {
    let mut root_element = element("root@0", "div", vec![]);
    root_element["props"] = json!({
        "data-set-has": {"kind":"builtin","name":"setHas","arguments":[{"kind":"array","items":[{"kind":"literal","value":2}]},{"kind":"literal","value":2}]},
        "data-array-is-array": {"kind":"builtin","name":"array.isArray","arguments":[{"kind":"array","items":[]}]},
        "data-number-finite": {"kind":"builtin","name":"number.isFinite","arguments":[{"kind":"literal","value":4}]},
        "data-map-get": {"kind":"builtin","name":"get","arguments":[{"kind":"builtin","name":"map.create","arguments":[{"kind":"array","items":[{"kind":"array","items":[{"kind":"literal","value":"a"},{"kind":"literal","value":2}]}]}]},{"kind":"literal","value":"a"}]},
        "data-map-has": {"kind":"builtin","name":"setHas","arguments":[{"kind":"builtin","name":"map.create","arguments":[]},{"kind":"literal","value":"a"}]}
    });
    let source = model(vec![component("root", root_element, vec![])]);
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    for (key, value) in [
        ("data-set-has", json!(true)),
        ("data-array-is-array", json!(true)),
        ("data-number-finite", json!(true)),
        ("data-map-get", json!(2.0)),
        ("data-map-has", json!(false)),
    ] {
        assert_eq!(
            root.props.get(key),
            Some(&sm::Expr::Literal { value }),
            "{key}"
        );
    }
}

#[test]
fn pure_label_nullish_choice_does_not_evaluate_unproven_fallback() {
    let index = |object: sm::Expr, key: &str| sm::Expr::Index {
        object: Box::new(object),
        key: Box::new(text_literal(key)),
    };
    let detail = sm::Expr::Binary {
        operator: "??".into(),
        left: Box::new(index(binding("run"), "branch")),
        right: Box::new(sm::Expr::Opaque {
            text: "runtimeOnlyVersion(run.version)".into(),
            reads: vec![],
        }),
    };
    let label = sm::Expr::Conditional {
        condition: Box::new(binding("detail")),
        consequent: Box::new(sm::Expr::Binary {
            operator: "+".into(),
            left: Box::new(sm::Expr::Binary {
                operator: "+".into(),
                left: Box::new(index(binding("run"), "project")),
                right: Box::new(text_literal(" · ")),
            }),
            right: Box::new(binding("detail")),
        }),
        alternate: Box::new(index(binding("run"), "project")),
    };
    let function = sm::Expr::Function {
        parameters: vec![sm::BindingPattern::Identifier { name: "run".into() }],
        body: Box::new(sm::Expr::Program {
            statements: vec![
                sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier {
                        name: "detail".into(),
                    },
                    value: Some(detail),
                    mutable: false,
                },
                sm::ProgramStatement::Return { value: Some(label) },
            ],
        }),
    };
    let call = sm::Expr::Call {
        callee: Box::new(function),
        arguments: vec![sm::Expr::Literal {
            value: json!({
                "project":"example/project",
                "branch":"stable branch",
                "version":"★ runtime-only decoration"
            }),
        }],
    };
    let source = program_text_model(call);
    sm::validate(&source).expect("valid pure label model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    assert!(
        expanded_text(&expanded)
            .contains(r#""kind":"literal","value":"example/project · stable branch""#),
        "{}",
        expanded_text(&expanded)
    );
}

#[test]
fn invoke_renders_scalar_pure_function_results() {
    let invoke = json!({
        "kind":"invoke",
        "id":"root@0",
        "callee":{"kind":"function","parameters":[{"kind":"identifier","name":"value"}],"body":{"kind":"binary","operator":"+","left":{"kind":"binding","name":"value"},"right":{"kind":"literal","value":" cells"}}},
        "arguments":[{"kind":"literal","value":2}],
        "location":location(),
    });
    let source = model(vec![component("root", invoke, vec![])]);
    sm::validate(&source).expect("valid invoke model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    assert!(
        expanded_text(&expanded).contains(r#""kind":"literal","value":"2 cells""#),
        "{}",
        expanded_text(&expanded)
    );
}

#[test]
fn local_programs_iterate_live_queues_and_mutate_only_local_collections() {
    let program = sm::Expr::Program {
        statements: vec![
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier {
                    name: "queue".into(),
                },
                value: Some(sm::Expr::Array {
                    items: vec![number(1.0), number(1.0)],
                }),
                mutable: false,
            },
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier { name: "out".into() },
                value: Some(sm::Expr::Array { items: vec![] }),
                mutable: false,
            },
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier {
                    name: "seen".into(),
                },
                value: Some(builtin("set", vec![])),
                mutable: false,
            },
            sm::ProgramStatement::ForOf {
                pattern: sm::BindingPattern::Identifier {
                    name: "item".into(),
                },
                source: binding("queue"),
                body: vec![
                    sm::ProgramStatement::If {
                        condition: builtin("setHas", vec![binding("seen"), binding("item")]),
                        consequent: vec![sm::ProgramStatement::Continue],
                        alternate: vec![],
                    },
                    sm::ProgramStatement::SetAdd {
                        target: binding("seen"),
                        value: binding("item"),
                    },
                    sm::ProgramStatement::Push {
                        target: binding("out"),
                        values: vec![binding("item")],
                    },
                    sm::ProgramStatement::If {
                        condition: sm::Expr::Binary {
                            operator: "<".into(),
                            left: Box::new(binding("item")),
                            right: Box::new(number(3.0)),
                        },
                        consequent: vec![sm::ProgramStatement::Push {
                            target: binding("queue"),
                            values: vec![sm::Expr::Binary {
                                operator: "+".into(),
                                left: Box::new(binding("item")),
                                right: Box::new(number(1.0)),
                            }],
                        }],
                        alternate: vec![],
                    },
                ],
            },
            sm::ProgramStatement::Return {
                value: Some(builtin("join", vec![binding("out"), text_literal("-")])),
            },
        ],
    };
    let source = program_text_model(program);
    sm::validate(&source).expect("valid program model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    assert!(
        expanded_text(&expanded).contains(r#""kind":"literal","value":"1-2-3""#),
        "{}",
        expanded_text(&expanded)
    );
}

#[test]
fn local_program_classic_for_loops_evaluate_with_bounded_updates() {
    let assign = |name: &str, value: sm::Expr| sm::ProgramStatement::Assign {
        name: name.into(),
        value,
    };
    let plus = |left: sm::Expr, right: sm::Expr| sm::Expr::Binary {
        operator: "+".into(),
        left: Box::new(left),
        right: Box::new(right),
    };
    let program = sm::Expr::Program {
        statements: vec![
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier {
                    name: "total".into(),
                },
                value: Some(number(0.0)),
                mutable: true,
            },
            sm::ProgramStatement::For {
                init: vec![sm::ProgramStatement::Declare {
                    pattern: sm::BindingPattern::Identifier { name: "i".into() },
                    value: Some(number(0.0)),
                    mutable: true,
                }],
                condition: Some(sm::Expr::Binary {
                    operator: "<".into(),
                    left: Box::new(binding("i")),
                    right: Box::new(number(4.0)),
                }),
                update: vec![assign("i", plus(binding("i"), number(1.0)))],
                body: vec![assign("total", plus(binding("total"), binding("i")))],
            },
            sm::ProgramStatement::Return {
                value: Some(binding("total")),
            },
        ],
    };
    let source = program_text_model(program);
    sm::validate(&source).expect("valid classic-for model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    assert!(
        expanded_text(&expanded).contains(r#""kind":"literal","value":"6""#),
        "{}",
        expanded_text(&expanded)
    );
}

#[test]
fn string_length_is_a_bounded_member_read() {
    let length = json!({
        "kind":"index",
        "object":{"kind":"literal","value":"item:"},
        "key":{"kind":"literal","value":"length"}
    });
    let mut root_element = element("root@0", "div", vec![]);
    root_element["props"] = json!({
        "data-length": length,
        "data-slice": {
            "kind":"builtin",
            "name":"slice",
            "arguments":[
                {"kind":"literal","value":"item:target"},
                {"kind":"index","object":{"kind":"literal","value":"item:"},"key":{"kind":"literal","value":"length"}}
            ]
        }
    });
    let source = model(vec![component("root", root_element, vec![])]);
    sm::validate(&source).expect("valid string length model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        root.props.get("data-length"),
        Some(&sm::Expr::Literal { value: json!(5.0) })
    );
    assert_eq!(
        root.props.get("data-slice"),
        Some(&sm::Expr::Literal {
            value: json!("target")
        })
    );
}

#[test]
fn unary_minus_preserves_infinity_for_bounded_intermediate_values() {
    let negative_infinity = json!({
        "kind":"unary",
        "operator":"-",
        "value":{"kind":"builtin","name":"infinity","arguments":[]}
    });
    let mut root_element = element("root@0", "div", vec![]);
    root_element["props"] = json!({
        "data-sign": {
            "kind":"conditional",
            "condition":{
                "kind":"binary",
                "operator":"<",
                "left":negative_infinity,
                "right":{"kind":"literal","value":0}
            },
            "consequent":{"kind":"literal","value":"negative"},
            "alternate":{"kind":"literal","value":"other"}
        }
    });
    let source = model(vec![component("root", root_element, vec![])]);
    sm::validate(&source).expect("valid unary model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        root.props.get("data-sign"),
        Some(&sm::Expr::Literal {
            value: json!("negative")
        })
    );
}

#[test]
fn math_extrema_accept_infinity_sentinels() {
    let negative_infinity = json!({
        "kind":"unary",
        "operator":"-",
        "value":{"kind":"builtin","name":"infinity","arguments":[]}
    });
    let mut root_element = element("root@0", "div", vec![]);
    root_element["props"] = json!({
        "data-max": {
            "kind":"builtin",
            "name":"math.max",
            "arguments":[negative_infinity,{"kind":"literal","value":4}]
        },
        "data-min": {
            "kind":"builtin",
            "name":"math.min",
            "arguments":[{"kind":"builtin","name":"infinity","arguments":[]},{"kind":"literal","value":4}]
        }
    });
    let source = model(vec![component("root", root_element, vec![])]);
    sm::validate(&source).expect("valid math extrema model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    let sm::Node::Element(root) = &root_component(&expanded.model).root else {
        panic!("root must be an element")
    };
    assert_eq!(
        root.props.get("data-max"),
        Some(&sm::Expr::Literal { value: json!(4.0) })
    );
    assert_eq!(
        root.props.get("data-min"),
        Some(&sm::Expr::Literal { value: json!(4.0) })
    );
}

#[test]
fn local_program_mutation_of_inputs_stays_unproven() {
    let call = sm::Expr::Call {
        callee: Box::new(sm::Expr::Function {
            parameters: vec![sm::BindingPattern::Identifier {
                name: "items".into(),
            }],
            body: Box::new(sm::Expr::Program {
                statements: vec![
                    sm::ProgramStatement::Push {
                        target: binding("items"),
                        values: vec![number(2.0)],
                    },
                    sm::ProgramStatement::Return {
                        value: Some(text_literal("mutated")),
                    },
                ],
            }),
        }),
        arguments: vec![sm::Expr::Slot {
            slot: "root.items".into(),
            path: vec![],
        }],
    };
    let source = program_text_model(call);
    sm::validate(&source).expect("valid escape model");
    let mut slots = BTreeMap::new();
    slots.insert("root.items".to_owned(), json!([1]));
    let expanded = expand(&source, slots).expect("expansion");
    assert!(!expanded_text(&expanded).contains("mutated"));
    assert_eq!(expanded.report.placeholders, 1);
}

#[test]
fn local_program_loops_are_step_bounded_and_deterministic() {
    let program = sm::Expr::Program {
        statements: vec![
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier {
                    name: "queue".into(),
                },
                value: Some(sm::Expr::Array {
                    items: vec![number(1.0)],
                }),
                mutable: false,
            },
            sm::ProgramStatement::ForOf {
                pattern: sm::BindingPattern::Identifier {
                    name: "item".into(),
                },
                source: binding("queue"),
                body: vec![sm::ProgramStatement::Push {
                    target: binding("queue"),
                    values: vec![binding("item")],
                }],
            },
            sm::ProgramStatement::Return {
                value: Some(text_literal("done")),
            },
        ],
    };
    let source = program_text_model(program.clone());
    sm::validate(&source).expect("valid bounded model");
    let first = expand(&source, BTreeMap::new()).expect("first expansion");
    let second = expand(&source, BTreeMap::new()).expect("second expansion");
    assert_eq!(first.report.placeholders, 1);
    assert_eq!(second.report.placeholders, 1);
    assert_eq!(
        serde_json::to_string(&first.model).expect("first json"),
        serde_json::to_string(&second.model).expect("second json")
    );
}

#[test]
fn local_program_callbacks_observe_live_captured_map_mutation() {
    let xy = |x: f64, y: f64| {
        let mut properties = BTreeMap::new();
        properties.insert("x".to_owned(), number(x));
        properties.insert("y".to_owned(), number(y));
        sm::Expr::Object { properties }
    };
    let get = |target: sm::Expr, key: sm::Expr| builtin("get", vec![target, key]);
    let index_x = |value: sm::Expr| sm::Expr::Index {
        object: Box::new(value),
        key: Box::new(text_literal("x")),
    };
    let pair = |key: &str, value: sm::Expr| sm::Expr::Array {
        items: vec![text_literal(key), value],
    };
    let callback_body = sm::Expr::Program {
        statements: vec![
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier {
                    name: "offset".into(),
                },
                value: Some(get(binding("offsets"), binding("id"))),
                mutable: false,
            },
            sm::ProgramStatement::ForOf {
                pattern: sm::BindingPattern::Identifier {
                    name: "child".into(),
                },
                source: get(binding("children"), binding("id")),
                body: vec![
                    sm::ProgramStatement::Declare {
                        pattern: sm::BindingPattern::Identifier {
                            name: "local".into(),
                        },
                        value: Some(get(binding("offsets"), binding("child"))),
                        mutable: false,
                    },
                    sm::ProgramStatement::MapSet {
                        target: binding("offsets"),
                        key: binding("child"),
                        value: {
                            let mut properties = BTreeMap::new();
                            properties.insert(
                                "x".to_owned(),
                                sm::Expr::Binary {
                                    operator: "+".into(),
                                    left: Box::new(index_x(binding("offset"))),
                                    right: Box::new(index_x(binding("local"))),
                                },
                            );
                            properties.insert(
                                "y".to_owned(),
                                sm::Expr::Binary {
                                    operator: "+".into(),
                                    left: Box::new(index_x(binding("offset"))),
                                    right: Box::new(index_x(binding("local"))),
                                },
                            );
                            sm::Expr::Object { properties }
                        },
                    },
                ],
            },
            sm::ProgramStatement::Return {
                value: Some(index_x(get(binding("offsets"), binding("id")))),
            },
        ],
    };
    let program = sm::Expr::Program {
        statements: vec![
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier {
                    name: "offsets".into(),
                },
                value: Some(builtin("map.create", vec![])),
                mutable: false,
            },
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier {
                    name: "children".into(),
                },
                value: Some(builtin(
                    "map.create",
                    vec![sm::Expr::Array {
                        items: vec![
                            pair(
                                "a",
                                sm::Expr::Array {
                                    items: vec![text_literal("b")],
                                },
                            ),
                            pair("b", sm::Expr::Array { items: vec![] }),
                        ],
                    }],
                )),
                mutable: false,
            },
            sm::ProgramStatement::MapSet {
                target: binding("offsets"),
                key: text_literal("a"),
                value: xy(1.0, 1.0),
            },
            sm::ProgramStatement::MapSet {
                target: binding("offsets"),
                key: text_literal("b"),
                value: xy(2.0, 2.0),
            },
            sm::ProgramStatement::Declare {
                pattern: sm::BindingPattern::Identifier {
                    name: "nodes".into(),
                },
                value: Some(builtin(
                    "map",
                    vec![
                        sm::Expr::Array {
                            items: vec![text_literal("a"), text_literal("b")],
                        },
                        sm::Expr::Function {
                            parameters: vec![sm::BindingPattern::Identifier { name: "id".into() }],
                            body: Box::new(callback_body),
                        },
                    ],
                )),
                mutable: false,
            },
            sm::ProgramStatement::Return {
                value: Some(builtin("join", vec![binding("nodes"), text_literal(",")])),
            },
        ],
    };
    let source = program_text_model(program);
    sm::validate(&source).expect("valid capture model");
    let expanded = expand(&source, BTreeMap::new()).expect("expansion");
    assert!(
        expanded_text(&expanded).contains(r#""kind":"literal","value":"1,3""#),
        "{}",
        expanded_text(&expanded)
    );
}
