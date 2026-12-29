//! GTK factories, selection models and legacy cell renderers through controlTree.
use super::*;

fn strings(words: &str) -> V {
    node(
        "GtkStringList",
        json!({"strings":words.chars().collect::<Vec<_>>()}),
    )
}
fn letters() -> V {
    strings("ABC")
}
fn label(text: &str) -> V {
    node("GtkLabel", json!({"label":text}))
}
fn factory(items: impl IntoIterator<Item = V>) -> V {
    json!({"type":"GtkSignalListItemFactory","result":items.into_iter().collect::<Vec<_>>()})
}
fn labels<const N: usize>(words: [&str; N]) -> V {
    factory(words.map(label))
}
fn views() -> V {
    labels(["A", "B", "C"])
}
fn reasons(tree: &V) -> Vec<&str> {
    rows(&tree["unresolvedStyle"])
        .map(|r| r["reason"].as_str().expect("reason"))
        .chain(rows(&tree["children"]).flat_map(reasons))
        .collect()
}
fn summary(row: &V) -> V {
    let control = &row["control"];
    let mut parts = vec![control["kind"].clone(), json!(texts(row).concat())];
    parts.extend(control.get("variant").cloned());
    parts.extend(rows(&control["state"]).cloned());
    parts.extend(control.get("numbers").cloned());
    V::Array(parts)
}
fn summaries(tree: &V) -> V {
    rows(&tree["children"]).map(summary).collect()
}

#[test]
fn selection_and_list_item_children() {
    let single = |args| node("GtkSingleSelection", args);
    let view = |kind, model| gtk(kind, json!({"model":model,"factory":views()}));
    let item = |args| node("GtkListItem", args);
    let items = factory([
        item(json!({"child":label("A")})),
        item(json!({"child":label("B"),"selected":true})),
    ]);
    let results = trees([
        view(
            "GtkListView",
            single(json!({"model":letters(),"selected":1})),
        ),
        view("GtkGridView", single(json!({"model":letters()}))),
        view(
            "GtkListView",
            single(json!({"model":letters(),"autoselect":false})),
        ),
        view(
            "GtkListView",
            node(
                "GtkMultiSelection",
                json!({"model":letters(),"selection":{"result":[0,2]}}),
            ),
        ),
        gtk("GtkListView", json!({"factory":items})),
    ]);
    assert_eq!(
        summaries(&results[0]),
        json!([
            ["list-row", "A", "view"],
            ["list-row", "B", "view", "selected"],
            ["list-row", "C", "view"]
        ])
    );
    assert!(reasons(&results[0]).is_empty());
    for (tree, expected) in results[1..].iter().zip([
        json!([["A", "selected"], ["B"], ["C"]]),
        json!([["A"], ["B"], ["C"]]),
        json!([["A", "selected"], ["B"], ["C", "selected"]]),
        json!([["A"], ["B", "selected"]]),
    ]) {
        let shown: V = rows(&tree["children"])
            .map(|row| {
                let parts = summary(row);
                let mut visible = vec![parts[1].clone()];
                visible.extend(list(&parts)[2..].iter().filter(|v| *v != "view").cloned());
                V::Array(visible)
            })
            .collect();
        assert_eq!(shown, expected);
    }
}

#[test]
fn derived_models_keep_the_expected_row_counts() {
    let models = [
        (
            node("GtkSliceListModel", json!({"model":letters(),"offset":1})),
            2,
        ),
        (
            node(
                "GtkSliceListModel",
                json!({"model":strings("ABCDEFGHIJKL")}),
            ),
            10,
        ),
        (
            node(
                "GtkFlattenListModel",
                json!({"model":node("GListStore",json!({"items":[letters(),letters()]}))}),
            ),
            6,
        ),
        (
            node(
                "GtkFilterListModel",
                json!({"model":letters(),"filter":{"result":[true,false,true]}}),
            ),
            2,
        ),
        (
            node(
                "GtkSelectionFilterModel",
                json!({"model":node("GtkMultiSelection",json!({"model":letters(),"selection":{"result":[1]}}))}),
            ),
            1,
        ),
        (
            json!({"type":"GtkDirectoryList","arguments":{"file":"/tmp"},"result":["a","b"]}),
            2,
        ),
    ];
    let results = trees(models.iter().map(|(model, count)| {
        let views = factory((0..*count).map(|i| label(&i.to_string())));
        gtk(
            "GtkListView",
            json!({"model":node("GtkNoSelection",json!({"model":model})),"factory":views}),
        )
    }));
    for (tree, (model, count)) in results.iter().zip(models) {
        assert_eq!(list(&tree["children"]).len(), count, "{model}");
        assert!(reasons(tree).is_empty(), "{model}: {:?}", reasons(tree));
    }
}

