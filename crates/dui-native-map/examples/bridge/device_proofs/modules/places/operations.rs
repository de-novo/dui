//! Operations called by their name.
use super::*;

#[test]
fn an_unknown_operation_is_an_error() {
    let names = [
        "typo.table",
        "catalog.typo",
        "collections.typo",
        "device.typo",
        "flutter.typo",
        "registry.typo",
        "themes.typo",
        "tree.typo",
        "widgets.typo",
    ];
    let rows = run(names
        .map(|name| call(&format!("actions.{name}"), json!([])))
        .to_vec());
    for (row, name) in rows.iter().zip(names) {
        assert!(
            message(row).ends_with("is not an operation"),
            "{name}: {row}"
        );
    }
}
