//! Run the recorded dialog actions through the installed control bindings.
use super::*;
fn action(kind: &str, value: V, rule: V, given: V) -> V {
    json!(["contentAction", [kind, value, rule, given]])
}
fn pages(given: V) -> V {
    action("aboutPages", V::Null, json!({"aboutPages":"page"}), given)
}
fn tabs(found: &V) -> Vec<String> {
    found["slots"]["pages"][0]["content"]
        .as_array()
        .expect("tabs")
        .iter()
        .map(|tab| {
            let label = tab["slots"]["label"][0].as_str().expect("label");
            if tab["control"]["state"][0] == "selected" {
                format!("[{label}]")
            } else {
                label.to_owned()
            }
        })
        .collect()
}
#[test]
fn tabs_and_credit_roles_follow_page_order() {
    let rows = run(vec![
        pages(json!({"authors":["Ada"],"license":"Text","system-information":"Linux"})),
        pages(
            json!({"artists":["Di"],"authors":["Ada","Bo <bo@example.org>","Cy https://example.org"],"translator-credits":"Ed\nFay","page":"credits"}),
        ),
        pages(json!({"license":"Text","page":"license"})),
        pages(json!({"system-information":"Linux","page":"system"})),
        pages(json!({"license":"Text","page":"system"})),
        pages(json!({"authors":["Ada",3]})),
        pages(json!({"license":""})),
    ]);
    let first = &rows[0]["found"];
    assert_eq!(tabs(first), ["[About]", "Credits", "License", "System"]);
    assert_eq!(first["numbers"], json!({}));
    for k in ["credits", "document"] {
        assert!(first["slots"].get(k).is_none())
    }
    let page = &rows[1]["found"];
    assert_eq!(tabs(page), ["About", "[Credits]"]);
    let credits = page["slots"]["credits"]
        .as_array()
        .expect("groups")
        .iter()
        .map(|row| {
            json!([
                row["slots"]["role"][0],
                row["slots"]["names"],
                row["control"]["numbers"]
            ])
        })
        .collect::<Vec<_>>();
    assert_eq!(
        json!(credits),
        json!([["Created by",["Ada","Bo","Cy"],{"link":1,"link-2":2}],["Translated by",["Ed","Fay"],{}],["Design by",["Di"],{}]])
    );
    assert_eq!(rows[2]["found"]["slots"]["document"], json!(["Text"]));
    assert_eq!(rows[3]["found"]["slots"]["document"], json!(["Linux"]));
    for row in &rows[4..] {
        assert_eq!(row["answer"], false)
    }
}
#[test]
fn custom_and_unrecognized_licenses_differ() {
    let rows = run(["gpl-3-0", "GTK_LICENSE_GPL_3_0", "custom", "beerware"]
        .map(|name| {
            action(
                "license",
                json!(name),
                json!({"license":{"gpl-3-0":"GNU GPL","custom":""}}),
                json!({}),
            )
        })
        .to_vec());
    for row in &rows[..2] {
        assert_eq!(row["found"]["slots"]["license"], json!(["GNU GPL"]))
    }
    assert!(rows[2]["found"]["slots"].get("license").is_none());
    assert!(rows[2].get("answer").is_none());
    assert_eq!(rows[3]["answer"], false)
}
fn font(name: &str) -> V {
    json!(["fontOf", [name]])
}
fn picker(name: &str, fonts: V) -> V {
    action(
        "pickedFont",
        json!(name),
        json!({"pickedFont":"fonts"}),
        json!({"fonts":fonts}),
    )
}
fn names(row: &V) -> Vec<&str> {
    row["found"]["children"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|item| item["children"][0].as_str().expect("name"))
        .collect()
}
#[test]
fn descriptions_and_selected_installed_rows() {
    let fonts = json!([
        "Adwaita Mono Bold",
        "Adwaita Sans Regular",
        "Adwaita Sans SemiBold"
    ]);
    let rows = run(vec![
        font("Adwaita Sans 11"),
        font("Adwaita Sans Semi-Bold Italic 10.5"),
        font("Black"),
        font("Sans 12px"),
        picker("Adwaita Sans 11", fonts.clone()),
        picker("Adwaita Sans Semi-Bold", fonts),
        picker("Adwaita Sans 11", json!({"$undefined":true})),
        picker("Cantarell 11", json!(["Adwaita Sans Regular"])),
        picker(
            "Adwaita Sans",
            json!([
                "Adwaita Sans Regular",
                "Adwaita Sans SemiBold",
                "Adwaita Sans Thin Italic",
                "Adwaita Sans Extra-Black"
            ]),
        ),
    ]);
    assert_eq!(
        rows[0],
        json!({"family":"Adwaita Sans","style":"","size":11})
    );
    assert_eq!(
        rows[1],
        json!({"family":"Adwaita Sans","style":"Semi-Bold Italic","size":10.5})
    );
    assert_eq!(rows[2], json!({"family":"Black","style":""}));
    assert_eq!(rows[3], json!({"$undefined":true}));
    assert_eq!(
        names(&rows[4]),
        ["Adwaita Sans Regular", "Adwaita Sans SemiBold"]
    );
    assert_eq!(names(&rows[5]), ["Adwaita Sans SemiBold"]);
    assert_eq!(
        rows[4]["found"]["numbers"],
        json!({"chosen":0,"every-font":1,"size":11})
    );
    assert_eq!(rows[4]["found"]["slots"], json!({"size":["11"]}));
    assert_eq!(
        rows[5]["found"]["numbers"],
        json!({"chosen":0,"every-font":1})
    );
    assert_eq!(rows[5]["found"]["slots"], json!({}));
    assert_eq!(
        rows[6]["found"],
        json!({"numbers":{"size":11},"slots":{"size":["11"]},"children":[]})
    );
    assert_eq!(rows[7]["answer"], false);
    let styles = rows[8]["found"]["children"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|item| {
            let declarations = item["declares"].as_array().expect("style");
            assert_eq!(declarations[0][1], "Adwaita Sans");
            declarations[1..].iter().map(|d| &d[1]).collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        json!(styles),
        json!([[400], [600], [100, "italic"], [1000]])
    )
}
#[test]
fn nel_is_part_of_a_family_while_bom_and_nbsp_separate_words() {
    let samples = ["\u{85}", "\u{feff}", "\u{a0}"];
    let name = "Gothic\u{85}Heavy\u{85}0";
    let mut batch = vec![];
    for space in samples {
        let input = if space == "\u{85}" {
            name.to_owned()
        } else {
            ["", "Gothic", "Heavy", "0", ""].join(space)
        };
        batch.extend([font(&input), picker(&input, json!(["Gothic Heavy"]))]);
    }
    let rows = run(batch);
    assert_eq!(rows[0], json!({"family":name,"style":""}));
    assert_eq!(rows[1]["answer"], false);
    for pair in rows[2..].as_chunks::<2>().0 {
        assert_eq!(pair[0], json!({"family":"Gothic","style":"Heavy","size":0}));
        assert_eq!(names(&pair[1]), ["Gothic Heavy"]);
        assert_eq!(pair[1]["found"]["slots"], json!({"size":["0"]}));
        assert_eq!(
            pair[1]["found"]["numbers"],
            json!({"chosen":0,"every-font":1,"size":0})
        )
    }
}