#[test]
fn dropdown_uses_the_sorted_or_mapped_order() {
    let chosen = |model, selected| gtk("GtkDropDown", json!({"model":model,"selected":selected}));
    let sorted = |sorter| {
        node(
            "GtkSortListModel",
            json!({"model":letters(),"sorter":sorter}),
        )
    };
    let mut numeric = node("GtkNumericSorter", json!({"expression":{"result":[5,1,3]}}));
    let ascending = sorted(numeric.clone());
    numeric["arguments"]["sort-order"] = json!("descending");
    let mapped = ["x", "y", "z"].map(|string| node("GtkStringObject", json!({"string":string})));
    let results = trees([
        chosen(letters(), 2),
        chosen(
            sorted(json!({"type":"GtkCustomSorter","result":[2,1,0]})),
            0,
        ),
        chosen(ascending, 0),
        chosen(sorted(numeric), 0),
        chosen(
            node(
                "GtkMapListModel",
                json!({"model":letters(),"map-func":{"result":mapped}}),
            ),
            1,
        ),
    ]);
    for (tree, word) in results.iter().zip(["C", "C", "B", "A", "y"]) {
        assert_eq!(
            rows(&tree["children"])
                .map(|row| texts(row).concat())
                .collect::<Vec<_>>(),
            [word]
        );
    }
}

#[test]
fn visible_columns_expansion_and_sorting_by_title() {
    let column = |title: &str| {
        node(
            "GtkColumnViewColumn",
            json!({"title":title,"factory":labels([&format!("{title}1"),&format!("{title}2")])}),
        )
    };
    let model = node("GtkSingleSelection", json!({"model":strings("12")}));
    let mut hidden = column("C");
    hidden["arguments"]["visible"] = json!(false);
    let mut expand = column("B");
    expand["arguments"]["expand"] = json!(true);
    let sorter = node("GtkColumnViewSorter", json!({"primary-sort-column":"A"}));
    let results = trees([
        gtk(
            "GtkColumnView",
            json!({"model":model,"columns":[column("A"),column("B"),hidden]}),
        ),
        gtk(
            "GtkColumnView",
            json!({"model":model,"columns":[column("A"),expand]}),
        ),
        gtk(
            "GtkColumnView",
            json!({"model":model,"columns":[column("A")],"sorter":sorter}),
        ),
    ]);
    assert_eq!(
        summaries(&results[0]),
        json!([
            ["table-row", "AB", "header"],
            ["table-row", "A1B1", "selected"],
            ["table-row", "A2B2"]
        ])
    );
    assert!(reasons(&results[0]).is_empty());
    assert_eq!(
        results[1]["children"][1]["control"]["numbers"],
        json!({"kept":0})
    );
    assert_eq!(
        results[2]["children"][0]["control"]["numbers"],
        json!({"ascending":0})
    );
    assert!(reasons(&results[2]).is_empty());
}

fn renderer(index: usize) -> V {
    json!({"type":"GtkCellRendererText","arguments":{},"attributes":{"text":index}})
}

