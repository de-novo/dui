//! An orders screen with a drawer, a header slot and two lists, for the tests of cards.

use serde_json::{Value, json};

/// A state, a prop of nodes, lists with and without a schema, and an unknown prop.
fn fixture_slots(loc: &Value) -> Value {
    json!([
        {
            "id": "slot:isOpen",
            "name": "isOpen",
            "kind": "local",
            "type": {"kind": "boolean"},
            "initial": {"kind": "literal", "value": false},
            "origin": "syntax",
            "location": loc
        },
        {
            "id": "slot:header",
            "name": "header",
            "kind": "prop",
            "type": {"kind": "node"},
            "origin": "syntax",
            "location": loc
        },
        {
            "id": "slot:orders",
            "name": "orders",
            "kind": "prop",
            "type": {"kind": "array", "item": {"kind": "object", "schema": "schema:OrderRow"}},
            "origin": "syntax",
            "location": loc
        },
        {
            "id": "slot:opaqueItems",
            "name": "opaqueItems",
            "kind": "prop",
            "type": {"kind": "array", "item": {"kind": "unknown", "text": "UnknownRow"}},
            "origin": "syntax",
            "location": loc
        },
        {
            "id": "slot:unproven",
            "name": "unproven",
            "kind": "prop",
            "type": {"kind": "unknown", "text": "Mystery"},
            "origin": "syntax",
            "location": loc
        }
    ])
}

/// Text that shows only while the drawer is open.
fn drawer_branch(loc: &Value) -> Value {
    json!({
        "kind": "branch",
        "id": "branch:drawer",
        "on": {"kind": "slot", "slot": "slot:isOpen"},
        "location": loc,
        "arms": [
            {
                "when": {"truthy": true},
                "children": [{
                    "kind": "element",
                    "id": "el:drawer",
                    "tag": "div",
                    "role": "container",
                    "location": loc,
                    "style": [
                        {"property": "height", "value": {"kind": "length", "value": 64, "unit": "px"}, "from": {"syntax": "inline", "text": "t", "location": loc}}
                    ],
                    "children": [{
                        "kind": "text",
                        "id": "txt:drawer",
                        "parts": [{"kind": "literal", "value": "Drawer open"}],
                        "location": loc
                    }]
                }]
            },
            {"when": "otherwise", "children": []}
        ]
    })
}

/// One row for each order.
fn orders_list(loc: &Value) -> Value {
    json!([{
        "kind": "list",
        "id": "list:orders",
        "source": {"kind": "slot", "slot": "slot:orders"},
        "item": "order",
        "itemType": {"kind": "object", "schema": "schema:OrderRow"},
        "location": loc,
        "children": [{
            "kind": "element",
            "id": "el:row",
            "tag": "div",
            "role": "container",
            "location": loc,
            "style": [
                {"property": "height", "value": {"kind": "length", "value": 40, "unit": "px"}, "from": {"syntax": "inline", "text": "t", "location": loc}}
            ],
            "children": [
                {
                    "kind": "text",
                    "id": "txt:title",
                    "parts": [
                        {"kind": "item", "list": "list:orders", "path": ["title"]},
                        {"kind": "literal", "value": " · "},
                        {"kind": "item", "list": "list:orders", "path": ["status"]}
                    ],
                    "location": loc
                },
                {
                    "kind": "text",
                    "id": "txt:secret",
                    "parts": [{"kind": "item", "list": "list:orders", "path": ["secret"]}],
                    "location": loc
                }
            ]
        }]
    }])
}

/// The orders, or the text for none.
fn orders_or_empty(loc: &Value) -> Value {
    json!({
        "kind": "element",
        "id": "el:known-list-wrap",
        "tag": "div",
        "role": "container",
        "location": loc,
        "style": [
            {"property": "display", "value": {"kind": "keyword", "value": "flex"}, "from": {"syntax": "inline", "text": "t", "location": loc}},
            {"property": "direction", "value": {"kind": "keyword", "value": "column"}, "from": {"syntax": "inline", "text": "t", "location": loc}}
        ],
        "children": [{
            "kind": "branch",
            "id": "branch:orders-empty",
            "on": {
                "kind": "binary",
                "operator": "===",
                "left": {"kind": "slot", "slot": "slot:orders", "path": ["length"]},
                "right": {"kind": "literal", "value": 0}
            },
            "location": loc,
            "arms": [
                {
                    "when": {"truthy": true},
                    "children": [{
                        "kind": "text",
                        "id": "txt:empty",
                        "parts": [{"kind": "literal", "value": "No orders"}],
                        "location": loc
                    }]
                },
                {
                    "when": "otherwise",
                    "children": orders_list(loc)
                }
            ]
        }]
    })
}

pub(in crate::viewer) fn interactive_fixture_json() -> String {
    let loc = json!({"file":"Orders.tsx","line":1,"column":1,"start":0,"end":1});
    json!({
        "schemaVersion": 1,
        "extractor": {"name": "test", "version": "0.1.0"},
        "files": [{"path": "Orders.tsx", "language": "typescript", "sha256": "0".repeat(64)}],
        "screens": [{
            "id": "screen:orders",
            "name": "Orders",
            "route": "/orders",
            "component": "comp:orders",
            "origin": "syntax",
            "location": loc
        }],
        "itemSchemas": [{
            "id": "schema:OrderRow",
            "name": "OrderRow",
            "origin": "syntax",
            "location": loc,
            "fields": [
                {"name": "title", "type": {"kind": "string"}, "optional": false},
                {"name": "status", "type": {"kind": "enum", "values": ["open", "shipped"]}, "optional": false},
                {"name": "secret", "type": {"kind": "unknown", "text": "OpaqueSecret"}, "optional": false}
            ]
        }],
        "components": [{
            "id": "comp:orders",
            "name": "Orders",
            "location": loc,
            "slots": fixture_slots(&loc),
            "root": {
                "kind": "element",
                "id": "el:root",
                "tag": "div",
                "role": "container",
                "location": loc,
                "style": [
                    {"property": "display", "value": {"kind": "keyword", "value": "flex"}, "from": {"syntax": "inline", "text": "t", "location": loc}},
                    {"property": "direction", "value": {"kind": "keyword", "value": "column"}, "from": {"syntax": "inline", "text": "t", "location": loc}},
                    {"property": "gap", "value": {"kind": "length", "value": 8, "unit": "px"}, "from": {"syntax": "inline", "text": "t", "location": loc}}
                ],
                "children": [
                    {
                        "kind": "outlet",
                        "id": "outlet:header",
                        "slot": "slot:header",
                        "location": loc
                    },
                    drawer_branch(&loc),
                    orders_or_empty(&loc),
                    {
                        "kind": "list",
                        "id": "list:opaque",
                        "source": {"kind": "slot", "slot": "slot:opaqueItems"},
                        "item": "opaque",
                        "itemType": {"kind": "unknown", "text": "UnknownRow"},
                        "location": loc,
                        "children": [{
                            "kind": "text",
                            "id": "txt:opaque",
                            "parts": [{"kind": "item", "list": "list:opaque", "path": ["label"]}],
                            "location": loc
                        }]
                    },
                    {
                        "kind": "text",
                        "id": "txt:unproven",
                        "parts": [{"kind": "slot", "slot": "slot:unproven"}],
                        "location": loc
                    }
                ]
            }
        }]
    })
    .to_string()
}
