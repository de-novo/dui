//! Exercise the public tree, including slot expansion and source diagnostics.
use super::*;

fn screen(platform: &str, kind: &str, given: V) -> V {
    let root = with(
        root(platform, "app", widget(kind, given)),
        json!({"location":location()}),
    );
    call(
        "controls.controlScreen",
        json!([root, export("offline-styles.convertElement")]),
    )
}
fn location() -> V {
    json!({"file":"app","line":1,"column":1,"start":0,"end":1})
}
fn diagnostic(kind: &str, reason: &str) -> V {
    json!([{"syntax":"inline","text":kind,"location":location(),"reason":reason}])
}
/// The elements of several screens in one process.
fn elements(steps: Vec<V>) -> Vec<V> {
    let made = made_all(steps);
    made.iter()
        .map(|screen| got(screen, "node").clone())
        .collect()
}

#[test]
fn missing_data_rows_are_unresolved_with_valid_and_deliberately_empty_rows_left_in_order() {
    let row = |given| widget("material.DataRow", given);
    let good = row(json!({"cells":["Ada"],"selected":true}));
    let expected = diagnostic(
        "material.DataTable",
        "The argument rows of material.DataTable is not a known part of the control",
    );
    for prefix in [
        vec![],
        vec![good.clone()],
        vec![good, row(json!({})), row(json!({"cells":[]}))],
    ] {
        let mut tables = vec![prefix.clone()];
        for missing in [
            V::Null,
            undefined(),
            json!(false),
            row(json!({"cells":[false]})),
        ] {
            let mut rows = prefix.clone();
            rows.push(missing);
            tables.push(rows);
        }
        let made = elements(
            tables
                .iter()
                .map(|rows| screen("flutter", "material.DataTable", json!({"rows":rows})))
                .collect(),
        );
        let (valid, partial) = made.split_first().expect("tables");
        assert_eq!(at(valid, "unresolvedStyle"), None);
        assert_eq!(items(valid, "children").len(), prefix.len());
        assert_eq!(partial.len(), 4);
        for partial in partial {
            assert_eq!(at(partial, "children"), at(valid, "children"));
            assert_eq!(at(partial, "unresolvedStyle"), Some(&expected));
        }
    }
}

#[test]
fn absent_grouped_subviews_neither_take_a_section_position_nor_hide_the_following_cell() {
    let cell = widget("UIKit.UITableViewCell", json!({"text":"A"}));
    let table = |subviews| {
        screen(
            "ios",
            "UIKit.UITableView",
            json!({"style":"grouped","subviews":subviews}),
        )
    };
    let made = elements(vec![
        table(json!([cell])),
        table(json!([null, cell])),
        table(json!([cell, null])),
    ]);
    for result in &made[1..] {
        assert_eq!(at(result, "children"), at(&made[0], "children"));
        assert_eq!(
            got(result, "unresolvedStyle"),
            &diagnostic(
                "UIKit.UITableView",
                "What subviews does to UIKit.UITableView is not converted"
            )
        );
    }
}

#[test]
fn a_list_reports_absent_views_and_disclosure_labels_without_constructing_a_row_from_them() {
    let closed = widget(
        "SwiftUI.DisclosureGroup",
        json!({"label":null,"isExpanded":true}),
    );
    for key in ["content", "rowContent"] {
        let list = |items: V| {
            let mut given = json!({});
            given[key] = items;
            screen("ios", "SwiftUI.List", given)
        };
        let made = elements(vec![
            list(json!(["A", "B"])),
            list(json!(["A", null, "B"])),
            list(json!(["A", closed, "B"])),
        ]);
        for result in &made[1..] {
            assert_eq!(at(result, "children"), at(&made[0], "children"));
            assert_eq!(
                got(result, "unresolvedStyle"),
                &diagnostic(
                    "SwiftUI.List",
                    &format!("What {key} does to SwiftUI.List is not converted")
                )
            );
        }
    }
}

#[test]
fn a_null_separator_configuration_is_distinct_from_the_default_list_configuration() {
    let collection = |options| {
        let configuration = widget(
            "Configuration",
            with(json!({"appearance":"plain"}), options),
        );
        let layout = widget(
            "UIKit.UICollectionViewCompositionalLayout.list",
            json!({"using":configuration}),
        );
        let cell = widget("UIKit.UICollectionViewListCell", json!({"text":"A"}));
        screen(
            "ios",
            "UIKit.UICollectionView",
            json!({"collectionViewLayout":layout,"subviews":[cell]}),
        )
    };
    let made = elements(vec![
        collection(json!({})),
        collection(json!({"separatorConfiguration":null})),
    ]);
    assert_eq!(at(&made[0], "unresolvedStyle"), None);
    assert_eq!(children(&made[1]).len(), 1);
    assert_eq!(
        got(&made[1], "unresolvedStyle"),
        &diagnostic(
            "UIKit.UITableView",
            "What separatorConfiguration does to UIKit.UITableView is not converted"
        )
    );
}

fn column(title: &str, given: V) -> V {
    widget("SwiftUI.TableColumn", with(json!({"_":title}), given))
}
fn table(given: V) -> V {
    tree(root("ios", "app", widget("SwiftUI.Table", given)), bare())
}
fn people() -> [V; 2] {
    [
        json!({"id":"a","name":{"first":"Ada"}}),
        json!({"id":"b","name":{"first":"Bob"}}),
    ]
}
fn texts(table: &V) -> Vec<Vec<&str>> {
    children(table)
        .iter()
        .map(|row| children(row).iter().map(said).collect())
        .collect()
}

#[test]
fn a_column_reads_the_value_at_its_key_path_or_what_its_closure_made_for_each_row() {
    let columns = [
        column("Name", json!({"value":"\\Person.name.first"})),
        column("Seat", json!({"content":["1","2"]})),
    ];
    let [table] = made([table(
        json!({"_":people(),"columns":columns,"selection":["b"]}),
    )]);
    assert_eq!(
        texts(&table),
        [["Name", "Seat"], ["Ada", "1"], ["Bob", "2"]]
    );
    let states: Vec<_> = children(&table)
        .iter()
        .map(|row| at(row, "control.state"))
        .collect();
    assert_eq!(states, [None, None, Some(&json!(["selected"]))]);
}

#[test]
fn rows_inside_a_closed_row_stay_out_of_the_table() {
    let [ada, bob] = people();
    let row = |entry: &V, more| widget("SwiftUI.TableRow", with(json!({"_":entry}), more));
    let nested = |expanded: bool| {
        let inner = row(&bob, json!({}));
        let outer = row(&ada, json!({"isExpanded":expanded,"content":[inner]}));
        let columns = [column("Name", json!({"value":"name.first"}))];
        table(json!({"columns":columns,"rows":[outer]}))
    };
    let [closed, opened] = made([nested(false), nested(true)]);
    assert_eq!(texts(&closed), [["Name"], ["Ada"]]);
    let last = children(&opened).last().expect("a row");
    assert_eq!(at(last, "control.numbers"), Some(&json!({"depth":1})));
}

#[test]
fn a_value_that_is_no_content_leaves_the_columns_open() {
    let columns = [column("Name", json!({"value":"name"}))];
    let [table] = made([table(json!({"_":people(),"columns":columns}))]);
    assert_says(reasons(&table)[0], "The argument columns of SwiftUI.Table");
}