#[test]
fn tree_rows_show_only_expanded_descendants() {
    let columns = ["Name", "Size"]
        .into_iter()
        .enumerate()
        .map(|(i, title)| {
            node(
                "GtkTreeViewColumn",
                json!({"title":title,"cells":[renderer(i)]}),
            )
        })
        .collect::<Vec<_>>();
    let view = |model| gtk("GtkTreeView", json!({"model":model,"columns":columns}));
    let results = trees([
        view(node(
            "GtkTreeStore",
            json!({"rows":[
                {"values":["P","40"],"expanded":true,"children":[{"values":["Q","70"]}]},
                {"values":["R","1"],"children":[{"values":["S","2"]}]}
            ]}),
        )),
        view(node("GtkListStore", json!({"rows":[{"values":["P","1"]}]}))),
    ]);
    assert_eq!(
        summaries(&results[0]),
        json!([
            ["table-row","NameSize","tree-header"],
            ["tree-item","P40Q70","expanded",{"children":1,"expander":0}],
            ["tree-item","R1",{"children":1,"expander":0}]
        ])
    );
    let children = list(&results[0]["children"][1]["children"]);
    assert_eq!(
        children.last().expect("child")["control"]["numbers"],
        json!({"depth":1,"expander":0})
    );
    assert!(reasons(&results[0]).is_empty());
    assert_eq!(
        results[1]["children"][1]["control"]["numbers"],
        json!({"expander":0,"flat":1})
    );
}

#[test]
fn legacy_views_read_named_columns() {
    let model = node(
        "GtkListStore",
        json!({"rows":[{"values":["one","Tea","<b>Tea</b>"]},{"values":["two","Milk","<b>Milk</b>"]}]}),
    );
    let view = |kind, mut args: V| {
        args["model"] = model.clone();
        gtk(kind, args)
    };
    let cells = [renderer(1)];
    let results = trees([
        view("GtkIconView", json!({"text-column":1})),
        view("GtkIconView", json!({"text-column":0,"markup-column":2})),
        view(
            "GtkComboBox",
            json!({"active-id":"two","id-column":0,"cells":cells}),
        ),
        view("GtkComboBox", json!({"active":0,"cells":cells})),
        view("GtkComboBox", json!({"cells":cells})),
        view(
            "GtkComboBox",
            json!({"active":1,"has-entry":true,"entry-text-column":1}),
        ),
        view("GtkCellView", json!({"displayed-row":1,"cells":cells})),
    ]);
    for tree in &results[..2] {
        assert_eq!(
            summaries(tree),
            json!([
                ["grid-cell", "Tea", "icons"],
                ["grid-cell", "Milk", "icons"]
            ])
        );
    }
    for (tree, word) in results[2..].iter().zip(["Milk", "Tea", "", "Milk", "Milk"]) {
        assert_eq!(texts(tree).concat(), word);
    }
}

#[test]
fn section_headers_follow_the_section_sorter() {
    let sorted = node(
        "GtkSortListModel",
        json!({
            "model":letters(),
            "sorter":{"type":"GtkCustomSorter","result":[0,1,2]},
            "section-sorter":{"type":"GtkCustomSorter","result":[0,2]}
        }),
    );
    let model = node("GtkNoSelection", json!({"model":sorted}));
    let results = trees([
        gtk(
            "GtkListView",
            json!({"model":model,"factory":views(),"header-factory":labels(["First","Second"])}),
        ),
        gtk(
            "GtkGridView",
            json!({"factory":views(),"header-factory":labels(["First"])}),
        ),
    ]);
    let titles: V = rows(&results[0]["children"])
        .map(|row| json!([row["control"]["kind"], texts(row).concat()]))
        .collect();
    assert_eq!(
        titles,
        json!([
            ["list-section-header", "First"],
            ["list-row", "A"],
            ["list-row", "B"],
            ["list-section-header", "Second"],
            ["list-row", "C"]
        ])
    );
    assert!(reasons(&results[0]).is_empty());
    assert_eq!(
        reasons(&results[1]),
        ["The titles of the sections of a grid are not converted"]
    );
}

#[test]
fn table_sort_indicators_and_section_titles() {
    let columns = ["Size", "Name"].map(|title| {
        node(
            "GtkColumnViewColumn",
            json!({
                "title":title,"expand":true,"factory":views(),"sorter":{"type":"GtkStringSorter"}
            }),
        )
    });
    let table = |mut args: V| {
        args["columns"] = json!(columns);
        args["model"] = letters();
        gtk("GtkColumnView", args)
    };
    let by = |title: &str, order: Option<&str>| {
        let mut args =
            json!({"primary-sort-column":node("GtkColumnViewColumn",json!({"title":title}))});
        if let Some(order) = order {
            args["primary-sort-order"] = json!(order);
        }
        table(json!({"sorter":node("GtkColumnViewSorter",args)}))
    };
    let results = trees([
        table(json!({})),
        by("Name", None),
        by("Size", Some("GTK_SORT_DESCENDING")),
        by("Date", None),
        table(json!({"header-factory":labels(["All"])})),
        table(json!({"header-factory":{"type":"GtkSignalListItemFactory"}})),
    ]);
    for (tree, expected) in results.iter().zip([
        json!({"sortable":0,"sortable-2":1}),
        json!({"sortable":0,"ascending":1}),
        json!({"sortable":1,"descending":0}),
    ]) {
        assert_eq!(tree["children"][0]["control"]["numbers"], expected);
    }
    assert_eq!(
        reasons(&results[3]),
        ["The column that the table is sorted by is not one of its columns"]
    );
    assert_eq!(
        summary(&results[4]["children"][1]),
        json!(["list-section-header", "All", "table"])
    );
    assert_eq!(list(&results[4]["children"]).len(), 5);
    assert!(reasons(&results[4]).is_empty());
    assert_eq!(
        reasons(&results[5]),
        ["What the code in header-factory of the list returns is not known"]
    );
}

#[test]
fn only_fixed_grid_columns_give_each_cell_a_share() {
    let results = trees([
        gtk(
            "GtkGridView",
            json!({"factory":views(),"min-columns":2,"max-columns":2}),
        ),
        gtk("GtkGridView", json!({"factory":views(),"max-columns":2})),
    ]);
    assert_eq!(summaries(&results[0])[0][2], json!({"share":0.5}));
    assert_eq!(list(&summaries(&results[1])[0]).len(), 2);
}

#[test]
fn expander_depth_and_hidden_arrow() {
    let expander = |row, mut args: V| {
        args["child"] = label("A");
        args["list-row"] = node("GtkTreeListRow", row);
        gtk(
            "GtkListView",
            json!({"factory":factory([node("GtkTreeExpander",args)])}),
        )
    };
    let results = trees([
        expander(
            json!({"expandable":true,"expanded":true,"depth":2}),
            json!({}),
        ),
        expander(
            json!({"expandable":true,"depth":2}),
            json!({"indent-for-depth":false,"hide-expander":true,"indent-for-icon":false}),
        ),
    ]);
    let deep = &results[0]["children"][0]["children"][0];
    assert_eq!(deep["control"]["state"], json!(["expanded"]));
    assert_eq!(deep["control"]["numbers"], json!({"depth":2,"children":1}));
    assert_eq!(texts(deep).concat(), "A");
    assert!(reasons(deep).is_empty());
    assert_eq!(
        results[1]["children"][0]["children"][0]["control"]["numbers"],
        json!({"bare":1})
    );
}

#[test]
fn missing_results_preserve_the_exact_reasons() {
    let results = trees([
        gtk(
            "GtkListView",
            json!({"model":letters(),"factory":node("GtkBuilderListItemFactory",json!({"resource":"/row.ui"}))}),
        ),
        gtk(
            "GtkListView",
            json!({"model":letters(),"factory":labels(["A"])}),
        ),
        gtk(
            "GtkDropDown",
            json!({"model":node("GtkFilterListModel",json!({"model":letters(),"filter":"isShown"}))}),
        ),
        gtk(
            "GtkIconView",
            json!({"model":node("GtkTreeModelFilter",json!({"child-model":letters()})),"text-column":0}),
        ),
    ]);
    for (tree, reason) in results.iter().zip([
        "What the code in factory of GtkBuilderListItemFactory returns is not known",
        "The factory made 1 views for 3 rows",
        "What the code in filter of GtkFilterListModel returns is not known",
        "The rows that GtkTreeModelFilter gives are not known",
    ]) {
        assert_eq!(reasons(tree), [reason]);
    }
}
